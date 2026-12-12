//! Bounded local glTF/GLB preview. Reads only the verified model and manifest siblings.
//! Static geometry, node transforms and material factors; no external URI fetching.
use super::*;
use glam::{Mat4, Vec3};
use std::sync::{Mutex, OnceLock};
use wgpu::{self as gpu, util::DeviceExt};
type Vertex = [f32; 9];
pub struct Model {
    points: Vec<Vertex>,
    pub triangles: usize,
}
fn component(b: &[u8], kind: u64, norm: bool) -> Result<f32> {
    let (f, scale) = match kind {
        5120 => (b[0] as i8 as f32, 127.),
        5121 => (b[0] as f32, 255.),
        5122 => (i16::from_le_bytes([b[0], b[1]]) as f32, 32767.),
        5123 => (u16::from_le_bytes([b[0], b[1]]) as f32, 65535.),
        5125 => (
            u32::from_le_bytes(b[..4].try_into().unwrap()) as f32,
            4294967295.,
        ),
        5126 => (f32::from_le_bytes(b[..4].try_into().unwrap()), 1.),
        _ => return Err("Unsupported component".into()),
    };
    if !f.is_finite() {
        return Err("Invalid vertex".into());
    }
    Ok(if norm { (f / scale).max(-1.) } else { f })
}
fn number(v: &Value) -> Result<usize> {
    v.as_u64()
        .and_then(|u| usize::try_from(u).ok())
        .filter(|x| *x <= 256 << 20)
        .ok_or_else(|| "Invalid buffer index".to_owned())
}
fn values<const N: usize>(doc: &Value, buf: &[Vec<u8>], idx: &Value) -> Result<Vec<[f32; N]>> {
    let a = &doc["accessors"][number(idx)?];
    if !a["sparse"].is_null() || a["type"] != if N == 1 { "SCALAR" } else { "VEC3" } {
        return Err("Unsupported sparse or typed accessor".into());
    }
    let v = &doc["bufferViews"][number(&a["bufferView"])?];
    let data = buf
        .get(number(&v["buffer"])?)
        .ok_or("Missing model buffer")?;
    let offset = |v: &Value| {
        if v["byteOffset"].is_null() {
            Ok(0)
        } else {
            number(&v["byteOffset"])
        }
    };
    let start = offset(v)?;
    let len = number(&v["byteLength"])?;
    let data = data
        .get(start..start + len)
        .ok_or("Bad buffer view")?
        .get(offset(a)?..)
        .ok_or("Bad accessor offset")?;
    let k = a["componentType"].as_u64().ok_or("No component type")?;
    let bytes = match k {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err("Invalid component".into()),
    };
    let stride = if v["byteStride"].is_null() {
        bytes * N
    } else {
        number(&v["byteStride"])?
    };
    let count = number(&a["count"])?;
    if count == 0
        || count > 3_000_000
        || stride < bytes * N
        || stride > 252
        || (count - 1) * stride + bytes * N > data.len()
    {
        return Err("Accessor outside preview limits".into());
    }
    (0..count)
        .map(|i| {
            let mut p = [0.; N];
            for (j, x) in p.iter_mut().enumerate() {
                *x = component(&data[i * stride + j * bytes..], k, a["normalized"] == true)?;
            }
            Ok(p)
        })
        .collect()
}
impl Model {
    pub fn supports(ext: &str) -> bool {
        matches!(
            ext,
            "glb" | "gltf" | "vrm" | "obj" | "stl" | "ply" | "fbx" | "tcraft"
        )
    }
    pub fn load(lib: &Library, a: &Asset) -> Result<Self> {
        if a.bytes > 96 << 20
            || a.dependencies.iter().map(|d| d.bytes as u128).sum::<u128>() > 256 << 20
        {
            return Err("Large model requires offline inspection".into());
        }
        let a = lib.verify(&a.id).map_err(msg)?;
        let path = if a.format == "tcraft" {
            lib.embedded_mesh(&a)
                .map_err(msg)?
                .ok_or("No embedded mesh")?
        } else {
            lib.path(&a).map_err(msg)?
        };
        if !path.extension().is_some_and(|ext| {
            ["vrm", "glb", "gltf"]
                .iter()
                .any(|f| ext.eq_ignore_ascii_case(f))
        }) {
            return Self::normalized(lib.preview_vertices(&a).map_err(msg)?);
        }
        if fs::metadata(&path).map_err(msg)?.len() > 96 << 20 {
            return Err("Large embedded mesh".into());
        }
        let file = fs::read(&path).map_err(msg)?;
        let (json, bin) = if file.starts_with(b"glTF") {
            let glb = gltf::binary::Glb::from_slice(&file).map_err(msg)?;
            (glb.json.into_owned(), glb.bin.map(|v| v.into_owned()))
        } else {
            (file, None)
        };
        let doc: Value = serde_json::from_slice(&json).map_err(msg)?;
        let mut buffers = vec![];
        let mut bin = bin;
        let mut budget = 256usize << 20;
        for b in doc["buffers"].as_array().ok_or("Missing buffers")? {
            let bytes = if let Some(uri) = b["uri"].as_str() {
                let d = a
                    .dependencies
                    .iter()
                    .find(|d| d.path == uri)
                    .ok_or("Buffer is not a verified sibling")?;
                if d.bytes > budget as u64 {
                    return Err("Large buffer".into());
                }
                fs::read(path.parent().unwrap().join(&d.path)).map_err(msg)?
            } else {
                bin.take().ok_or("No binary chunk")?
            };
            budget = budget
                .checked_sub(bytes.len())
                .ok_or("Oversized buffer set")?;
            buffers.push(bytes);
        }
        let mut points = vec![];
        let scene = doc["scene"].as_u64().unwrap_or(0) as usize;
        let mut todo = vec![];
        for n in doc["scenes"][scene]["nodes"]
            .as_array()
            .ok_or("Missing default scene")?
        {
            todo.push((number(n)?, Mat4::IDENTITY));
        }
        let mut seen = std::collections::HashSet::new();
        while let Some((id, parent)) = todo.pop() {
            if !seen.insert(id) || seen.len() > 100_000 {
                return Err("Invalid scene tree".into());
            }
            let node = &doc["nodes"][id];
            let matrix = if node["matrix"].is_array() {
                Mat4::from_cols_array(&serde_json::from_value(node["matrix"].clone()).map_err(msg)?)
            } else {
                let arr = |s: &str, def: [f32; 3]| {
                    Vec3::from_array(serde_json::from_value(node[s].clone()).unwrap_or(def))
                };
                Mat4::from_scale_rotation_translation(
                    arr("scale", [1.; 3]),
                    glam::Quat::from_array(
                        serde_json::from_value(node["rotation"].clone())
                            .unwrap_or([0., 0., 0., 1.]),
                    ),
                    arr("translation", [0.; 3]),
                )
            };
            let transform = parent * matrix;
            for n in node["children"].as_array().into_iter().flatten() {
                todo.push((number(n)?, transform))
            }
            if node["mesh"].is_null() {
                continue;
            }
            for p in doc["meshes"][number(&node["mesh"])?]["primitives"]
                .as_array()
                .ok_or("Missing primitives")?
            {
                if p["mode"].as_u64().unwrap_or(4) != 4 {
                    return Err("Only triangle meshes supported".into());
                }
                let positions = values::<3>(&doc, &buffers, &p["attributes"]["POSITION"])?;
                let idx: Vec<usize> = if p["indices"].is_null() {
                    (0..positions.len()).collect()
                } else {
                    values::<1>(&doc, &buffers, &p["indices"])?
                        .into_iter()
                        .map(|v| v[0] as usize)
                        .collect()
                };
                if points.len() + idx.len() > 3_000_000 || !idx.len().is_multiple_of(3) {
                    return Err("Geometry outside preview limits".into());
                }
                let c: [f32; 4] = p["material"]
                    .as_u64()
                    .and_then(|m| {
                        serde_json::from_value(
                            doc["materials"][m as usize]["pbrMetallicRoughness"]["baseColorFactor"]
                                .clone(),
                        )
                        .ok()
                    })
                    .unwrap_or([0.59, 0.65, 0.72, 1.]);
                for tri in idx.as_chunks::<3>().0 {
                    let mut pos = [Vec3::ZERO; 3];
                    for (i, j) in tri.iter().enumerate() {
                        pos[i] = transform.transform_point3(Vec3::from_array(
                            *positions.get(*j).ok_or("Bad triangle")?,
                        ));
                        if !pos[i].is_finite() {
                            return Err("Invalid position".into());
                        }
                    }
                    let normal = (pos[1] - pos[0]).cross(pos[2] - pos[0]).normalize_or_zero();
                    for v in pos {
                        points.push([
                            v.x, v.y, v.z, normal.x, normal.y, normal.z, c[0], c[1], c[2],
                        ])
                    }
                }
            }
        }
        Self::normalized(points)
    }
    fn normalized(mut points: Vec<Vertex>) -> Result<Self> {
        if points.is_empty() || points.len() > 3_000_000 || !points.len().is_multiple_of(3) {
            return Err("Triangle budget or alignment invalid".into());
        }
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = -lo;
        for p in &points {
            if p.iter().any(|v| !v.is_finite()) {
                return Err("Non-finite vertex data".into());
            }
            let v = Vec3::from_slice(p);
            lo = lo.min(v);
            hi = hi.max(v)
        }
        let center = (lo + hi) * 0.5;
        let extent = (hi - lo).max_element();
        if !extent.is_finite() || extent <= 0. {
            return Err("Empty bounds".into());
        }
        for p in &mut points {
            let v = (Vec3::from_slice(p) - center) / extent;
            p[..3].copy_from_slice(&v.to_array())
        }
        Ok(Self {
            triangles: points.len() / 3,
            points,
        })
    }
    pub fn render(&self, yaw: f32, pitch: f32, zoom: f32, wire: bool) -> Result<image::RgbaImage> {
        static GPU: OnceLock<Result<Mutex<Renderer>>> = OnceLock::new();
        let gpu = GPU
            .get_or_init(|| Renderer::new().map(Mutex::new))
            .as_ref()
            .map_err(Clone::clone)?;
        gpu.lock()
            .map_err(msg)?
            .draw(&self.points, yaw, pitch, zoom, wire)
    }
}
struct Renderer {
    device: gpu::Device,
    queue: gpu::Queue,
    pipeline: gpu::RenderPipeline,
}
const SIZE: u32 = 640;
impl Renderer {
    fn new() -> Result<Self> {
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
            source: gpu::ShaderSource::Wgsl(include_str!("model.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("Workshop preview"),
            layout: None,
            vertex: gpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(gpu::VertexBufferLayout {
                    array_stride: 36,
                    step_mode: gpu::VertexStepMode::Vertex,
                    attributes: &gpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3],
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
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(gpu::TextureFormat::Rgba8UnormSrgb.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Ok(Self {
            device,
            queue,
            pipeline,
        })
    }
    fn draw(
        &self,
        verts: &[Vertex],
        yaw: f32,
        pitch: f32,
        zoom: f32,
        wire: bool,
    ) -> Result<image::RgbaImage> {
        let d = &self.device;
        let size = gpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        };
        let tex = |format, usage| {
            d.create_texture(&gpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let color = tex(
            gpu::TextureFormat::Rgba8UnormSrgb,
            gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC,
        );
        let depth = tex(
            gpu::TextureFormat::Depth32Float,
            gpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let v = d.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(verts),
            usage: gpu::BufferUsages::VERTEX,
        });
        let uni = d.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[yaw, pitch, zoom, if wire { 1. } else { 0. }]),
            usage: gpu::BufferUsages::UNIFORM,
        });
        let bind = d.create_bind_group(&gpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[gpu::BindGroupEntry {
                binding: 0,
                resource: uni.as_entire_binding(),
            }],
        });
        let out = d.create_buffer(&gpu::BufferDescriptor {
            label: None,
            size: u64::from(SIZE * SIZE * 4),
            usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &color.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT),
                        store: gpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                    view: &depth.create_view(&Default::default()),
                    depth_ops: Some(gpu::Operations {
                        load: gpu::LoadOp::Clear(1.),
                        store: gpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.draw(0..verts.len() as u32, 0..1);
        }
        enc.copy_texture_to_buffer(
            color.as_image_copy(),
            gpu::TexelCopyBufferInfo {
                buffer: &out,
                layout: gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            size,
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
        image::RgbaImage::from_vec(SIZE, SIZE, data).ok_or("Failed to read preview".into())
    }
}
