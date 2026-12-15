//! Persistent per-pane mask textures and instance buffers. Iced owns the
//! device and render pass. A new device recreates all uploads from CPU rows.
use crate::diagnostics::{GLYPH_UPLOADS, GPU_BYTES, ROW_UPLOADS};
use iced::{advanced::graphics::Viewport, Rectangle};
use iced_wgpu::{primitive, wgpu};
use std::sync::atomic::Ordering::Relaxed;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

pub(super) const SIDE: u32 = 2048;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    pub pos: [i32; 2],
    pub rect: [u16; 4],
    pub ink: [u8; 4],
}

#[derive(Debug)]
pub(super) struct Mask {
    pub rect: [u16; 4],
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub(super) struct Strip {
    pub slot: u32,
    pub y: i32,
    pub glyphs: Arc<Vec<Instance>>,
}

#[derive(Debug)]
pub(super) struct Frame {
    pub generation: u64,
    pub masks: Arc<Vec<Arc<Mask>>>,
    pub cols: u32,
    pub height: u32,
    pub strips: Vec<Strip>,
}

const STRIDE: u64 = std::mem::size_of::<Instance>() as u64;

pub(super) struct Pipeline {
    program: wgpu::RenderPipeline,
    panes: HashMap<u64, Pane>,
}

struct Pane {
    active: bool,
    atlas: wgpu::Texture,
    bindings: wgpu::BindGroup,
    pane: wgpu::Buffer,
    bounds: [f32; 4],
    uploaded: usize,
    vertices: wgpu::Buffer,
    slots: Vec<Weak<Vec<Instance>>>,
}

impl primitive::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("terminal.wgsl"));
        let program = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Lumen terminal masks"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module, entry_point: Some("vs"), compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Sint32x2, 1 => Uint16x4, 2 => Unorm8x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module, entry_point: Some("fs"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None, multisample: Default::default(), multiview: None, cache: None,
        });
        Self {
            program,
            panes: HashMap::new(),
        }
    }

    fn trim(&mut self) {
        self.panes
            .retain(|_, pane| std::mem::take(&mut pane.active));
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        GPU_BYTES.fetch_sub(
            self.vertices.size() + u64::from(SIDE * self.atlas.height()),
            Relaxed,
        );
    }
}

impl Pane {
    fn new(
        device: &wgpu::Device,
        program: &wgpu::RenderPipeline,
        frame: &Frame,
        height: u32,
    ) -> Self {
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Lumen glyph atlas"),
            size: wgpu::Extent3d {
                width: SIDE,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let pane = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lumen viewport"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lumen terminal bindings"),
            layout: &program.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: pane.as_entire_binding(),
                },
            ],
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Lumen grid rows"),
            size: STRIDE * u64::from(frame.cols) * frame.strips.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        GPU_BYTES.fetch_add(vertices.size() + u64::from(SIDE * height), Relaxed);
        Self {
            active: false,
            atlas,
            pane,
            bindings,
            vertices,
            slots: frame.strips.iter().map(|_| Weak::new()).collect(),
            bounds: [0.; 4],
            uploaded: 0,
        }
    }
}

impl primitive::Primitive for Frame {
    type Pipeline = Pipeline;
    fn prepare(
        &self,
        pipeline: &mut Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let height = self.height.max(256).next_power_of_two();
        let gpu = pipeline
            .panes
            .entry(self.generation)
            .or_insert_with(|| Pane::new(device, &pipeline.program, self, height));
        if gpu.atlas.height() < height {
            *gpu = Pane::new(device, &pipeline.program, self, height);
        }
        gpu.active = true;
        let b = *bounds * viewport.scale_factor();
        let coords = [b.x, b.y, b.width, b.height];
        if gpu.bounds != coords {
            queue.write_buffer(&gpu.pane, 0, bytemuck::cast_slice(&coords));
            gpu.bounds = coords;
        }
        for mask in &self.masks[gpu.uploaded..] {
            let [x, y, width, height] = mask.rect.map(u32::from);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu.atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &mask.bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        GLYPH_UPLOADS.fetch_add((self.masks.len() - gpu.uploaded) as u64, Relaxed);
        gpu.uploaded = self.masks.len();
        let mut changed = 0;
        for row in &self.strips {
            let slot = &mut gpu.slots[row.slot as usize];
            if !row.glyphs.is_empty() && slot.as_ptr() != Arc::as_ptr(&row.glyphs) {
                queue.write_buffer(
                    &gpu.vertices,
                    STRIDE * u64::from(row.slot * self.cols),
                    bytemuck::cast_slice(row.glyphs.as_slice()),
                );
                *slot = Arc::downgrade(&row.glyphs);
                changed += 1;
            }
        }
        ROW_UPLOADS.fetch_add(changed, Relaxed);
    }

    fn draw(&self, pipeline: &Pipeline, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let gpu = &pipeline.panes[&self.generation];
        pass.set_pipeline(&pipeline.program);
        pass.set_bind_group(0, &gpu.bindings, &[]);
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        for row in &self.strips {
            if row.glyphs.is_empty() {
                continue;
            }
            let vertex = ((row.y + 65536) as u32) * 4;
            let start = row.slot * self.cols;
            pass.draw(vertex..vertex + 4, start..start + row.glyphs.len() as u32);
        }
        true
    }
}
