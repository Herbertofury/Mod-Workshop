//! A single off-screen DX12 target. The current model, textures, pose and readback buffer
//! survive orbit/pan/lighting changes; switching models releases all previous input resources.
use super::*;
#[derive(Clone, Copy, PartialEq)]
struct PoseKey {
    clip: Option<usize>,
    time: f32,
    target: usize,
    morph: f32,
    lod: usize,
}
impl PoseKey {
    fn from_view(view: &View) -> Self {
        Self {
            clip: view.clip,
            time: if view.clip.is_some() { view.time } else { 0. },
            target: if view.morph != 0. { view.target } else { 0 },
            morph: view.morph,
            lod: view.lod,
        }
    }
}
struct Uploaded {
    id: u64,
    key: PoseKey,
    count: u32,
    vertex: gpu::Buffer,
    bind: gpu::BindGroup,
    bones: Vec<(Vec3, Vec3)>,
}
pub(super) struct Renderer {
    device: gpu::Device,
    queue: gpu::Queue,
    shader: gpu::ShaderModule,
    pipelines: [OnceLock<gpu::RenderPipeline>; 2],
    color: gpu::Texture,
    view: gpu::TextureView,
    depth: gpu::TextureView,
    readback: gpu::Buffer,
    uniform: gpu::Buffer,
    active: Option<Uploaded>,
}
const EXTENT: gpu::Extent3d = gpu::Extent3d {
    width: SIZE,
    height: SIZE,
    depth_or_array_layers: 1,
};
impl Renderer {
    pub fn new() -> Result<Self> {
        let mut desc = gpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = gpu::Backends::DX12;
        let instance = gpu::Instance::new(desc);
        let adapter =
            pollster::block_on(instance.request_adapter(&gpu::RequestAdapterOptions::default()))
                .map_err(msg)?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&gpu::DeviceDescriptor::default()))
                .map_err(msg)?;
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("Workshop model"),
            source: gpu::ShaderSource::Wgsl(include_str!("../model.wgsl").into()),
        });
        let target = |format, usage| {
            device.create_texture(&gpu::TextureDescriptor {
                label: None,
                size: EXTENT,
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let color = target(
            gpu::TextureFormat::Rgba8UnormSrgb,
            gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC,
        );
        let view = color.create_view(&Default::default());
        let depth = target(
            gpu::TextureFormat::Depth32Float,
            gpu::TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        let buffer = |size, usage| {
            device.create_buffer(&gpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let readback = buffer(
            u64::from(SIZE * SIZE * 4),
            gpu::BufferUsages::MAP_READ | gpu::BufferUsages::COPY_DST,
        );
        let uniform = buffer(
            192,
            gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
        );
        Ok(Self {
            device,
            queue,
            shader,
            pipelines: Default::default(),
            color,
            view,
            depth,
            readback,
            uniform,
            active: None,
        })
    }
    fn pipeline(&self, detailed: bool) -> &gpu::RenderPipeline {
        self.pipelines[detailed as usize].get_or_init(||{
        self.device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("Workshop preview"),
            layout: None,
            vertex: gpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(gpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: gpu::VertexStepMode::Vertex,
                    attributes: &gpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32x4],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(gpu::DepthStencilState {
                format: gpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(gpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(gpu::FragmentState {
                module: &self.shader,
                entry_point: Some(if detailed{"fs"}else{"plain"}),
                compilation_options: Default::default(),
                targets: &[Some(gpu::TextureFormat::Rgba8UnormSrgb.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
})
    }
    fn materials(&self, model: &Model) -> gpu::BindGroup {
        let images = &model.textures;
        let d = &self.device;
        if model.materials.is_empty() {
            return d.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("Orbit controls"),
                layout: &self.pipeline(false).get_bind_group_layout(0),
                entries: &[gpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                }],
            });
        }
        let mut slots = Vec::with_capacity(model.materials.len() * 48);
        for m in &model.materials {
            m.append(&mut slots)
        }
        let parameters = d.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: Some("Material slots"),
            contents: bytemuck::cast_slice(&slots),
            usage: gpu::BufferUsages::STORAGE,
        });
        let edge = images.first().map_or(1, |i| i.width());
        let size = gpu::Extent3d {
            width: edge,
            height: edge,
            depth_or_array_layers: images.len().max(1) as u32,
        };
        let texture = d.create_texture(&gpu::TextureDescriptor {
            label: Some("Material maps"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format: gpu::TextureFormat::Rgba8Unorm,
            usage: gpu::TextureUsages::COPY_DST | gpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (z, image) in images.iter().enumerate() {
            self.queue.write_texture(
                gpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: gpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: z as u32,
                    },
                    aspect: gpu::TextureAspect::All,
                },
                image.as_raw(),
                gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(edge * 4),
                    rows_per_image: Some(edge),
                },
                gpu::Extent3d {
                    depth_or_array_layers: 1,
                    ..size
                },
            );
        }
        let textures = texture.create_view(&gpu::TextureViewDescriptor {
            dimension: Some(gpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = d.create_sampler(&gpu::SamplerDescriptor {
            address_mode_u: gpu::AddressMode::Repeat,
            address_mode_v: gpu::AddressMode::Repeat,
            mag_filter: gpu::FilterMode::Linear,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });
        d.create_bind_group(&gpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline(true).get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                gpu::BindGroupEntry {
                    binding: 1,
                    resource: gpu::BindingResource::TextureView(&textures),
                },
                gpu::BindGroupEntry {
                    binding: 3,
                    resource: parameters.as_entire_binding(),
                },
                gpu::BindGroupEntry {
                    binding: 2,
                    resource: gpu::BindingResource::Sampler(&sampler),
                },
            ],
        })
    }
    fn prepare(&mut self, model: &Model, view: &View) -> Result<()> {
        let key = PoseKey::from_view(view);
        if self
            .active
            .as_ref()
            .is_some_and(|a| a.id == model.key && a.key == key)
        {
            return Ok(());
        }
        let mut sample;
        let frame = if view.clip.is_some() || view.morph != 0. || view.lod != 0 {
            sample = model.rig.as_ref().ok_or("No active rig")?.sample(view)?;
            model.bounds.apply(&mut sample)?;
            &sample
        } else {
            &model.rest
        };
        let count = frame.points.len() as u32;
        let data = bytemuck::cast_slice(&frame.points);
        let vertex = || {
            self.device
                .create_buffer_init(&gpu::util::BufferInitDescriptor {
                    label: Some("Posed mesh"),
                    contents: data,
                    usage: gpu::BufferUsages::VERTEX | gpu::BufferUsages::COPY_DST,
                })
        };
        if let Some(a) = self.active.as_mut().filter(|a| a.id == model.key) {
            if a.vertex.size() < data.len() as u64 {
                a.vertex = vertex()
            } else {
                self.queue.write_buffer(&a.vertex, 0, data)
            }
            a.count = count;
            a.key = key;
            a.bones.clone_from(&frame.bones);
        } else {
            self.active = None;
            let bind = self.materials(model);
            self.active = Some(Uploaded {
                id: model.key,
                key,
                count,
                vertex: vertex(),
                bind,
                bones: frame.bones.clone(),
            })
        }
        Ok(())
    }
    pub fn draw(&mut self, model: &Model, view: &View) -> Result<image::RgbaImage> {
        self.prepare(model, view)?;
        let a = self.active.as_ref().ok_or("Missing posed geometry")?;
        let d = &self.device;
        let out = &self.readback;
        let mut camera = [[0.; 4]; 12];
        camera[0] = [
            view.yaw,
            view.pitch,
            view.zoom,
            if view.wire { 1. } else { 0. },
        ];
        camera[1] = [
            view.pan[0] * 2.,
            -view.pan[1] * 2.,
            view.light,
            view.exposure.clamp(-16., 16.).exp2(),
        ];
        camera[2][0] = view.material.map_or(-1., |i| i as f32);
        if let Some(lighting) = view.lighting {
            camera[2][1] = 1.;
            camera[3..].copy_from_slice(&lighting.0)
        }
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&camera));
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT),
                        store: gpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(gpu::Operations {
                        load: gpu::LoadOp::Clear(1.),
                        store: gpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(self.pipeline(!model.materials.is_empty()));
            pass.set_bind_group(0, &a.bind, &[]);
            pass.set_vertex_buffer(0, a.vertex.slice(..));
            pass.draw(0..a.count, 0..1);
        }
        enc.copy_texture_to_buffer(
            self.color.as_image_copy(),
            gpu::TexelCopyBufferInfo {
                buffer: out,
                layout: gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            EXTENT,
        );
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        out.slice(..).map_async(gpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        d.poll(gpu::PollType::wait_indefinitely()).map_err(msg)?;
        rx.recv().map_err(msg)?.map_err(msg)?;
        let data = out.slice(..).get_mapped_range().map_err(msg)?.to_vec();
        out.unmap();
        let mut image =
            image::RgbaImage::from_vec(SIZE, SIZE, data).ok_or("Failed to read preview")?;
        if view.skeleton {
            overlay(&mut image, view, &a.bones)
        }
        Ok(image)
    }
}
/// In-front skeleton overlay, with the same orthographic camera as the vertex shader.
/// Clip first so offscreen bones cannot trigger unbounded stepping.
fn overlay(out: &mut image::RgbaImage, view: &View, bones: &[(Vec3, Vec3)]) {
    use glam::Vec2;
    let (sy, cy) = view.yaw.sin_cos();
    let (sp, cp) = view.pitch.sin_cos();
    let project = |p: Vec3| {
        let x = cy * p.x + sy * p.z;
        let z = cy * p.z - sy * p.x;
        let y = cp * p.y - sp * z;
        (Vec2::from_array(view.pan) + Vec2::splat(0.5) + Vec2::new(x, -y) * (view.zoom * 0.5))
            * SIZE as f32
    };
    let mut dot = |p: Vec2, r: i32, fill: [u8; 4]| {
        if !p.is_finite() || p.min_element() < -8. || p.max_element() > SIZE as f32 + 8. {
            return;
        }
        for i in -r..=r {
            for j in -r..=r {
                let x = p.x.round() as i32 + i;
                let y = p.y.round() as i32 + j;
                let d = i * i + j * j;
                if d <= r * r
                    && let Some(px) = out.get_pixel_mut_checked(x as u32, y as u32)
                {
                    *px = image::Rgba(fill)
                }
            }
        }
    };
    for &(a, b) in bones {
        let a = project(a);
        let b = project(b);
        let delta = b - a;
        if !a.is_finite() || !delta.is_finite() {
            continue;
        }
        let (mut lo, mut hi) = (0f32, 1f32);
        for j in 0..2 {
            if delta[j].abs() < 1e-6 {
                continue;
            }
            let m = -a[j] / delta[j];
            let n = (SIZE as f32 - a[j]) / delta[j];
            lo = lo.max(m.min(n));
            hi = hi.min(m.max(n));
        }
        if hi <= lo {
            continue;
        }
        let d = delta * (hi - lo);
        let n = (d.abs().max_element().ceil() as u32).clamp(1, SIZE);
        // Complete the outline first. Otherwise every dot paints over its predecessor.
        for (size, color) in [(2, [16, 28, 50, 255]), (1, [65, 243, 248, 255])] {
            for k in 0..=n {
                dot(a + delta * lo + d * (k as f32 / n as f32), size, color);
            }
        }
    }
    for &(p, _) in bones {
        dot(project(p), 5, [16, 28, 50, 255]);
        dot(project(p), 4, [255, 181, 60, 255])
    }
}
