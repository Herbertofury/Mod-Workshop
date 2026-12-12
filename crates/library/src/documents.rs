//! Approved archive-backed editor documents. The parsers consume selected manifest fields
//! and the verified inventory only. They never decompress internal tiles or load plug-ins.
use crate::{archive, bad, disk::hash_valid};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    path::Path,
};

const PROJECT_JSON: u64 = 8 << 20;

#[derive(Deserialize)]
struct Layer {
    id: u64,
    visible: bool,
    content: Option<Content>,
}
#[derive(Deserialize)]
struct Content {
    kind: String,
    surface: Option<Surface>,
}
#[derive(Deserialize)]
struct Surface {
    tiles: Vec<Tile>,
}
#[derive(Deserialize)]
struct Tile {
    hash: String,
}
#[derive(Deserialize)]
struct Size {
    width: u32,
    height: u32,
}
#[derive(Deserialize)]
struct Document {
    size: Size,
    resolution_dpi: f64,
    mode: String,
    depth: String,
    layers: Vec<Layer>,
}
#[derive(Deserialize)]
struct Photo {
    format_version: u32,
    generator: String,
    document: Document,
    thumbnail: Option<String>,
    composite: Option<String>,
    full_composite: Option<String>,
}

#[derive(Deserialize)]
struct TextureSet {
    resolution: u32,
    channels: Vec<(String, String)>,
}
#[derive(Deserialize)]
struct Texture {
    format_version: u32,
    mesh: String,
    normal_format: String,
    texture_sets: Vec<TextureSet>,
    layers: BTreeMap<String, Layer>,
}

fn label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 96 && !s.chars().any(char::is_control)
}
fn photo(meta: &[u8], files: &BTreeSet<&str>) -> io::Result<Value> {
    let p: Photo = serde_json::from_slice(meta)?;
    let doc = p.document;
    if p.format_version != 1
        || !p.generator.starts_with("photocraft-format ")
        || !label(&p.generator)
        || !label(&doc.mode)
        || !label(&doc.depth)
        || doc.size.width == 0
        || doc.size.height == 0
        || doc.resolution_dpi <= 0.
    {
        return Err(bad("unsupported PhotoCraft manifest"));
    }
    for (entry, expected) in [
        (&p.thumbnail, "thumb.png"),
        (&p.composite, "composite/preview.png"),
        (&p.full_composite, "composite/full.png"),
    ] {
        if let Some(path) = entry
            && (path != expected || !files.contains(expected))
        {
            return Err(bad("missing or invalid PhotoCraft preview entry"));
        }
    }
    let mut tiles = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    for layer in &doc.layers {
        if !ids.insert(layer.id) {
            return Err(bad("duplicate PhotoCraft layer id"));
        }
        if let Some(content) = &layer.content {
            if label(&content.kind) {
                kinds.insert(&content.kind);
            }
            if let Some(surface) = &content.surface {
                for tile in &surface.tiles {
                    if !hash_valid(&tile.hash)
                        || !files.contains(format!("tiles/{}.zst", tile.hash).as_str())
                    {
                        return Err(bad("PhotoCraft manifest references a missing tile"));
                    }
                    tiles.insert(tile.hash.as_str());
                }
            }
        }
    }
    Ok(json!({
        "document":"PhotoCraft","format_version":p.format_version,"generator":p.generator,
        "width":doc.size.width,"height":doc.size.height,"resolution_dpi":doc.resolution_dpi,
        "color_mode":doc.mode,"sample_depth":doc.depth,"layers":doc.layers.len(),
        "visible_layers":doc.layers.iter().filter(|l|l.visible).count(),"layer_types":kinds,
        "referenced_tiles":tiles.len(),"full_composite":p.full_composite.is_some(),
        "preview":p.composite.or(p.thumbnail).or(p.full_composite),
        "inspection":"ZIP inventory, document and raster tile references"
    }))
}

fn texture(meta: &[u8], files: &BTreeSet<&str>) -> io::Result<Value> {
    let project: Texture = serde_json::from_slice(meta)?;
    if project.format_version != 3
        || !label(&project.normal_format)
        || project.texture_sets.is_empty()
    {
        return Err(bad("unsupported TextureCraft project"));
    }
    let builtin = project.mesh.strip_prefix("builtin:");
    if let Some(id) = builtin {
        if !matches!(
            id,
            "material_ball"
                | "sphere"
                | "cube"
                | "rounded_cube"
                | "cylinder"
                | "torus"
                | "plane"
                | "crate"
                | "udim_plane"
        ) {
            return Err(bad("unsupported TextureCraft built-in mesh"));
        }
    } else if !files.contains(project.mesh.as_str())
        || !matches!(
            project.mesh.as_str(),
            "mesh.glb"
                | "mesh.gltf"
                | "mesh.fbx"
                | "mesh.dae"
                | "mesh.obj"
                | "mesh.stl"
                | "mesh.ply"
                | "mesh.usd"
                | "mesh.usdc"
                | "mesh.usda"
                | "mesh.abc"
        )
    {
        return Err(bad("missing or unsupported TextureCraft embedded mesh"));
    }
    let mut channels = BTreeSet::new();
    let mut resolutions = BTreeSet::new();
    for set in &project.texture_sets {
        if set.resolution == 0 || set.channels.is_empty() {
            return Err(bad("invalid TextureCraft set"));
        }
        resolutions.insert(set.resolution);
        for (name, precision) in &set.channels {
            if !label(name) || !label(precision) {
                return Err(bad("invalid TextureCraft channel"));
            }
            channels.insert((name, precision));
        }
    }
    if project
        .layers
        .iter()
        .any(|(key, l)| key.parse::<u64>().ok() != Some(l.id))
    {
        return Err(bad("inconsistent TextureCraft layer ids"));
    }
    Ok(json!({
        "document":"TextureCraft","format_version":project.format_version,"builtin_mesh":builtin,
        "embedded_mesh":builtin.is_none().then_some(&project.mesh),
        "normal_format":project.normal_format,"texture_sets":project.texture_sets.len(),
        "layers":project.layers.len(),"visible_layers":project.layers.values().filter(|l|l.visible).count(),
        "texture_resolutions":resolutions,"texture_channels":channels,
        "baked_maps":files.iter().filter(|p|p.starts_with("baked/")).count(),
        "preview":null,"inspection":"ZIP inventory, project and texture sets"
    }))
}

pub(crate) fn inspect(path: &Path, format: &str) -> io::Result<Value> {
    let is_photo = format == "pcraft";
    let mut data = archive::inventory(path, is_photo)?;
    let name = if is_photo {
        "manifest.json"
    } else {
        "project.json"
    };
    let mut zip = archive::open(path)?;
    let mut manifest = zip
        .by_name(name)
        .map_err(|_| bad("missing document manifest"))?;
    if manifest.size() > PROJECT_JSON {
        return Err(bad("project manifest exceeds inspection budget"));
    }
    let mut bytes = Vec::new();
    (&mut manifest)
        .take(PROJECT_JSON + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != manifest.size() {
        return Err(bad("project manifest size mismatch"));
    }
    let members = data["members"]
        .as_array()
        .ok_or_else(|| bad("missing member inventory"))?;
    let files = members
        .iter()
        .filter(|m| m["directory"] == false)
        .filter_map(|m| m["path"].as_str())
        .collect();
    let fields = if is_photo {
        photo(&bytes, &files)?
    } else {
        texture(&bytes, &files)?
    };
    data.as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    Ok(data)
}

/// The preview renderer accepts self-contained raster content only. Leave object links,
/// scripts, external file references and documents from newer schemas in the original.
fn local_fields(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().all(|(name, v)| {
            let k = name.to_ascii_lowercase();
            if matches!(
                k.as_str(),
                "path"
                    | "external"
                    | "source_file"
                    | "url"
                    | "uri"
                    | "script"
                    | "plugin"
                    | "reference"
                    | "linked"
                    | "link"
                    | "command"
                    | "macro"
                    | "action"
                    | "file_path"
                    | "custom_shader"
            ) || k.ends_with("_script")
                || k.ends_with("_url")
                || k.ends_with("_plugin")
            {
                return v.is_null() || v == false || v == "";
            }
            local_fields(v)
        }),
        Value::Array(items) => items.iter().all(local_fields),
        Value::String(s) => {
            !s.contains(['\\', '/', '\0'])
                && (!s.contains(':') || s.starts_with("builtin:") && s.matches(':').count() == 1)
        }
        _ => true,
    }
}
fn allowed_file(path: &str, photo: bool, mesh: Option<&str>) -> bool {
    if photo {
        matches!(
            path,
            "manifest.json" | "thumb.png" | "composite/full.png" | "composite/preview.png"
        ) || path
            .strip_prefix("tiles/")
            .and_then(|p| p.strip_suffix(".zst"))
            .is_some_and(hash_valid)
    } else {
        path == "project.json"
            || Some(path) == mesh
            || path
                .strip_prefix("baked/")
                .and_then(|p| p.strip_suffix(".bin"))
                .is_some_and(|n| {
                    !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
    }
}

impl crate::Library {
    /// Create a fresh, short-lived, verified preview input under the library's metadata folder.
    /// Keep the returned directory alive through decoding. PhotoCraft composites use their own
    /// original PNG, avoiding a document engine entirely when the author already supplied one.
    pub fn document_preview_input(
        &self,
        a: &crate::Asset,
    ) -> io::Result<(tempfile::TempDir, std::path::PathBuf)> {
        use crate::disk::{regular, stream};
        use std::fs::File;
        let a = self.verify(&a.id)?;
        if !matches!(a.format.as_str(), "tcraft" | "pcraft") || a.bytes > 96 << 20 {
            return Err(bad("unsupported or oversized document"));
        }
        let photo = a.format == "pcraft";
        let dir = tempfile::Builder::new()
            .prefix(".document-")
            .tempdir_in(&self.meta)?;
        let path = dir.path().join(if photo {
            "input.pcraft"
        } else {
            "input.tcraft"
        });
        let mut file = File::create_new(&path)?;
        let copy = stream(
            regular(&self.path(&a)?)?.take(a.bytes + 1),
            &mut file,
            |_| true,
        )?;
        drop(file);
        if copy.sha256 != a.sha256 || copy.bytes != a.bytes {
            return Err(bad("document changed during preview"));
        }
        let data = inspect(&path, &a.format)?;
        if data["uncompressed_bytes"]
            .as_u64()
            .is_none_or(|n| n > 256 << 20)
        {
            return Err(bad("document exceeds the interactive expansion limit"));
        }
        let mut zip = archive::open(&path)?;
        if photo {
            let pixels = data["width"].as_u64().unwrap_or_default()
                * data["height"].as_u64().unwrap_or_default();
            let composite = if data["full_composite"] == true && pixels <= 16_777_216 {
                Some("composite/full.png")
            } else {
                data["preview"].as_str()
            };
            if let Some(name) = composite {
                let mut item = zip
                    .by_name(name)
                    .map_err(|_| bad("missing document preview"))?;
                let len = item.size();
                if len > 48 << 20 {
                    return Err(bad("oversized composite"));
                }
                let png = dir.path().join("embedded.png");
                let mut dst = File::create_new(&png)?;
                if io::copy(&mut (&mut item).take(len + 1), &mut dst)? != len {
                    return Err(bad("truncated composite"));
                }
                return Ok((dir, png));
            }
            if pixels == 0 || pixels > 16_777_216 || data["layers"].as_u64().is_none_or(|n| n > 256)
            {
                return Err(bad("large PhotoCraft document requires a saved composite"));
            }
        } else {
            let count = data["texture_sets"]
                .as_u64()
                .ok_or_else(|| bad("missing texture sets"))?;
            let resolution = data["texture_resolutions"]
                .as_array()
                .and_then(|a| a.last())
                .and_then(Value::as_u64)
                .unwrap_or_default();
            if count > 16
                || resolution > 4096
                || count * resolution * resolution > 16_777_216
                || data["layers"].as_u64().is_none_or(|n| n > 256)
            {
                return Err(bad(
                    "large TextureCraft document requires desktop rendering",
                ));
            }
        }
        let mesh = data["embedded_mesh"].as_str();
        let files = data["members"]
            .as_array()
            .ok_or_else(|| bad("missing document inventory"))?;
        for m in files.iter().filter(|m| m["directory"] == false) {
            if !m["path"]
                .as_str()
                .is_some_and(|p| allowed_file(p, photo, mesh))
            {
                return Err(bad("document includes an unsupported preview resource"));
            }
        }
        if let Some(mesh) = mesh {
            if !matches!(mesh, "mesh.obj" | "mesh.glb" | "mesh.ply" | "mesh.stl") {
                return Err(bad("unsupported document mesh for viewport rendering"));
            }
            let mesh_file = dir.path().join(mesh);
            let mut payload = zip.by_name(mesh).map_err(|_| bad("missing mesh"))?;
            if payload.size() > 64 << 20 {
                return Err(bad("large document mesh"));
            }
            io::copy(&mut payload, &mut File::create_new(&mesh_file)?)?;
            if mesh == "mesh.obj" {
                let text = std::fs::read_to_string(&mesh_file)?;
                if text
                    .lines()
                    .filter_map(|line| line.split_ascii_whitespace().next())
                    .any(|key| {
                        !key.starts_with('#')
                            && !matches!(
                                key,
                                "o" | "v" | "vn" | "vt" | "f" | "g" | "s" | "usemtl" | "l" | "vp"
                            )
                    })
                {
                    return Err(bad(
                        "document mesh includes unsupported commands or external references",
                    ));
                }
            } else if mesh == "mesh.glb" {
                let metadata = crate::inspect::inspect(&mesh_file, "glb")?;
                if metadata["unresolved_references"] != false
                    || metadata["dependencies"]
                        .as_array()
                        .is_none_or(|a| !a.is_empty())
                {
                    return Err(bad("external mesh dependencies require a dedicated import"));
                }
            }
        }
        let name = if photo {
            "manifest.json"
        } else {
            "project.json"
        };
        let meta = zip
            .by_name(name)
            .map_err(|_| bad("missing project manifest"))?;
        let mut tree: Value = serde_json::from_reader(meta.take(PROJECT_JSON + 1))?;
        if photo {
            // These were validated against fixed package entries, and may contain /.
            for key in ["thumbnail", "composite", "full_composite"] {
                tree[key] = Value::Null
            }
        }
        if !local_fields(&tree) {
            return Err(bad("document contains a link or an external resource"));
        }
        Ok((dir, path))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn document_engine_inputs_are_local_only() {
        assert!(local_fields(
            &json!({"mesh":"builtin:cube","layers":[{"description":"Orange"}]})
        ));
        for key in [
            "reference",
            "script",
            "command",
            "custom_shader",
            "asset_plugin",
            "external",
        ] {
            assert!(!local_fields(&json!({"layer":{(key):"example"}})))
        }
        for value in [
            "https://invalid.example",
            "../file",
            "folder/item",
            "C:\\file",
            "file:x",
        ] {
            assert!(!local_fields(&json!({"file":value})))
        }
        assert!(allowed_file("baked/0_normal.bin", false, None));
        assert!(!allowed_file("baked/test/run.bin", false, None));
        assert!(!allowed_file("textures/custom.wgsl", false, None));
    }
}
