// SPDX-License-Identifier: Zlib

//! GPU backend: draws to a window surface, or to an image for tests.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::{Color, DrawList, RenderError};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rect: [f32; 4],
    color: [f32; 4],
    radius: f32,
}

const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32];

fn channel(v: u8) -> f32 {
    f32::from(v) / 255.0
}

fn gpu_error(e: impl std::fmt::Display) -> RenderError {
    RenderError::Gpu(e.to_string())
}

/// The graphics APIs to use. Windows uses Direct3D 12 (record 0009).
fn backends() -> wgpu::Backends {
    if cfg!(windows) {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::PRIMARY
    }
}

fn instance() -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends();
    wgpu::Instance::new(descriptor)
}

/// Device and pipeline, shared by window and image drawing.
struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    name: String,
}

impl Painter {
    fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        format: impl FnOnce(&wgpu::Adapter) -> Option<wgpu::TextureFormat>,
    ) -> Result<(Self, wgpu::Adapter, wgpu::TextureFormat), RenderError> {
        // The low-power GPU by default (record 0009).
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(gpu_error)?;
        let format = format(&adapter)
            .ok_or_else(|| RenderError::Gpu("no usable surface format".to_owned()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(gpu_error)?;

        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen size"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let info = adapter.get_info();
        let painter = Self {
            device,
            queue,
            pipeline,
            screen,
            bindings,
            name: format!("{} ({:?})", info.name, info.backend),
        };
        Ok((painter, adapter, format))
    }

    fn encode(
        &self,
        list: &DrawList,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> wgpu::CommandEncoder {
        #[allow(clippy::cast_precision_loss)] // Window sizes are far below 2^24.
        let size = [width as f32, height as f32, 0.0, 0.0];
        self.queue
            .write_buffer(&self.screen, 0, bytemuck::cast_slice(&size));
        let instances: Vec<Instance> = list
            .rects
            .iter()
            .filter(|r| r.visible())
            .map(|r| Instance {
                rect: [r.x, r.y, r.width, r.height],
                color: [
                    channel(r.color.r),
                    channel(r.color.g),
                    channel(r.color.b),
                    channel(r.color.a),
                ],
                radius: r.limited_radius(),
            })
            .collect();
        let buffer = (!instances.is_empty()).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::cast_slice(&instances),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });
        let Color { r, g, b, a } = list.background;
        let alpha = f64::from(a) / 255.0;
        let premultiplied = |v: u8| f64::from(v) / 255.0 * alpha;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: premultiplied(r),
                            g: premultiplied(g),
                            b: premultiplied(b),
                            a: alpha,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(buffer) = &buffer {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bindings, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..u32::try_from(instances.len()).unwrap_or(u32::MAX));
            }
        }
        encoder
    }
}

/// Draws to a window.
pub struct Gpu {
    painter: Painter,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Gpu {
    /// Connects to a window of `width` x `height` pixels.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if there is no GPU that can draw to it.
    pub fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        let instance = instance();
        let surface = instance.create_surface(target).map_err(gpu_error)?;
        // A format without sRGB conversion, so colors blend as on the CPU.
        let (painter, adapter, format) = Painter::new(&instance, Some(&surface), |adapter| {
            let formats = surface.get_capabilities(adapter).formats;
            formats
                .iter()
                .copied()
                .find(|f| !f.has_srgb_suffix())
                .or_else(|| formats.first().copied())
        })?;
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or_else(|| RenderError::Gpu("the window cannot be drawn to".to_owned()))?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&painter.device, &config);
        Ok(Self {
            painter,
            surface,
            config,
        })
    }

    /// GPU and graphics API in use.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.painter.name
    }

    /// Follows a change of window size. A zero size is ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 && (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.painter.device, &self.config);
        }
    }

    /// Draws and shows one frame. Returns `false` if the window cannot be drawn right now,
    /// for example while it is hidden.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if the surface is lost for good.
    pub fn draw(&mut self, list: &DrawList) -> Result<bool, RenderError> {
        use wgpu::CurrentSurfaceTexture as Current;
        let mut reconfigured = false;
        let frame = loop {
            match self.surface.get_current_texture() {
                Current::Success(frame) | Current::Suboptimal(frame) => break frame,
                Current::Timeout | Current::Occluded => return Ok(false),
                Current::Outdated | Current::Lost if !reconfigured => {
                    self.surface.configure(&self.painter.device, &self.config);
                    reconfigured = true;
                }
                other => return Err(RenderError::Gpu(format!("{other:?}"))),
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self
            .painter
            .encode(list, &view, self.config.width, self.config.height);
        self.painter.queue.submit([encoder.finish()]);
        self.painter.queue.present(frame);
        Ok(true)
    }
}

/// Draws `list` on the GPU into premultiplied RGBA bytes, to compare with the CPU backend.
///
/// # Errors
///
/// Returns [`RenderError`] if there is no GPU or the size is not possible.
pub fn render_to_image(list: &DrawList, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(RenderError::Size(width, height));
    }
    let (painter, _, format) =
        Painter::new(&instance(), None, |_| Some(wgpu::TextureFormat::Rgba8Unorm))?;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = painter.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    // Rows of a copy must be a multiple of 256 bytes.
    let row = width * 4;
    let padded = row.div_ceil(256) * 256;
    let buffer = painter.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = painter.encode(list, &view, width, height);
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        size,
    );
    painter.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        // The receiver is waiting below; if it is gone there is nothing to report.
        let _ = sender.send(result);
    });
    painter
        .device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(gpu_error)?;
    receiver.recv().map_err(gpu_error)?.map_err(gpu_error)?;
    let data = slice.get_mapped_range().map_err(gpu_error)?;
    Ok(data
        .chunks(padded as usize)
        .flat_map(|line| &line[..row as usize])
        .copied()
        .collect())
}
