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
