//! Local-only glTF payloads and material layers. Never resolve remote URLs.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageFormat, ImageReader, RgbaImage};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

#[derive(Clone, Copy, Debug)]
struct Map {
    layer: Option<usize>,
    uv: usize,
    transform: [f32; 5],
}
impl Default for Map {
    fn default() -> Self {
        Self {
            layer: None,
            uv: 0,
            transform: [0., 0., 1., 1., 0.],
        }
    }
}
impl Map {
    fn read(doc: &Value, info: &Value, unique: &mut BTreeMap<usize, usize>) -> Result<Self> {
        if info.is_null() {
            return Ok(Self::default());
        }
        let t = &doc["textures"][number(&info["index"])?];
        let source = number(
            t.get("source")
                .unwrap_or(&t["extensions"]["EXT_texture_webp"]["source"]),
        )?;
        let next = unique.len();
        let layer = Some(*unique.entry(source).or_insert(next));
        let ext = &info["extensions"]["KHR_texture_transform"];
        let offset = array(&ext["offset"], [0.; 2])?;
        let scale = array(&ext["scale"], [1.; 2])?;
        let uv = ext
            .get("texCoord")
            .or_else(|| info.get("texCoord"))
            .map(number)
            .transpose()?
            .unwrap_or(0);
        if uv > 1 {
            return Err(
                "Only TEXCOORD_0 and TEXCOORD_1 are supported by the material preview".into(),
            );
        }
        let r = ext["rotation"].as_f64().unwrap_or(0.) as f32;
        if !r.is_finite() {
            return Err("Invalid texture rotation".into());
        }
        Ok(Self {
            layer,
            uv,
            transform: [offset[0], offset[1], scale[0], scale[1], r],
        })
    }
}
#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    /// Decoded image layers. Multiple material channels can share the same image.
    pub texture: Option<usize>,
    pub metallic_roughness_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub occlusion_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    pub emissive: [f32; 3],
    pub unlit: bool,
    pub(super) cutoff: f32,
    normal_scale: f32,
    strength: f32,
    maps: [Map; 5],
}
impl Default for Material {
    fn default() -> Self {
        Self {
            name: "Unassigned".into(),
            base_color: [0.59, 0.65, 0.72, 1.],
            metallic: 0.,
            roughness: 1.,
            texture: None,
            metallic_roughness_texture: None,
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            emissive: [0.; 3],
            unlit: false,
            cutoff: -1.,
            normal_scale: 1.,
            strength: 1.,
            maps: [Map::default(); 5],
        }
    }
}
impl Material {
    /// Packed to WGSL vec4 alignment. Transforms are applied independently per texture.
    pub(super) fn append(&self, params: &mut Vec<f32>) {
        for map in &self.maps {
            let [dx, dy, sx, sy, r] = map.transform;
            let (sin, cos) = r.sin_cos();
            params.extend([
                map.layer.map_or(-1., |x| x as f32),
                map.uv as f32,
                sin,
                cos,
                dx,
                dy,
                sx,
                sy,
            ]);
        }
        params.extend([
            self.metallic,
            self.roughness,
            self.normal_scale,
            self.strength,
        ]);
        params.extend(self.emissive);
        params.push(if self.unlit { 1. } else { 0. });
    }
}
pub(super) fn bounded_file(path: &Path, max: usize, expected: Option<&str>) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(msg)?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(msg)?;
    if bytes.is_empty()
        || bytes.len() > max
        || expected.is_some_and(|h| format!("{:x}", Sha256::digest(&bytes)) != h)
    {
        return Err("Model payload missing, changed or oversized".into());
    }
    Ok(bytes)
}
pub(super) type Siblings<'a> = Option<(&'a Path, &'a Asset)>;
fn local(uri: &str, siblings: Siblings<'_>, max: usize) -> Result<Vec<u8>> {
    let (base, asset) = siblings.ok_or("A catalog model must embed all buffers and images")?;
    if let Some(data) = uri.strip_prefix("data:") {
        let (mime, value) = data.split_once(',').ok_or("Malformed embedded data")?;
        if !matches!(
            mime,
            "application/octet-stream;base64"
                | "application/gltf-buffer;base64"
                | "image/png;base64"
                | "image/jpeg;base64"
                | "image/webp;base64"
        ) || value.len() > max.div_ceil(3) * 4
        {
            return Err("Unsupported or oversized embedded data".into());
        }
        let bytes = STANDARD.decode(value).map_err(msg)?;
        if bytes.len() > max {
            return Err("Large embedded data".into());
        }
        return Ok(bytes);
    }
    let name = uri.strip_prefix("./").unwrap_or(uri);
    if name.contains(['%', ':', '#', '?', '\\'])
        || name.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("Model URI is not a clean local path".into());
    }
    let d = asset
        .dependencies
        .iter()
        .find(|d| d.path == name)
        .ok_or("Model URI is not a verified sibling")?;
    if d.bytes > max as u64 {
        return Err("Oversized model sibling".into());
    }
    bounded_file(&base.join(&d.path), d.bytes as usize, Some(&d.sha256))
}
pub(super) fn buffers(
    doc: &Value,
    siblings: Siblings<'_>,
    mut bin: Option<Vec<u8>>,
) -> Result<Vec<Vec<u8>>> {
    let mut result = vec![];
    let mut budget = 256usize << 20;
    for b in doc["buffers"].as_array().ok_or("Missing buffers")? {
        if result.len() >= 1024 {
            return Err("Too many buffers".into());
        }
        let mut bytes = if let Some(uri) = b["uri"].as_str() {
            local(uri, siblings, budget)?
        } else {
            bin.take().ok_or("Missing binary chunk")?
        };
        let count = number(&b["byteLength"])?;
        if count == 0 || count > bytes.len() {
            return Err("Truncated model buffer".into());
        }
        budget = budget
            .checked_sub(bytes.len())
            .ok_or("Oversized model buffers")?;
        bytes.truncate(count);
        result.push(bytes);
    }
    Ok(result)
}
fn decode(input: &[u8], pixels: &mut u64) -> Result<RgbaImage> {
    if input.len() > 32 << 20 {
        return Err("Oversized model image".into());
    }
    let format = image::guess_format(input).map_err(msg)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err("Unsupported model image".into());
    }
    let reader = || ImageReader::with_format(Cursor::new(input), format);
    let (w, h) = reader().into_dimensions().map_err(msg)?;
    let count = u64::from(w) * u64::from(h);
    if count == 0 || count > 16 << 20 || w > 16384 || h > 16384 {
        return Err("Texture exceeds the interactive preview limit".into());
    }
    *pixels = pixels
        .checked_sub(count)
        .ok_or("Combined image limit exceeded")?;
    let mut reader = reader();
    let mut limit = image::Limits::default();
    limit.max_alloc = Some(144 << 20);
    reader.limits(limit);
    Ok(reader.decode().map_err(msg)?.into_rgba8())
}
fn layer(
    input: &Source<'_>,
    i: usize,
    siblings: Siblings<'_>,
    pixels: &mut u64,
) -> Result<RgbaImage> {
    let source = &input.doc["images"][i];
    if let Some(uri) = source["uri"].as_str() {
        return decode(&local(uri, siblings, 32 << 20)?, pixels);
    }
    let v = &input.doc["bufferViews"][number(&source["bufferView"])?];
    let offset = v.get("byteOffset").map(number).transpose()?.unwrap_or(0);
    let len = number(&v["byteLength"])?;
    let bytes = input
        .buf
        .get(number(&v["buffer"])?)
        .and_then(|b| b.get(offset..offset + len))
        .ok_or("Missing image data")?;
    decode(bytes, pixels)
}
pub(super) fn materials(
    input: &Source<'_>,
    siblings: Siblings<'_>,
) -> Result<(Vec<Material>, Vec<RgbaImage>)> {
    let doc = input.doc;
    let mut materials = Vec::new();
    let mut unique = BTreeMap::new();
    for (index, m) in doc["materials"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if index >= 4096 {
            return Err("Too many material slots".into());
        }
        let p = &m["pbrMetallicRoughness"];
        let maps = [
            Map::read(doc, &p["baseColorTexture"], &mut unique)?,
            Map::read(doc, &p["metallicRoughnessTexture"], &mut unique)?,
            Map::read(doc, &m["normalTexture"], &mut unique)?,
            Map::read(doc, &m["occlusionTexture"], &mut unique)?,
            Map::read(doc, &m["emissiveTexture"], &mut unique)?,
        ];
        let emissive_strength =
            m["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"]
                .as_f64()
                .unwrap_or(1.)
                .clamp(0., 1e6) as f32;
        let factor =
            |v: &Value, default: f32| v.as_f64().map_or(default, |x| x.clamp(0., 1.) as f32);
        let cutoff = match m["alphaMode"].as_str() {
            Some("MASK") => factor(&m["alphaCutoff"], 0.5),
            Some("BLEND") => 0.005,
            _ => -1.,
        };
        materials.push(Material {
            name: m["name"]
                .as_str()
                .map(|s| s.chars().take(128).collect())
                .unwrap_or_else(|| format!("Material {}", index + 1)),
            base_color: array(&p["baseColorFactor"], [1.; 4])?,
            metallic: factor(&p["metallicFactor"], 1.),
            roughness: factor(&p["roughnessFactor"], 1.),
            texture: maps[0].layer,
            metallic_roughness_texture: maps[1].layer,
            normal_texture: maps[2].layer,
            occlusion_texture: maps[3].layer,
            emissive_texture: maps[4].layer,
            emissive: array(&m["emissiveFactor"], [0.; 3])?
                .map(|v| v.clamp(0., 1.) * emissive_strength),
            normal_scale: m["normalTexture"]["scale"]
                .as_f64()
                .unwrap_or(1.)
                .clamp(-100., 100.) as f32,
            strength: factor(&m["occlusionTexture"]["strength"], 1.),
            unlit: m["extensions"]["KHR_materials_unlit"].is_object(),
            cutoff,
            maps,
        });
    }
    if unique.len() > 64 {
        return Err("More than 64 material images".into());
    }
    let mut layers: Vec<_> = vec![RgbaImage::default(); unique.len()];
    let max_edge = if unique.len() > 16 { 512 } else { 1024 };
    let mut pixels = 96u64 << 20;
    // Preserve small textures without enlarging all layers to 1024 pixels.
    let mut edge = 1;
    for (idx, slot) in unique {
        let mut image = layer(input, idx, siblings, &mut pixels)?;
        let original = image.width().max(image.height());
        if original > max_edge {
            image = image::imageops::resize(
                &image,
                max_edge,
                max_edge,
                image::imageops::FilterType::Triangle,
            );
        }
        edge = edge.max(original.min(max_edge));
        layers[slot] = image;
    }
    for image in &mut layers {
        if image.dimensions() != (edge, edge) {
            *image =
                image::imageops::resize(image, edge, edge, image::imageops::FilterType::Triangle);
        }
    }
    Ok((materials, layers))
}
