//! Bounded local glTF/GLB preview. Reads only the verified model and manifest siblings.
//! Node animation, skinning and material previews stay local. Orbit changes reuse the uploaded pose.
mod asset;
mod motion;
mod renderer;
mod rig;
use super::*;
pub use asset::Material;
use glam::{Mat4, Vec3};
use renderer::Renderer;
use rig::{Frame, Rig};
use std::sync::{Mutex, OnceLock};
use wgpu::{self as gpu, util::DeviceExt};
type Vertex = [f32; 16];
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_MODEL: AtomicU64 = AtomicU64::new(1);
const SIZE: u32 = 640;
/// Diffuse image-based lighting projected from an HDR or OpenEXR panorama.
/// Copy this small value into the camera. The source image can then be released.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting(pub(crate) [[f32; 4]; 9]);

/// Angles are radians, pan uses viewport fractions (+right, +down), exposure uses stops.
/// Time is in seconds, clamped to the track endpoints. None shows the authored rest pose.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub wire: bool,
    pub light: f32,
    pub lighting: Option<Lighting>,
    pub exposure: f32,
    pub clip: Option<usize>,
    pub time: f32,
    pub skeleton: bool,
    pub morph: f32,
    pub target: usize,
    pub material: Option<usize>,
    pub lod: usize,
}
impl Default for View {
    fn default() -> Self {
        Self {
            yaw: 0.52,
            pitch: 0.32,
            zoom: 1.55,
            pan: [0.; 2],
            wire: false,
            light: 0.,
            lighting: None,
            exposure: 0.,
            clip: None,
            time: 0.,
            skeleton: false,
            morph: 0.,
            target: 0,
            material: None,
            lod: 0,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
}
pub struct Model {
    key: u64,
    rest: Frame,
    bounds: Bounds,
    rig: Option<Rig>,
    pub triangles: usize,
    clips: Vec<Clip>,
    materials: Vec<Material>,
    textures: Vec<image::RgbaImage>,
}
#[derive(Clone, Copy)]
struct Bounds {
    center: Vec3,
    extent: f32,
}
impl Bounds {
    fn measure(points: &[Vertex]) -> Result<Self> {
        if points.is_empty() || points.len() > 3_000_000 || !points.len().is_multiple_of(3) {
            return Err("Triangle budget or alignment invalid".into());
        }
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = -lo;
        for p in points {
            let v = Vec3::from_slice(p);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        let center = (lo + hi) * 0.5;
        let extent = (hi - lo).max_element();
        if !center.is_finite() || !extent.is_finite() || extent <= 0. {
            return Err("Empty model bounds".into());
        }
        Ok(Self { center, extent })
    }
    fn apply(&self, frame: &mut Frame) -> Result<()> {
        let normalize = |p: Vec3| (p - self.center) / self.extent;
        for p in &mut frame.points {
            let v = normalize(Vec3::from_slice(p));
            p[..3].copy_from_slice(&v.to_array());
            if p.iter().any(|x| !x.is_finite()) {
                return Err("Non-finite model attributes".into());
            }
        }
        for (a, b) in &mut frame.bones {
            *a = normalize(*a);
            *b = normalize(*b)
        }
        Ok(())
    }
}
fn array<const N: usize>(v: &Value, default: [f32; N]) -> Result<[f32; N]> {
    if v.is_null() {
        return Ok(default);
    }
    let a = v
        .as_array()
        .filter(|a| a.len() == N)
        .ok_or("Invalid vector length")?;
    let mut result = default;
    for (out, value) in result.iter_mut().zip(a) {
        *out = value
            .as_f64()
            .map(|x| x as f32)
            .filter(|n| n.is_finite())
            .ok_or("Invalid vector component")?
    }
    Ok(result)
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
struct Source<'a> {
    doc: &'a Value,
    buf: &'a [Vec<u8>],
    remaining: std::cell::Cell<usize>,
}
impl Source<'_> {
    fn read<const N: usize>(
        &self,
        a: &Value,
        k: u64,
        norm: bool,
        count: usize,
        sparse: bool,
    ) -> Result<impl Iterator<Item = Result<[f32; N]>> + '_> {
        let v = &self.doc["bufferViews"][number(&a["bufferView"])?];
        let offset = |v: &Value| {
            v.get("byteOffset")
                .map(number)
                .transpose()
                .map(|v| v.unwrap_or(0))
        };
        let start = offset(v)?;
        let len = number(&v["byteLength"])?;
        let data = self
            .buf
            .get(number(&v["buffer"])?)
            .and_then(|b| b.get(start..start + len))
            .ok_or("Bad model buffer view")?
            .get(offset(a)?..)
            .ok_or("Bad accessor offset")?;
        let bytes = match k {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return Err("Invalid component".into()),
        };
        let stride = v
            .get("byteStride")
            .map(number)
            .transpose()?
            .unwrap_or(bytes * N);
        if (sparse && v.get("byteStride").is_some())
            || stride < bytes * N
            || stride > 252
            || (count - 1) * stride + bytes * N > data.len()
        {
            return Err("Accessor outside preview limits".into());
        }
        Ok((0..count).map(move |i| {
            let mut p = [0.; N];
            for (j, x) in p.iter_mut().enumerate() {
                *x = component(&data[i * stride + j * bytes..], k, norm)?
            }
            Ok(p)
        }))
    }
    fn values<const N: usize>(&self, idx: &Value) -> Result<Vec<[f32; N]>> {
        let kind = match N {
            1 => "SCALAR",
            2 => "VEC2",
            3 => "VEC3",
            4 => "VEC4",
            16 => "MAT4",
            _ => return Err("Unsupported element size".into()),
        };
        let a = &self.doc["accessors"][number(idx)?];
        let count = number(&a["count"])?;
        let k = a["componentType"].as_u64().ok_or("No component type")?;
        let norm = a["normalized"] == true;
        if a["type"] != kind
            || !(1..=3_000_000).contains(&count)
            || (norm && matches!(k, 5125 | 5126))
        {
            return Err("Inconsistent accessor type or count".into());
        }
        self.remaining.set(
            self.remaining
                .get()
                .checked_sub(count * N)
                .ok_or("Combined attribute limit exceeded")?,
        );
        let mut values = if !a["bufferView"].is_null() {
            self.read::<N>(a, k, norm, count, false)?
                .collect::<Result<_>>()?
        } else if a["sparse"].is_object() {
            vec![[0.; N]; count]
        } else {
            return Err("Accessor has no data".into());
        };
        if let Some(sparse) = a.get("sparse") {
            let n = number(&sparse["count"])?;
            let indices = &sparse["indices"];
            let index_type = indices["componentType"]
                .as_u64()
                .ok_or("Missing sparse index type")?;
            if !(1..=count).contains(&n) || !matches!(index_type, 5121 | 5123 | 5125) {
                return Err("Invalid sparse accessor".into());
            }
            let ids = self.read::<1>(indices, index_type, false, n, true)?;
            let overrides = self.read::<N>(&sparse["values"], k, norm, n, true)?;
            let mut next = 0;
            for (id, entry) in ids.zip(overrides) {
                let i = id?[0] as usize;
                if i < next || i >= count {
                    return Err("Invalid sparse index order or range".into());
                }
                values[i] = entry?;
                next = i + 1;
            }
        }
        Ok(values)
    }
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
            let points = lib
                .preview_vertices(&a)
                .map_err(msg)?
                .into_iter()
                .map(|[x, y, z, nx, ny, nz, r, g, b]| {
                    [x, y, z, nx, ny, nz, r, g, b, 0., 0., -1., -1., 0., 1., -1.]
                })
                .collect();
            return Self::new(
                Frame {
                    points,
                    bones: vec![],
                },
                None,
                vec![],
                vec![],
                vec![],
            );
        }
        if fs::metadata(&path).map_err(msg)?.len() > 96 << 20 {
            return Err("Large embedded mesh".into());
        }
        let file = asset::bounded_file(
            &path,
            96 << 20,
            (a.format != "tcraft").then_some(a.sha256.as_str()),
        )?;
        let base = path.parent().ok_or("Missing model path")?;
        Self::decode(file, Some((base, &a)))
    }
    /// Read a self-contained model for an approved public catalog tile.
    /// No filesystem base is supplied, even for unknown buffer or image URIs.
    pub fn from_embedded_glb(file: Vec<u8>) -> Result<Self> {
        if file.len() > 256 << 10 || !file.starts_with(b"glTF") {
            return Err("Expected an embedded GLB of at most 256 KiB".into());
        }
        Self::decode(file, None)
    }
    fn decode(file: Vec<u8>, siblings: asset::Siblings<'_>) -> Result<Self> {
        let (json, bin) = if file.starts_with(b"glTF") {
            let glb = gltf::binary::Glb::from_slice(&file).map_err(msg)?;
            (glb.json.into_owned(), glb.bin.map(|v| v.into_owned()))
        } else {
            (file, None)
        };
        if json.len() > 32 << 20 {
            return Err("Large model document".into());
        }
        let doc: Value = serde_json::from_slice(&json).map_err(msg)?;
        drop(json);
        if siblings.is_none()
            && ["buffers", "images"].iter().any(|&key| {
                doc[key]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|v| v.get("uri").is_some()))
            })
        {
            return Err("Catalog GLB references non-embedded resources".into());
        }
        let buffers = asset::buffers(&doc, siblings, bin)?;
        let input = Source {
            doc: &doc,
            buf: &buffers,
            remaining: std::cell::Cell::new(48 << 20),
        };
        let (materials, textures) = asset::materials(&input, siblings)?;
        let (rig, clips) = Rig::read(&input, &materials)?;
        drop(buffers);
        drop(doc);
        let rest = rig.sample(&View::default())?;
        Self::new(rest, Some(rig), clips, materials, textures)
    }
    fn new(
        mut rest: Frame,
        rig: Option<Rig>,
        clips: Vec<Clip>,
        materials: Vec<Material>,
        textures: Vec<image::RgbaImage>,
    ) -> Result<Self> {
        let bounds = Bounds::measure(&rest.points)?;
        bounds.apply(&mut rest)?;
        let key = NEXT_MODEL.fetch_add(1, Ordering::Relaxed);
        let triangles = rest.points.len() / 3;
        let rig = rig.filter(|r| r.lod_count > 1 || r.morph_count > 0 || !clips.is_empty());
        Ok(Self {
            key,
            rest,
            bounds,
            rig,
            triangles,
            clips,
            materials,
            textures,
        })
    }
    pub fn materials(&self) -> &[Material] {
        &self.materials
    }
    /// Static, transformed triangles in the source coordinate space for the export recipes.
    /// Consume the rest frame so large meshes do not require a second vertex allocation.
    pub(crate) fn into_rest_vertices(self) -> impl ExactSizeIterator<Item = [f32; 9]> {
        let Bounds { center, extent } = self.bounds;
        self.rest.points.into_iter().map(move |p| {
            let position = Vec3::from_slice(&p) * extent + center;
            [
                position.x, position.y, position.z, p[3], p[4], p[5], p[6], p[7], p[8],
            ]
        })
    }
    pub fn lod_count(&self) -> usize {
        self.rig.as_ref().map_or(1, |r| r.lod_count)
    }
    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }
    pub fn joint_count(&self) -> usize {
        self.rest.bones.len()
    }
    pub fn morph_count(&self) -> usize {
        self.rig.as_ref().map_or(0, |r| r.morph_count)
    }
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }
    pub fn render(&self, yaw: f32, pitch: f32, zoom: f32, wire: bool) -> Result<image::RgbaImage> {
        self.render_view(&View {
            yaw,
            pitch,
            zoom,
            wire,
            ..View::default()
        })
    }
    pub fn render_view(&self, view: &View) -> Result<image::RgbaImage> {
        if [
            view.yaw,
            view.pitch,
            view.zoom,
            view.pan[0],
            view.pan[1],
            view.light,
            view.exposure,
            view.morph,
            view.time,
        ]
        .iter()
        .any(|x| !x.is_finite())
            || !(0.01..=100.).contains(&view.zoom)
            || view.pan.iter().any(|p| p.abs() > 100.)
            || view.clip.is_some_and(|v| v >= self.clips.len())
            || view.material.is_some_and(|v| v >= self.materials.len())
            || view.lod >= self.lod_count()
            || (view.morph != 0. && view.target >= self.morph_count())
        {
            return Err("Invalid model preview controls".into());
        }
        static GPU: OnceLock<Result<Mutex<Renderer>>> = OnceLock::new();
        let gpu = GPU
            .get_or_init(|| Renderer::new().map(Mutex::new))
            .as_ref()
            .map_err(Clone::clone)?;
        gpu.lock().map_err(msg)?.draw(self, view)
    }
}
