//! Fixed workstation recipes are available to scoped clients. Raw vendor CLI
//! arguments stay in the user's terminal. Single-source recipes attach a
//! verified derivative. Sprite atlases carry all source IDs in a companion file.
use super::*;
use library::Derivative;
use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tools::{Workstation, app_command};

pub mod atlas;
mod geometry;

/// Availability for menus. Each vendor executable is checked again by digest
/// at execution time, without rehashing multi-megabyte applications per frame.
pub fn installed(ws: &Workstation, format: &str) -> bool {
    provider(format).is_some_and(|id| id == "workshop" || ws.tools.contains_key(id))
}

pub fn supported(a: &Asset) -> &'static [&'static str] {
    if a.derivative.is_some()
        || a.source.mature
        || a.source.rights.modification == Some(false)
        || a.technical["vrm"]["modification"] == "prohibited"
        || matches!(
            a.technical["vrm"]["license_name"].as_str(),
            Some("CC_BY_ND" | "CC_BY_NC_ND")
        )
    {
        return &[];
    }
    match a.format.as_str() {
        "glb" | "gltf" if a.technical["unresolved_references"] != true => {
            if a.technical["skins"].as_u64() == Some(0)
                && a.technical["animations"].as_u64() == Some(0)
                && a.technical["morph_targets"].as_u64() == Some(0)
            {
                &[
                    "glb",
                    "glb-lod50",
                    "glb-lod25",
                    "blend",
                    "obj",
                    "fbx",
                    "usdc",
                    "tcraft",
                    "glb-collision",
                    "godot-collision",
                ]
            } else {
                &["glb", "blend", "obj", "fbx", "usdc", "tcraft"]
            }
        }
        "stl" | "ply" => &[
            "glb",
            "glb-lod50",
            "glb-lod25",
            "blend",
            "obj",
            "fbx",
            "usdc",
            "glb-static",
            "glb-collision",
            "godot-collision",
        ],
        "obj" | "fbx" => &["glb-static", "glb-collision", "godot-collision"],
        "vrm" if a.technical["unresolved_references"] != true && a.technical["vrm"].is_object() => {
            &["glb-static", "glb-collision", "godot-collision"]
        }
        "jpg" | "jpeg" | "png" | "bmp" | "tga" | "webp" | "tiff" => {
            &["png", "webp", "tif", "exr", "pcraft", "psd"]
        }
        "wav" | "ogg" | "flac" | "mp3" | "aiff" => &["wav", "flac", "ogg"],
        _ => &[],
    }
}
pub fn provider(format: &str) -> Option<&'static str> {
    Some(match format {
        "glb" | "glb-lod50" | "glb-lod25" | "blend" | "obj" | "fbx" | "usdc" => "blender",
        "tcraft" => "texturecraft",
        "glb-static" => "workshop",
        "glb-collision" | "godot-collision" => "hullyeah",
        "tif" | "exr" | "psd" | "pcraft" => "photocraft",
        "png" | "webp" | "wav" | "flac" | "ogg" => "ffmpeg",
        _ => return None,
    })
}

pub(crate) fn run(mut cmd: Command, working: &Path, tool: &str) -> Result<()> {
    let mut child = cmd
        .current_dir(working)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .and_then(worker::supervise)
        .map_err(msg)?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(code)) => {
                return if code.success() {
                    Ok(())
                } else {
                    Err(format!("{tool} failed ({code}). Original preserved."))
                };
            }
            Ok(None) if start.elapsed() < Duration::from_secs(180) => {
                std::thread::sleep(Duration::from_millis(40))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{tool} exceeded the process budget"));
            }
        }
    }
}

/// Resolve every external input against the verified manifest. Generated files
/// never go through the project's scripts, network, saved presets or templates.
pub(crate) fn check_model(lib: &Library, a: &Asset) -> Result<()> {
    if a.bytes > 96 << 20
        || a.dependencies.iter().map(|d| d.bytes as u128).sum::<u128>() > 256 << 20
    {
        return Err("Model outside the interactive processing budget".into());
    }
    if !matches!(a.format.as_str(), "glb" | "gltf" | "vrm") {
        return Ok(());
    }
    let bytes = fs::read(lib.path(a).map_err(msg)?).map_err(msg)?;
    let glb;
    let json = if a.format != "gltf" {
        glb = gltf::binary::Glb::from_slice(&bytes).map_err(msg)?;
        glb.json.as_ref()
    } else {
        &bytes
    };
    let v: Value = serde_json::from_slice(json).map_err(msg)?;
    // Check the document too. Older library records may lack these fields.
    let modern = &v["extensions"]["VRMC_vrm"];
    let legacy = &v["extensions"]["VRM"];
    if !modern.is_null()
        && !matches!(
            modern["meta"]["modification"].as_str(),
            Some("allowModification" | "allowModificationRedistribution")
        )
    {
        return Err("VRM 1.0 has no modification permission".into());
    }
    if !legacy.is_null() {
        match legacy["meta"]["licenseName"].as_str() {
            Some("CC_BY_ND" | "CC_BY_NC_ND") => {
                return Err("VRM has a no-derivatives declaration".into());
            }
            Some("CC0" | "CC_BY" | "CC_BY_NC" | "CC_BY_SA" | "CC_BY_NC_SA") => {}
            _ if a.source.rights.modification == Some(true) => {}
            _ => return Err("VRM 0.x requires a recorded modification permission".into()),
        }
    }
    if a.format == "vrm" && !modern.is_object() && !legacy.is_object() {
        return Err("Missing VRM extension".into());
    }
    for group in ["images", "buffers"] {
        for obj in v[group].as_array().into_iter().flatten() {
            let Some(uri) = obj["uri"].as_str() else {
                continue;
            };
            if uri.starts_with("data:") {
                continue;
            }
            if uri.is_empty()
                || uri.contains(['%', ':', '?', '#', '\\'])
                || uri
                    .split('/')
                    .any(|s| s.is_empty() || s == "." || s == "..")
                || !a.dependencies.iter().any(|d| d.path == uri)
            {
                return Err("Model references an unregistered resource".into());
            }
        }
    }
    Ok(())
}

pub(crate) fn create(ws: &Workstation, lib: &Library, a: &Asset, f: &str) -> Result<Asset> {
    if !supported(a).contains(&f) {
        return Err("Unsupported conversion for this master".into());
    }
    let vendor = provider(f).ok_or("No registered recipe")?;
    if matches!(vendor, "workshop" | "hullyeah") {
        return geometry::create(ws, lib, a, f);
    }
    let t = ws.tool(vendor)?;
    let input = lib.path(a).map_err(msg)?;
    let temp = tempfile::Builder::new()
        .prefix(".mw-recipe-")
        .tempdir_in(lib.root())
        .map_err(msg)?;
    let ext = if f.starts_with("glb-") { "glb" } else { f };
    let output = temp.path().join(format!("converted.{ext}"));
    let mut cmd = app_command(&t.checked(false)?);
    let change = match vendor {
        "blender" => {
            check_model(lib, a)?;
            cmd.args([
                "--background",
                "--factory-startup",
                "--disable-autoexec",
                "--offline-mode",
                "--python-exit-code",
                "1",
                "--python-expr",
                BLENDER,
                "--",
            ])
            .arg(&input)
            .arg(&output)
            .arg(f);
            match f {
                "glb-lod50" | "glb-lod25" => {
                    "Static mesh decimation. Triangle count, topology and shading can change."
                }
                "obj" => "Static geometry only. Materials, rigs, clips and hierarchy omitted.",
                "usdc" => "USD geometry and scene data. External textures omitted.",
                "fbx" => "FBX exchange. Check material, rig, animation and unit fidelity.",
                _ => {
                    "Scene re-encoded by Blender. Check optional extensions, material and animation fidelity."
                }
            }
        }
        "photocraft" => {
            cmd.arg("convert").arg(&input).arg(&output);
            "Image re-encoded by PhotoCraft. Color, bit depth or embedded metadata can change."
        }
        "texturecraft" => {
            check_model(lib, a)?;
            cmd.args([
                "--no-prefs",
                "--threads",
                "4",
                "--cache-budget-mib",
                "256",
                "new",
            ])
            .arg(&input)
            .arg(&output)
            .args(["--resolution", "512"]);
            "New 512 px TextureCraft project from the source mesh. Inspect UVs before painting."
        }
        _ => return Err("Unsupported recipe".into()),
    };
    run(cmd, temp.path(), vendor)?;
    let meta = fs::symlink_metadata(&output).map_err(msg)?;
    if !meta.is_file()
        || meta.len() == 0
        || meta.len() > 512 << 20
        || fs::read_dir(temp.path()).map_err(msg)?.count() != 1
    {
        return Err("Expected a single standalone file within the output limit".into());
    }
    if ext == "glb" {
        let b = fs::read(&output).map_err(msg)?;
        let glb = gltf::binary::Glb::from_slice(&b).map_err(msg)?;
        let doc: Value = serde_json::from_slice(&glb.json).map_err(msg)?;
        if doc["meshes"].as_array().is_none_or(Vec::is_empty) || glb.bin.is_none() {
            return Err("No model in the exported file".into());
        }
    }
    lib.attach_derivative(
        &output,
        Derivative {
            original_id: a.id.clone(),
            original_sha256: a.sha256.clone(),
            target: f.into(),
            target_version: t.sha256.clone(),
            recipe: format!("{vendor} · {f} · workshop/1"),
            quality_changes: change.into(),
        },
    )
    .map_err(msg)
}

// Blender's own command interface. Static text only. All paths and choices are
// provided as separate argv entries after -- and never interpolated as code.
const BLENDER: &str = r#"
import bpy, sys, os
src, dest, target = sys.argv[-3:]
bpy.ops.wm.read_factory_settings(use_empty=True)
kind = os.path.splitext(src)[1].lower()
op = {'.glb': bpy.ops.import_scene.gltf, '.gltf': bpy.ops.import_scene.gltf, '.ply': bpy.ops.wm.ply_import, '.stl': bpy.ops.wm.stl_import}[kind]
if 'FINISHED' not in op(filepath=src):
    raise ValueError('Import failed')
meshes = [obj for obj in bpy.context.scene.objects if obj.type == 'MESH']
if not meshes:
    raise ValueError('Empty mesh')
if target.startswith('glb-lod'):
    ratio = {'glb-lod50': 0.5, 'glb-lod25': 0.25}[target]
    for obj in meshes:
        if obj.data.shape_keys or obj.find_armature():
            raise ValueError('Only static meshes support this recipe')
        if len(obj.data.polygons) >= 12:
            mod = obj.modifiers.new(name='Workshop LOD', type='DECIMATE')
            mod.ratio = ratio
            mod.use_collapse_triangulate = True
if target.startswith('glb'):
    result = bpy.ops.export_scene.gltf(filepath=dest, export_format='GLB', export_apply=target.startswith('glb-lod'))
elif target == 'blend':
    bpy.ops.file.pack_all()
    result = bpy.ops.wm.save_as_mainfile(filepath=dest, compress=True)
elif target == 'obj':
    result = bpy.ops.wm.obj_export(filepath=dest, export_materials=False)
elif target == 'fbx':
    result = bpy.ops.export_scene.fbx(filepath=dest, path_mode='COPY', embed_textures=True, add_leaf_bones=False)
elif target == 'usdc':
    result = bpy.ops.wm.usd_export(filepath=dest, export_textures_mode='KEEP', export_materials=False)
if 'FINISHED' not in result:
    raise ValueError('Export failed')
"#;
