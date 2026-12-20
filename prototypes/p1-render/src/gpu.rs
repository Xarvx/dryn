// SPDX-License-Identifier: Zlib

//! GPU backend: `wgpu` offscreen rendering with a signed-distance-field rounded rectangle shader
//! and a glyph atlas. Reads the result back so it can be compared with the CPU backend.

use crate::scene::Scene;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RectInst {
    rect: [f32; 4],
    radius: f32,
    _pad: [f32; 3],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlyphInst {
    dst: [f32; 4],
    src: [f32; 2],
    _pad: [f32; 2],
    color: [f32; 4],
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const ATLAS_W: u32 = 1024;

fn col(c: crate::scene::Color) -> [f32; 4] {
    [f32::from(c.0) / 255.0, f32::from(c.1) / 255.0, f32::from(c.2) / 255.0, f32::from(c.3) / 255.0]
}

/// A GPU adapter description for reports.
#[derive(Debug, Clone)]
pub struct AdapterInfo {
    /// Adapter name.
    pub name: String,
    /// Graphics API in use.
    pub backend: String,
}

/// Renders the scene on the GPU and returns premultiplied RGBA8 bytes.
///
/// # Errors
///
/// Returns a message when no adapter or device is available or readback fails.
pub fn render(scene: &Scene, force_backends: Option<wgpu::Backends>) -> Result<(Vec<u8>, AdapterInfo), String> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    if let Some(b) = force_backends {
        desc.backends = b;
    }
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|e| format!("no adapter: {e}"))?;
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .map_err(|e| format!("no device: {e}"))?;

    // Glyph atlas: shelf packing into an R8 texture.
    let (mut cx, mut cy, mut row_h) = (0u32, 0u32, 0u32);
    let mut places = Vec::with_capacity(scene.glyphs.len());
    for g in &scene.glyphs {
        if cx + g.w > ATLAS_W {
            cx = 0;
            cy += row_h + 1;
            row_h = 0;
        }
        places.push((cx, cy));
        cx += g.w + 1;
        row_h = row_h.max(g.h);
    }
    let atlas_h = (cy + row_h + 1).max(1);
    let mut atlas = vec![0u8; (ATLAS_W * atlas_h) as usize];
    for (g, (ax, ay)) in scene.glyphs.iter().zip(&places) {
        for y in 0..g.h {
            let dst = ((ay + y) * ATLAS_W + ax) as usize;
            let src = (y * g.w) as usize;
            atlas[dst..dst + g.w as usize].copy_from_slice(&g.coverage[src..src + g.w as usize]);
        }
    }
    let atlas_tex = device.create_texture_with_data(
        &queue,
        &wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d { width: ATLAS_W, height: atlas_h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &atlas,
    );
    let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());

    #[allow(clippy::cast_precision_loss)]
    let globals = [scene.width as f32, scene.height as f32, 0.0, 0.0];
    let gbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("globals"),
        contents: bytemuck::cast_slice(&globals),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: gbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_view) },
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&bgl)],
        immediate_size: 0,
    });
    let blend = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
    };
    let make = |vs: &str, fs: &str, attrs: &'static [wgpu::VertexAttribute], stride: u64| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(vs),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: stride,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: attrs,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    const RECT_ATTRS: &[wgpu::VertexAttribute] = &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32, 2 => Float32x4];
    const GLYPH_ATTRS: &[wgpu::VertexAttribute] = &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x4];
    // Offsets: RectInst has padding so color sits at 32; fix the attribute list explicitly.
    static RECT_A: [wgpu::VertexAttribute; 3] = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, offset: 16, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 2 },
    ];
    static GLYPH_A: [wgpu::VertexAttribute; 3] = [
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 0, shader_location: 0 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 16, shader_location: 1 },
        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 32, shader_location: 2 },
    ];
    let _ = (RECT_ATTRS, GLYPH_ATTRS);
    let rect_pipe = make("vs_rect", "fs_rect", &RECT_A, std::mem::size_of::<RectInst>() as u64);
    let glyph_pipe = make("vs_glyph", "fs_glyph", &GLYPH_A, std::mem::size_of::<GlyphInst>() as u64);

    let rects: Vec<RectInst> = scene
        .rects
        .iter()
        .map(|r| RectInst { rect: [r.x, r.y, r.w, r.h], radius: r.r, _pad: [0.0; 3], color: col(r.color) })
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let glyphs: Vec<GlyphInst> = scene
        .glyphs
        .iter()
        .zip(&places)
        .map(|(g, (ax, ay))| GlyphInst {
            dst: [g.x as f32, g.y as f32, g.w as f32, g.h as f32],
            src: [*ax as f32, *ay as f32],
            _pad: [0.0; 2],
            color: col(g.color),
        })
        .collect();
    let rbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&rects),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let gbuf2 = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&glyphs),
        usage: wgpu::BufferUsages::VERTEX,
    });

    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("target"),
        size: wgpu::Extent3d { width: scene.width, height: scene.height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let padded = (scene.width * 4).div_ceil(256) * 256;
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded * scene.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let clear = scene.background.map_or(wgpu::Color::TRANSPARENT, |c| {
        let a = f64::from(c.3) / 255.0;
        wgpu::Color {
            r: f64::from(c.0) / 255.0 * a,
            g: f64::from(c.1) / 255.0 * a,
            b: f64::from(c.2) / 255.0 * a,
            a,
        }
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &bind, &[]);
        if !rects.is_empty() {
            pass.set_pipeline(&rect_pipe);
            pass.set_vertex_buffer(0, rbuf.slice(..));
            #[allow(clippy::cast_possible_truncation)]
            pass.draw(0..6, 0..rects.len() as u32);
        }
        if !glyphs.is_empty() {
            pass.set_pipeline(&glyph_pipe);
            pass.set_vertex_buffer(0, gbuf2.slice(..));
            #[allow(clippy::cast_possible_truncation)]
            pass.draw(0..6, 0..glyphs.len() as u32);
        }
    }
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(scene.height) },
        },
        wgpu::Extent3d { width: scene.width, height: scene.height, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    let slice = out.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| format!("poll: {e}"))?;
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("map: {e}"))?;
    let data = slice.get_mapped_range().map_err(|e| format!("range: {e}"))?;
    let mut pixels = Vec::with_capacity((scene.width * scene.height * 4) as usize);
    for row in 0..scene.height {
        let s = (row * padded) as usize;
        pixels.extend_from_slice(&data[s..s + (scene.width * 4) as usize]);
    }
    drop(data);
    out.unmap();
    Ok((pixels, AdapterInfo { name: info.name, backend: format!("{:?}", info.backend) }))
}
