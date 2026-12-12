//! Read metadata without invoking any installed editor, resolving remote references or running scripts.
use crate::{archive, bad, disk::*};
use image::{ImageDecoder, ImageFormat, ImageReader};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

const META_BUDGET: u64 = 32 << 20;
mod audio;
pub(crate) mod blend;
mod rig;
mod sprite;
mod usd;
mod video;

fn image(path: &Path, format: &str) -> io::Result<Value> {
    let mut reader = ImageReader::new(BufReader::new(regular(path)?)).with_guessed_format()?;
    let hint = ImageFormat::from_extension(if format == "apng" { "png" } else { format })
        .ok_or_else(|| bad("unsupported image format"))?;
    if reader.format().is_some_and(|f| f != hint) {
        return Err(bad("image header and extension disagree"));
    }
    if reader.format().is_none() {
        reader.set_format(hint);
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let decoder = reader
        .into_decoder()
        .map_err(|e| bad(format!("invalid image header: {e}")))?;
    let (width, height) = decoder.dimensions();
    let color = decoder.color_type();
    let mut data = json!({"width":width,"height":height,"color":format!("{color:?}"),
        "channels":color.channel_count(),"alpha":color.has_alpha(),"bits_per_pixel":color.bits_per_pixel(),
        "decoded_bytes":decoder.total_bytes()});
    sprite::timing(path, format, &mut data)?;
    Ok(data)
}

fn u16_at(b: &[u8], pos: usize) -> u16 {
    u16::from_le_bytes(b[pos..pos + 2].try_into().unwrap())
}
fn u32_at(b: &[u8], pos: usize) -> u32 {
    u32::from_le_bytes(b[pos..pos + 4].try_into().unwrap())
}

fn wav(path: &Path) -> io::Result<Value> {
    let mut f = BufReader::new(regular(path)?);
    let len = f.get_ref().metadata()?.len();
    let mut header = [0; 12];
    f.read_exact(&mut header)?;
    if &header[0..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Err(bad("unsupported WAV header"));
    }
    let mut fmt = None;
    let mut size = None;
    while f.stream_position()?.saturating_add(8) <= len {
        let mut chunk = [0; 8];
        f.read_exact(&mut chunk)?;
        let n = u32_at(&chunk, 4) as u64;
        let next = f
            .stream_position()?
            .checked_add(n)
            .ok_or_else(|| bad("WAV offset overflow"))?;
        if next > len {
            return Err(bad("truncated WAV chunk"));
        }
        if &chunk[..4] == b"fmt " && n >= 16 {
            let mut data = [0; 16];
            f.read_exact(&mut data)?;
            fmt = Some(data);
        } else if &chunk[..4] == b"data" {
            size = Some(n);
        }
        if let (Some(fmt), Some(bytes)) = (&fmt, size) {
            let rate = u32_at(fmt, 8) as u64;
            if rate == 0 || u16_at(fmt, 2) == 0 || u32_at(fmt, 4) == 0 {
                return Err(bad("invalid WAV sample rate or channels"));
            }
            return Ok(
                json!({"inspection":"WAVE format and data chunks","encoding_code":u16_at(fmt,0),"channels":u16_at(fmt,2),"sample_rate":u32_at(fmt,4),
                "bitrate":rate*8,"bits_per_sample":u16_at(fmt,14),"duration_ms":bytes*1000/rate}),
            );
        }
        f.seek(SeekFrom::Start(next + n % 2))?;
    }
    Err(bad("missing WAV format or data"))
}

fn dds(path: &Path) -> io::Result<Value> {
    let mut header = [0; 128];
    regular(path)?.read_exact(&mut header)?;
    if &header[..4] != b"DDS " || u32_at(&header, 4) != 124 {
        return Err(bad("invalid DDS header"));
    }
    Ok(
        json!({"width":u32_at(&header,16),"height":u32_at(&header,12),"mips":u32_at(&header,28).max(1),
        "depth":u32_at(&header,24),"fourcc":String::from_utf8_lossy(&header[84..88]).trim_matches('\0'),
        "bits_per_pixel":u32_at(&header,88)}),
    )
}

fn font(path: &Path) -> io::Result<Value> {
    let bytes = load(path, META_BUDGET)?;
    let face = ttf_parser::Face::parse(&bytes, 0).map_err(|_| bad("unsupported font header"))?;
    let family = face
        .names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
        .find_map(|n| n.to_string());
    Ok(
        json!({"family":family,"units_per_em":face.units_per_em(),"glyphs":face.number_of_glyphs(),
        "weight":face.weight().to_number(),"italic":face.is_italic(),"monospaced":face.is_monospaced(),
        "faces":ttf_parser::fonts_in_collection(&bytes).unwrap_or(1)}),
    )
}

/// Cap the number of JSON containers and values before building a Value tree.
fn document(data: &[u8]) -> io::Result<Value> {
    let (mut quoted, mut escaped, mut budget) = (false, false, 1_000_000u32);
    for &byte in data {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b'[' | b'{' | b',' | b':' if !quoted => {
                budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| bad("too many metadata entries"))?
            }
            _ => {}
        }
    }
    Ok(serde_json::from_slice(data)?)
}

fn gltf(path: &Path, format: &str) -> io::Result<Value> {
    let data = if format != "gltf" {
        let mut file = regular(path)?;
        let mut header = [0; 20];
        file.read_exact(&mut header)?;
        let size = u32_at(&header, 12) as usize;
        if &header[..4] != b"glTF"
            || u32_at(&header, 4) != 2
            || &header[16..20] != b"JSON"
            || u32_at(&header, 8) as u64 != file.metadata()?.len()
            || size as u64 > META_BUDGET
        {
            return Err(bad("unsupported or inconsistent glTF binary header"));
        }
        let mut bytes = vec![0; size];
        file.read_exact(&mut bytes)?;
        bytes
    } else {
        load(path, META_BUDGET)?
    };
    let v = document(&data)?;
    if v["asset"]["version"] != "2.0" {
        return Err(bad("expected glTF 2.0"));
    }
    let list = |name: &str| v[name].as_array().map_or(&[][..], |a| a.as_slice());
    let mut positions = BTreeSet::new();
    let mut vertices = 0u64;
    let mut triangles = 0u64;
    let mut morph_targets = 0usize;
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut have_bounds = false;
    let accessor = |value: &Value| -> io::Result<&Value> {
        let index = value
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .ok_or_else(|| bad("missing glTF accessor"))?;
        list("accessors")
            .get(index)
            .ok_or_else(|| bad("glTF accessor out of bounds"))
    };
    for mesh in list("meshes") {
        for primitive in mesh["primitives"].as_array().into_iter().flatten() {
            let attribute = &primitive["attributes"]["POSITION"];
            let pos = accessor(attribute)?;
            let count = pos["count"]
                .as_u64()
                .ok_or_else(|| bad("missing vertex count"))?;
            if positions.insert(attribute.as_u64().unwrap()) {
                vertices = vertices
                    .checked_add(count)
                    .ok_or_else(|| bad("vertex count overflow"))?;
                if let (Some(lo), Some(hi)) = (pos["min"].as_array(), pos["max"].as_array())
                    && lo.len() == 3
                    && hi.len() == 3
                {
                    for axis in 0..3 {
                        min[axis] = min[axis].min(
                            lo[axis]
                                .as_f64()
                                .ok_or_else(|| bad("invalid position bound"))?,
                        );
                        max[axis] = max[axis].max(
                            hi[axis]
                                .as_f64()
                                .ok_or_else(|| bad("invalid position bound"))?,
                        );
                    }
                    have_bounds = true;
                }
            }
            let indices = if primitive["indices"].is_null() {
                count
            } else {
                accessor(&primitive["indices"])?["count"]
                    .as_u64()
                    .ok_or_else(|| bad("missing index count"))?
            };
            let faces = match primitive["mode"].as_u64().unwrap_or(4) {
                4 => indices / 3,
                5 | 6 => indices.saturating_sub(2),
                _ => 0,
            };
            triangles = triangles
                .checked_add(faces)
                .ok_or_else(|| bad("triangle count overflow"))?;
            morph_targets += primitive["targets"].as_array().map_or(0, Vec::len);
        }
    }
    let joints: BTreeSet<_> = list("skins")
        .iter()
        .flat_map(|s| s["joints"].as_array().into_iter().flatten())
        .filter_map(|n| n.as_u64())
        .collect();
    let mut deps = BTreeSet::new();
    let mut unresolved = false;
    for item in list("images").iter().chain(list("buffers")) {
        let Some(uri) = item["uri"].as_str() else {
            continue;
        };
        if uri.starts_with("data:") {
            continue;
        }
        let uri = uri.strip_prefix("./").unwrap_or(uri);
        if relative(uri) && !uri.contains(['?', '#', '%']) {
            deps.insert(uri.to_string());
        } else {
            unresolved = true;
        }
    }
    let mut data = json!({"inspection":"glTF accessors and scene declarations","gltf":"2.0","vertices":vertices,"triangles":triangles,"meshes":list("meshes").len(),
        "materials":list("materials").len(),"textures":list("textures").len(),"images":list("images").len(),
        "nodes":list("nodes").len(),"scenes":list("scenes").len(),"skins":list("skins").len(),
        "bones":joints.len(),"morph_targets":morph_targets,
        "dependencies":deps,"unresolved_references":unresolved,"units":"metres","up_axis":"+Y"});
    rig::gltf(&v, &mut data, format == "vrm");
    if have_bounds {
        data["accessor_bounds"] = json!({"min":min,"max":max});
    }
    Ok(data)
}

/// Failed interpretation is explicit. Unknown local originals stay restorable, with no release claim.
pub(crate) fn inspect(path: &Path, format: &str) -> io::Result<Value> {
    if matches!(format, "pcraft" | "tcraft") {
        return crate::documents::inspect(path, format);
    }
    if archive::supported(format) {
        return archive::inspect(path);
    }
    if archive::archive_format(format) {
        return Err(bad("unsupported archive type requires manual review"));
    }
    let mut signature = [0; 8];
    let n = regular(path)?.read(&mut signature)?;
    if signature[..n].starts_with(b"MZ")
        || signature[..n].starts_with(b"\x7fELF")
        || signature[..n].starts_with(b"#!")
        || signature[..n].starts_with(b"PK\x03\x04")
            && !matches!(format, "kra" | "ora" | "usdz" | "epub")
    {
        return Err(bad(
            "active content or an archive with an unexpected extension requires review",
        ));
    }
    let data = match format {
        "gltf" | "glb" | "vrm" => gltf(path, format),
        "bvh" => rig::bvh(path),
        "usda" | "usd" | "usdc" => usd::inspect(path, format),
        "obj" | "stl" | "ply" | "fbx" => crate::geometry::inspect(path, format),
        "blend" => blend::read(path, false).map(|(summary, _)| summary),
        "wav" => wav(path),
        "flac" | "ogg" | "opus" | "aiff" | "aif" | "mp3" | "aac" => audio::inspect(path, format),
        "mp4" | "mov" | "m4a" | "m4v" | "avi" | "webm" | "mkv" => video::inspect(path, format),
        "ase" | "aseprite" | "psd" | "psb" => sprite::inspect(path, format),
        "dds" => dds(path),
        "otf" | "ttf" | "ttc" => font(path),
        _ if archive::image_format(format) => image(path, format),
        _ => Ok(json!({"inspection":"file identity only"})),
    };
    Ok(data.unwrap_or_else(|e| json!({"inspection_error":e.to_string()})))
}
