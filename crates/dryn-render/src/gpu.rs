// SPDX-License-Identifier: Zlib

//! GPU backend: draws to a window surface, or to an image for tests.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::atlas::Atlas;
use crate::{Clip, Color, DrawList, Glyph, Item, RenderError, RoundRect};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rect: [f32; 4],
    color: [f32; 4],
    radius: f32,
    is_glyph: f32,
    texel: [f32; 2],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32, 3 => Float32, 4 => Float32x2
];

/// First and largest sides of the glyph texture.
const ATLAS_SIZE: u32 = 512;
const MAX_ATLAS_SIZE: u32 = 4096;

fn channel(v: u8) -> f32 {
    f32::from(v) / 255.0
}

fn color(c: Color) -> [f32; 4] {
    [channel(c.r), channel(c.g), channel(c.b), channel(c.a)]
}

fn rect_instance(r: &RoundRect) -> Instance {
    Instance {
        rect: [r.x, r.y, r.width, r.height],
        color: color(r.color),
        radius: r.limited_radius(),
        is_glyph: 0.0,
        texel: [0.0; 2],
    }
}

#[allow(clippy::cast_precision_loss)] // Pixel positions are far below 2^24.
fn glyph_instance(glyph: &Glyph, (x, y): (u32, u32)) -> Instance {
    Instance {
        rect: [
            glyph.x as f32,
            glyph.y as f32,
            glyph.image.width() as f32,
            glyph.image.height() as f32,
        ],
        color: color(glyph.color),
        radius: 0.0,
        is_glyph: 1.0,
        texel: [x as f32, y as f32],
    }
}

/// Quads that share a clip. They end where the next batch begins.
struct Batch {
    start: usize,
    clip: Option<Clip>,
}

/// The texture that holds glyph images and the bindings that point at it.
struct Glyphs {
    atlas: Atlas,
    texture: wgpu::Texture,
    bindings: wgpu::BindGroup,
}

impl Glyphs {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        screen: &wgpu::Buffer,
        size: u32,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyphs"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: screen.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        Self {
            atlas: Atlas::new(size),
            texture,
            bindings,
        }
    }

    /// Where a glyph is in the texture, uploading it if new. `None` when it is full.
    fn place(&mut self, queue: &wgpu::Queue, glyph: &Glyph) -> Option<(u32, u32)> {
        let image = &glyph.image;
        if let Some(place) = self.atlas.find(image.id()) {
            return Some(place);
        }
        let (width, height) = (image.width(), image.height());
        let (x, y) = self.atlas.add(image.id(), width, height)?;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            image.coverage(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Some((x, y))
    }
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
    layout: wgpu::BindGroupLayout,
    glyphs: Glyphs,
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
        // Some systems offer a GPU that is a program. For a window, our own drawing on the CPU
        // takes less.
        let info = adapter.get_info();
        if surface.is_some() && info.device_type == wgpu::DeviceType::Cpu {
            return Err(RenderError::Gpu(format!("{} is not a real one", info.name)));
        }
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
        let glyphs = Glyphs::new(&device, &layout, &screen, ATLAS_SIZE);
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
            layout,
            glyphs,
            name: format!("{} ({:?})", info.name, info.backend),
        };
        Ok((painter, adapter, format))
    }

    /// The quads to draw. The glyph texture is emptied, and then grown, if the frame does not
    /// fit in it.
    fn instances(&mut self, list: &DrawList) -> (Vec<Instance>, Vec<Batch>) {
        let mut emptied = false;
        loop {
            let mut instances = Vec::with_capacity(list.items.len());
            let mut batches = vec![Batch {
                start: 0,
                clip: None,
            }];
            let mut full = false;
            for item in &list.items {
                match item {
                    Item::Rect(r) if r.visible() => instances.push(rect_instance(r)),
                    Item::Rect(_) => {}
                    Item::Clip(clip) => batches.push(Batch {
                        start: instances.len(),
                        clip: *clip,
                    }),
                    Item::Glyph(glyph) => match self.glyphs.place(&self.queue, glyph) {
                        Some(place) => instances.push(glyph_instance(glyph, place)),
                        None => full = true,
                    },
                }
            }
            let size = self.glyphs.atlas.size();
            // At the largest size, glyphs that still do not fit are left out.
            if !full || (emptied && size >= MAX_ATLAS_SIZE) {
                return (instances, batches);
            }
            let next = if emptied { size * 2 } else { size };
            emptied = true;
            self.glyphs = Glyphs::new(&self.device, &self.layout, &self.screen, next);
        }
    }

    fn encode(
        &mut self,
        list: &DrawList,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> wgpu::CommandEncoder {
        #[allow(clippy::cast_precision_loss)] // Window sizes are far below 2^24.
        let size = [width as f32, height as f32, 0.0, 0.0];
        self.queue
            .write_buffer(&self.screen, 0, bytemuck::cast_slice(&size));
        let (instances, batches) = self.instances(list);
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
                pass.set_bind_group(0, &self.glyphs.bindings, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                let index = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
                for (i, batch) in batches.iter().enumerate() {
                    let end = batches.get(i + 1).map_or(instances.len(), |b| b.start);
                    let [(left, right), (top, bottom)] = batch
                        .clip
                        .map_or([(0, width), (0, height)], |c| c.within(width, height));
                    if batch.start < end && left < right && top < bottom {
                        pass.set_scissor_rect(left, top, right - left, bottom - top);
                        pass.draw(0..6, index(batch.start)..index(end));
                    }
                }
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

/// A window that will be drawn on the GPU. Finding the GPU is slow, so it has three steps: this
/// one and [`Found::open`] in the thread of the window, and [`Link::find`] in any other.
pub struct Link {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
}

impl Link {
    /// Prepares a window.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if nothing can draw to it.
    pub fn new(target: impl Into<wgpu::SurfaceTarget<'static>>) -> Result<Self, RenderError> {
        let instance = instance();
        let surface = instance.create_surface(target).map_err(gpu_error)?;
        Ok(Self { instance, surface })
    }

    /// Finds a GPU and prepares it.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if there is no GPU that can draw to the window.
    pub fn find(self) -> Result<Found, RenderError> {
        let Self { instance, surface } = self;
        // A format without sRGB conversion, so colors blend as on the CPU.
        let (painter, adapter, format) = Painter::new(&instance, Some(&surface), |adapter| {
            let formats = surface.get_capabilities(adapter).formats;
            formats
                .iter()
                .copied()
                .find(|f| !f.has_srgb_suffix())
                .or_else(|| formats.first().copied())
        })?;
        Ok(Found {
            painter,
            surface,
            adapter,
            format,
        })
    }
}

/// A GPU ready to draw to a window.
pub struct Found {
    painter: Painter,
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    format: wgpu::TextureFormat,
}

impl Found {
    /// Starts drawing to the window, of `width` x `height` pixels. From here on, nothing else
    /// can draw to it.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::Gpu`] if the window cannot be drawn to.
    pub fn open(self, width: u32, height: u32) -> Result<Gpu, RenderError> {
        let Self {
            painter,
            surface,
            adapter,
            format,
        } = self;
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or_else(|| RenderError::Gpu("the window cannot be drawn to".to_owned()))?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&painter.device, &config);
        Ok(Gpu {
            painter,
            surface,
            config,
        })
    }
}

impl Gpu {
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
    let (mut painter, _, format) =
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
