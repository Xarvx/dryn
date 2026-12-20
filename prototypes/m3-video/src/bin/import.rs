// SPDX-License-Identifier: Zlib

//! M-3 core test: decoded video frames (Direct3D 11 textures) become `wgpu` textures with no CPU copy.
//! Path per frame: DXVA decode -> D3D11 video processor (NV12 to BGRA, on the GPU) -> shared texture
//! -> opened by the `wgpu` Direct3D 12 device -> sampled in a shader. A shared fence orders the two APIs on the GPU.
//! Usage: import <file.mp4> <adapter-name-part> <paced:0|1> [png-out]

use std::time::{Duration, Instant};

use m3_video::{attributes, startup};
use windows::Win32::Foundation::{FILETIME, HANDLE, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Direct3D12 as d3d12;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::core::{HSTRING, Interface};

const GENERIC_ALL: u32 = 0x1000_0000;

fn cpu_100ns() -> u64 {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: valid out pointers for the current process handle.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).ok() };
    let f = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    f(k) + f(u)
}

const SHADER: &str = r#"
@group(0) @binding(0) var video: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
    var p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    var o: VOut;
    o.pos = vec4(p[i], 0.0, 1.0);
    o.uv = vec2((p[i].x + 1.0) * 0.5, 1.0 - (p[i].y + 1.0) * 0.5);
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> { return textureSample(video, samp, v.uv); }
"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let path = a.get(1).expect("usage: import <file> <adapter-name-part> <paced> [png]").clone();
    let name_part = a.get(2).cloned().unwrap_or_default().to_lowercase();
    let paced = a.get(3).is_some_and(|s| s == "1");
    let png_out = a.get(4).cloned();
    startup()?;

    // wgpu on Direct3D 12, on the adapter chosen by name.
    let mut idesc = wgpu::InstanceDescriptor::new_without_display_handle();
    idesc.backends = wgpu::Backends::DX12;
    let instance = wgpu::Instance::new(idesc);
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
    for ad in &adapters {
        println!("wgpu adapter: {} ({:?})", ad.get_info().name, ad.get_info().device_type);
    }
    let adapter = adapters.into_iter().find(|ad| ad.get_info().name.to_lowercase().contains(&name_part)).expect("adapter");
    println!("using: {}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;

    // SAFETY: all the raw Direct3D calls below use valid objects owned by this function; the resource
    // handed to `wgpu` is a shared texture whose format and size match the descriptor.
    unsafe {
        let hal = device.as_hal::<wgpu::hal::api::Dx12>().expect("dx12 device");
        let d12_device = hal.raw_device().clone();
        let d12_queue = hal.raw_queue().clone();
        drop(hal);
        let luid = d12_device.GetAdapterLuid();

        // Direct3D 11 device on the same adapter, for the decoder.
        let factory: IDXGIFactory4 = CreateDXGIFactory1()?;
        let dxgi_adapter: IDXGIAdapter1 = factory.EnumAdapterByLuid(luid)?;
        let mut d11: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(&dxgi_adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d11), None, Some(&mut ctx))?;
        let (d11, ctx) = (d11.expect("d3d11"), ctx.expect("ctx"));
        let mt: ID3D11Multithread = d11.cast()?;
        let _ = mt.SetMultithreadProtected(true);

        let mut token = 0u32;
        let mut mgr = None;
        MFCreateDXGIDeviceManager(&mut token, &mut mgr)?;
        let mgr = mgr.expect("manager");
        mgr.ResetDevice(&d11, token)?;
        let attrs = attributes()?;
        attrs.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &mgr)?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_str()), &attrs)?;
        let want = MFCreateMediaType()?;
        want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        want.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader.SetCurrentMediaType(stream, None, &want)?;
        let size = reader.GetCurrentMediaType(stream)?.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((size >> 32) as u32, (size & 0xffff_ffff) as u32);

        // Shared BGRA texture written by the video processor and read by wgpu.
        let shared_desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: (D3D11_RESOURCE_MISC_SHARED.0 | D3D11_RESOURCE_MISC_SHARED_NTHANDLE.0) as u32,
        };
        let mut shared: Option<ID3D11Texture2D> = None;
        d11.CreateTexture2D(&shared_desc, None, Some(&mut shared))?;
        let shared = shared.expect("shared texture");
        let handle: HANDLE = shared.cast::<IDXGIResource1>()?.CreateSharedHandle(None, GENERIC_ALL, None)?;
        let mut res12: Option<d3d12::ID3D12Resource> = None;
        d12_device.OpenSharedHandle(handle, &mut res12)?;
        let res12 = res12.expect("d3d12 resource");

        // Shared fence: Direct3D 11 signals after the blit, the wgpu queue waits on the GPU.
        let d11_5: ID3D11Device5 = d11.cast()?;
        let ctx4: ID3D11DeviceContext4 = ctx.cast()?;
        let mut f11: Option<ID3D11Fence> = None;
        d11_5.CreateFence(0, D3D11_FENCE_FLAG_SHARED, &mut f11)?;
        let fence11 = f11.expect("fence");
        let fence_handle = fence11.CreateSharedHandle(None, GENERIC_ALL, None)?;
        let mut fence12: Option<d3d12::ID3D12Fence> = None;
        d12_device.OpenSharedHandle(fence_handle, &mut fence12)?;
        let fence12 = fence12.expect("d3d12 fence");

        // Video processor: NV12 decoder texture -> BGRA shared texture.
        let vdev: ID3D11VideoDevice = d11.cast()?;
        let vctx: ID3D11VideoContext = ctx.cast()?;
        let cdesc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputWidth: w,
            InputHeight: h,
            OutputWidth: w,
            OutputHeight: h,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
            ..Default::default()
        };
        let venum = vdev.CreateVideoProcessorEnumerator(&cdesc)?;
        let vproc = vdev.CreateVideoProcessor(&venum, 0)?;
        let oview_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let mut oview = None;
        vdev.CreateVideoProcessorOutputView(&shared, &venum, &oview_desc, Some(&mut oview))?;
        let oview = oview.expect("output view");

        // Hand the shared resource to wgpu.
        let hal_tex = wgpu::hal::dx12::Device::texture_from_raw(
            res12,
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureDimension::D2,
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            1,
            1,
            None,
        );
        let tdesc = wgpu::TextureDescriptor {
            label: Some("video"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        let video_tex = device.create_texture_from_hal::<wgpu::hal::api::Dx12>(hal_tex, &tdesc, wgpu::TextureUses::RESOURCE, true);
        let video_view = video_tex.create_view(&wgpu::TextureViewDescriptor::default());

        // Render pipeline: fullscreen triangle sampling the video, into an offscreen target.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&video_view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let tview = target.create_view(&wgpu::TextureViewDescriptor::default());
        let padded = (w * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(padded * h), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });

        let read_frame = |label: &str| -> Vec<u8> {
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo { buffer: &readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) } },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            queue.submit([enc.finish()]);
            let slice = readback.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
            device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
            rx.recv().expect("map").expect("map ok");
            let data = slice.get_mapped_range().expect("range");
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for row in 0..h {
                let s = (row * padded) as usize;
                px.extend_from_slice(&data[s..s + (w * 4) as usize]);
            }
            drop(data);
            readback.unmap();
            let _ = label;
            px
        };

        let (mut frames, mut fence_value) = (0u64, 0u64);
        let (mut late, mut max_late) = (0u64, Duration::ZERO);
        let mut first_ts: Option<i64> = None;
        let mut samples: Vec<(u64, Vec<u8>)> = Vec::new();
        let mut render_time = Duration::ZERO;
        let cpu0 = cpu_100ns();
        let t0 = Instant::now();
        loop {
            let (mut fl, mut ts) = (0u32, 0i64);
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(stream, 0, None, Some(&mut fl), Some(&mut ts), Some(&mut sample))?;
            if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
            let Some(sample) = sample else { continue };
            let buf = sample.GetBufferByIndex(0)?;
            let dxgi: IMFDXGIBuffer = buf.cast()?;
            let mut raw = std::ptr::null_mut();
            dxgi.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
            let tex = ID3D11Texture2D::from_raw(raw);
            let sub = dxgi.GetSubresourceIndex()?;
            let iv_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: sub } },
            };
            let mut iview = None;
            vdev.CreateVideoProcessorInputView(&tex, &venum, &iv_desc, Some(&mut iview))?;
            let stream_desc = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: std::mem::ManuallyDrop::new(iview), ..Default::default() };
            vctx.VideoProcessorBlt(&vproc, &oview, 0, &[stream_desc])?;
            fence_value += 1;
            ctx4.Signal(&fence11, fence_value)?;
            d12_queue.Wait(&fence12, fence_value)?;

            let r0 = Instant::now();
            let mut enc = device.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &tview, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&pipe);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }
            queue.submit([enc.finish()]);
            render_time += r0.elapsed();
            frames += 1;
            if frames == 1 || frames == 100 || frames == 101 || frames == 300 {
                samples.push((frames, read_frame("sample")));
            }
            if paced {
                let base = *first_ts.get_or_insert(ts);
                let due = Duration::from_nanos(((ts - base) as u64) * 100);
                let now = t0.elapsed();
                if due > now {
                    std::thread::sleep(due - now);
                } else {
                    let l = now - due;
                    if l > Duration::from_millis(8) {
                        late += 1;
                    }
                    max_late = max_late.max(l);
                }
            }
        }
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let wall = t0.elapsed();
        let cpu = Duration::from_nanos((cpu_100ns() - cpu0) * 100);
        let logical = std::thread::available_parallelism().map_or(1, |n| n.get());
        println!("frames={frames} wall={:.2}s cpu={:.2}s => {:.1}% of one core, {:.1}% of whole CPU ({logical} threads)", wall.as_secs_f64(), cpu.as_secs_f64(), 100.0 * cpu.as_secs_f64() / wall.as_secs_f64(), 100.0 * cpu.as_secs_f64() / wall.as_secs_f64() / logical as f64);
        println!("CPU time spent recording and submitting render commands: {:.2} ms per frame", render_time.as_secs_f64() * 1e3 / frames as f64);
        if paced {
            println!("paced: frames more than 8 ms late={late}, worst lateness={:.1} ms", max_late.as_secs_f64() * 1e3);
        } else {
            println!("unpaced throughput: {:.0} fps", frames as f64 / wall.as_secs_f64());
        }
        // Verify the imported pixels are real video content and change between frames.
        let sum = |px: &[u8]| px.chunks_exact(4).step_by(997).map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2])).sum::<u64>();
        for (n, px) in &samples {
            let c = ((h / 2) * w + w / 2) as usize * 4;
            println!("frame {n}: sampled sum={} centre pixel RGBA={:?}", sum(px), &px[c..c + 4]);
        }
        if let (Some(path), Some((_, px))) = (png_out, samples.get(2)) {
            image::save_buffer(path, px, w, h, image::ExtendedColorType::Rgba8)?;
        }
    }
    Ok(())
}
