//! Rebuild a plain mesh from Workshop's verified geometry reader. No source
//! filename, vendor script, material references or imported extensions reach a tool.
use super::*;
use glam::Vec3;
use std::{borrow::Cow, fmt::Write as _};

const PIPE: &str = r#"mesh = load("source.glb") | weld(eps=1e-4, preserve_parts=false) | decompose(max_hulls=8, concavity=0.08, max_verts=32, per_part=false)"#;
const LOSSES: &str = "Static triangulated geometry only. Uses raw coordinates for OBJ, PLY, STL and FBX (no FBX object transforms), rest pose for glTF/VRM. Check axes and units. No UVs, textures, rigs, clips or hierarchy. Vertex colors may include preview defaults.";

pub(super) fn create(ws: &Workstation, lib: &Library, a: &Asset, f: &str) -> Result<Asset> {
    if a.format == "vrm" || a.technical["vrm"].is_object() {
        check_model(lib, a)?;
    }
    let collision = f != "glb-static";
    let tool = if collision {
        Some(ws.tool("hullyeah")?)
    } else {
        None
    };
    let cli = tool.map(|t| t.checked(false)).transpose()?;
    let mut provenance = Derivative {
        original_id: a.id.clone(),
        original_sha256: a.sha256.clone(),
        target: f.into(),
        target_version: tool
            .map(|t| t.sha256.clone())
            .unwrap_or_else(|| format!("mw-sdk {} / static-1", env!("CARGO_PKG_VERSION"))),
        recipe: "workshop/static-1".into(),
        quality_changes: LOSSES.into(),
    };
    if collision {
        provenance.recipe = format!("workshop/static-1 · hullyeah · {PIPE} · {f}/1");
        provenance.quality_changes.push_str(if f == "godot-collision" {
            " Godot 4 collision shapes only. Check hull fit in your project."
        } else {
            " Welded visual mesh and approximate UCX hulls. Check hull fit and engine import settings."
        });
    }
    // Asset identity includes all dependency digests and the source rights.
    // Imported derivatives have independent receipts and must still verify.
    if let Some(old) = lib
        .search_page("", 0, 1, |item| {
            item.derivative.as_ref() == Some(&provenance)
        })
        .map_err(msg)?
        .0
        .first()
    {
        return lib.verify(&old.id).map_err(msg);
    }
    let dir = tempfile::Builder::new()
        .prefix(".mw-geometry-")
        .tempdir_in(lib.root())
        .map_err(msg)?;
    let source = dir.path().join("source.glb");
    if matches!(a.format.as_str(), "glb" | "gltf" | "vrm") {
        let model = mesh::Model::load(lib, a)?;
        write_mesh(&source, model.into_rest_vertices(), collision)?;
    } else {
        write_mesh(
            &source,
            lib.preview_vertices(a).map_err(msg)?.into_iter(),
            collision,
        )?;
    }
    let result = if let Some(path) = cli {
        let mut cmd = app_command(&path);
        cmd.args([
            "eval",
            "--strict",
            "-q",
            "-e",
            PIPE,
            "--glb",
            "collision.glb",
        ]);
        run(cmd, dir.path(), "hullyeah")?;
        let result = dir.path().join("collision.glb");
        if fs::read_dir(dir.path()).map_err(msg)?.count() != 2 {
            return Err("Unexpected extra files from collision generation".into());
        }
        let shapes = hulls(&result)?;
        if f == "godot-collision" {
            let scene = dir.path().join("collision.tscn");
            fs::write(&scene, godot(&shapes)).map_err(msg)?;
            scene
        } else {
            result
        }
    } else {
        source
    };
    let item = lib.attach_derivative(&result, provenance).map_err(msg)?;
    lib.verify(&item.id).map_err(msg)
}

// Interleaved float32 POSITION / NORMAL / COLOR_0 triangle list. Bound both the
// exported GLB and the hull solver input before allocating the byte buffer.
fn write_mesh(
    path: &Path,
    vertices: impl ExactSizeIterator<Item = [f32; 9]>,
    collision: bool,
) -> Result<()> {
    let count = vertices.len();
    if !count.is_multiple_of(3) || count == 0 || count > if collision { 300_000 } else { 2_700_000 }
    {
        return Err("Expected 1–900,000 triangles or up to 100,000 for collision".into());
    }
    let mut data = Vec::with_capacity(count * 36);
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = -lo;
    for mut p in vertices {
        if !p.iter().all(|x| x.is_finite()) {
            return Err("Non-finite mesh vertices".into());
        }
        let pos = Vec3::from_slice(&p);
        lo = lo.min(pos);
        hi = hi.max(pos);
        let normal = Vec3::from_slice(&p[3..])
            .try_normalize()
            .ok_or("Invalid mesh normal")?;
        p[3..6].copy_from_slice(&normal.to_array());
        for c in &mut p[6..] {
            *c = c.clamp(0.0, 1.0);
        }
        for n in p {
            data.extend_from_slice(&n.to_le_bytes());
        }
    }
    if !(hi - lo).is_finite() || hi == lo || (collision && (hi - lo).min_element() <= 1e-4) {
        return Err("Mesh has no usable extent for this recipe".into());
    }
    let document = json!({
        "asset":{"version":"2.0","generator":"Mod Workshop static mesh 1"},
        "scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"COLOR_0":2}}]}],
        "buffers":[{"byteLength":data.len()}],
        "bufferViews":[{"buffer":0,"byteLength":data.len(),"byteStride":36,"target":34962}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":count,"type":"VEC3","min":lo.to_array(),"max":hi.to_array()},
            {"bufferView":0,"componentType":5126,"count":count,"type":"VEC3","byteOffset":12},
            {"bufferView":0,"componentType":5126,"count":count,"type":"VEC3","byteOffset":24}
        ]
    });
    let json = serde_json::to_vec(&document).map_err(msg)?;
    let glb = gltf::binary::Glb {
        header: gltf::binary::Header {
            magic: *b"glTF",
            version: 2,
            length: (28 + json.len().next_multiple_of(4) + data.len()) as u32,
        },
        json: Cow::Borrowed(&json),
        bin: Some(Cow::Borrowed(&data)),
    };
    glb.to_writer(fs::File::create_new(path).map_err(msg)?)
        .map_err(msg)?;
    Ok(())
}

// Validate the installed exporter's known contract. Disallow external files and
// non-mesh nodes. Godot scenes are rebuilt strictly from numeric vertex triples.
fn hulls(path: &Path) -> Result<Vec<Vec<[f32; 3]>>> {
    let metadata = fs::symlink_metadata(path).map_err(msg)?;
    if !metadata.is_file() || metadata.len() > 96 << 20 {
        return Err("Collision export missing or too large".into());
    }
    let doc = gltf::Gltf::open(path).map_err(msg)?;
    let bin = doc.blob.as_deref().ok_or("Missing GLB buffer")?;
    if doc.buffers().len() != 1
        || doc
            .buffers()
            .any(|b| !matches!(b.source(), gltf::buffer::Source::Bin) || b.length() > bin.len())
        || doc.images().len() != 0
        || doc.animations().len() != 0
        || doc.skins().len() != 0
    {
        return Err("Expected a self-contained collision mesh".into());
    }
    let mut shapes = Vec::new();
    let mut visual = false;
    for node in doc
        .default_scene()
        .ok_or("Missing collision scene")?
        .nodes()
    {
        let mesh = node.mesh().ok_or("Missing collision geometry")?;
        let name = node.name().ok_or("Missing collision node name")?;
        if name == "mesh" && !visual {
            visual = true;
            continue;
        }
        if !name.starts_with("UCX_mesh_") || mesh.primitives().len() != 1 || shapes.len() >= 8 {
            return Err("Unexpected collision geometry".into());
        }
        let primitive = mesh.primitives().next().ok_or("Missing hull primitive")?;
        let reader = primitive.reader(|_| Some(bin));
        let vertices = reader.read_positions().ok_or("Missing hull points")?;
        if !(4..=32).contains(&vertices.len()) {
            return Err("Hull vertex limit exceeded".into());
        }
        let points: Vec<_> = vertices.collect();
        let indices = reader
            .read_indices()
            .ok_or("Missing hull faces")?
            .into_u32();
        if indices.len() < 12
            || !indices.len().is_multiple_of(3)
            || indices.into_iter().any(|v| v as usize >= points.len())
            || !points.iter().flatten().all(|v| v.is_finite())
            || !solid(&points)
        {
            return Err("Degenerate or invalid collision hull".into());
        }
        shapes.push(points);
    }
    if !visual || shapes.is_empty() {
        return Err("No collision proxies were generated".into());
    }
    Ok(shapes)
}

fn solid(points: &[[f32; 3]]) -> bool {
    let base = Vec3::from_array(points[0]);
    let offsets = points[1..].iter().map(|&p| Vec3::from_array(p) - base);
    let Some(x) = offsets.clone().find_map(Vec3::try_normalize) else {
        return false;
    };
    let Some(normal) = offsets.clone().find_map(|p| x.cross(p).try_normalize()) else {
        return false;
    };
    offsets.into_iter().any(|v| normal.dot(v).abs() > 1e-5)
}

fn godot(shapes: &[Vec<[f32; 3]>]) -> String {
    let mut text = format!("[gd_scene load_steps={} format=3]\n", shapes.len() + 1);
    for (i, points) in shapes.iter().enumerate() {
        let positions = points
            .iter()
            .flatten()
            .map(f32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(text, "\n[sub_resource type=\"ConvexPolygonShape3D\" id=\"Hull_{i}\"]\npoints = PackedVector3Array({positions})").unwrap();
    }
    text.push_str("\n[node name=\"Asset\" type=\"StaticBody3D\"]\n");
    for i in 0..shapes.len() {
        writeln!(text, "\n[node name=\"UCX_mesh_{i:02}\" type=\"CollisionShape3D\" parent=\".\"]\nshape = SubResource(\"Hull_{i}\")").unwrap();
    }
    text
}
