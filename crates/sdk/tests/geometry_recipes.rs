use mw_sdk::{
    library::{Library, Source},
    mesh::Model,
    recipes,
    tools::Workstation,
};
use std::{fs, path::PathBuf};

const MESH: &str = "# cube in original units\nmtllib ../unused.mtl\nv 2 3 4 1 0 0\nv 4 3 4\nv 4 5 4\nv 2 5 4\nv 2 3 6\nv 4 3 6\nv 4 5 6\nv 2 5 6\nf 4 3 2 1\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n";

#[test]
fn native_glb_keeps_geometry_and_provenance_without_external_inputs() {
    let d = tempfile::tempdir().unwrap();
    let lib = Library::open(d.path().join("library")).unwrap();
    let path = d.path().join("source.obj");
    fs::write(&path, MESH).unwrap();
    let original = lib.link(&path, Source::default()).unwrap();
    let ws = Workstation::default();
    assert!(recipes::installed(&ws, "glb-static"));
    assert!(!recipes::installed(&ws, "glb-collision"));
    assert!(!recipes::installed(&ws, "unknown"));
    let convert = || ws.convert(&lib, &original.id, "glb-static");
    let out = convert().unwrap();
    assert_eq!(
        out.technical["accessor_bounds"]["min"],
        serde_json::json!([2., 3., 4.])
    );
    assert_eq!(
        out.technical["accessor_bounds"]["max"],
        serde_json::json!([4., 5., 6.])
    );
    assert_eq!(out.technical["triangles"], 12);
    assert_eq!(Model::load(&lib, &out).unwrap().triangles, 12);
    assert!(out.dependencies.is_empty());
    let data = gltf::Gltf::open(lib.path(&out).unwrap()).unwrap();
    assert_eq!(data.images().len(), 0);
    assert_eq!(data.materials().len(), 0);
    assert!(
        data.buffers()
            .all(|b| matches!(b.source(), gltf::buffer::Source::Bin))
    );
    assert_eq!(
        out.derivative.as_ref().unwrap().original_sha256,
        original.sha256
    );
    assert_eq!(convert().unwrap().id, out.id);
    assert_eq!(lib.list().unwrap().len(), 2);
    assert!(ws.convert(&lib, &out.id, "glb-static").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), MESH);
    fs::write(&path, "changed").unwrap();
    assert!(convert().is_err());
    fs::write(&path, MESH).unwrap();
    fs::write(lib.path(&out).unwrap(), "damaged output").unwrap();
    assert!(convert().is_err());
}

#[test]
fn reject_ineligible_masters_and_no_surface() {
    let d = tempfile::tempdir().unwrap();
    let l = Library::open(d.path().join("library"))
        .unwrap()
        .with_mature(true);
    let p = d.path().join("source.obj");
    fs::write(&p, MESH).unwrap();
    for denied in [true, false] {
        let mut source = Source::default();
        source.rights.modification = Some(!denied);
        source.mature = !denied;
        let original = l.import(&p, source).unwrap();
        assert!(recipes::supported(&original).is_empty());
        assert!(
            Workstation::default()
                .convert(&l, &original.id, "glb-static")
                .is_err()
        );
    }
    fs::write(&p, "v 1 2 3\nv 4 5 6\nv 7 8 9\nf 1 2 3\n").unwrap();
    let item = l.import(&p, Source::default()).unwrap();
    assert!(
        Workstation::default()
            .convert(&l, &item.id, "glb-static")
            .is_err()
    );
}

#[test]
fn vrm_container_rest_pose_applies_node_transform() {
    let dir = tempfile::tempdir().unwrap();
    let l = Library::open(dir.path().join("library")).unwrap();
    let src = dir.path().join("source.obj");
    fs::write(&src, MESH).unwrap();
    let ws = Workstation::default();
    let obj = l.import(&src, Source::default()).unwrap();
    let base = ws.convert(&l, &obj.id, "glb-static").unwrap();
    let mut glb =
        gltf::binary::Glb::from_reader(fs::File::open(l.path(&base).unwrap()).unwrap()).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
    doc["nodes"][0]["translation"] = serde_json::json!([10, 20, 30]);
    doc["extensionsUsed"] = serde_json::json!(["VRMC_vrm"]);
    doc["extensions"] = serde_json::json!({"VRMC_vrm":{"specVersion":"1.0","meta":{"modification":"allowModification"}}});
    glb.json = serde_json::to_vec(&doc).unwrap().into();
    let path = dir.path().join("avatar.vrm");
    fs::write(&path, glb.to_vec().unwrap()).unwrap();
    let avatar = l.import(&path, Source::default()).unwrap();
    let out = ws.convert(&l, &avatar.id, "glb-static").unwrap();
    assert_eq!(
        out.technical["accessor_bounds"]["min"],
        serde_json::json!([12., 23., 34.])
    );
    assert!(out.technical["vrm"].is_null());
    assert_eq!(out.technical["triangles"], 12);
    for blocked in [
        serde_json::json!({"VRMC_vrm":{"meta":{}}}),
        serde_json::json!({"VRMC_vrm":{"meta":{"modification":"prohibited"}}}),
        serde_json::json!({"VRM":{"meta":{"licenseName":"CC_BY_ND"}}}),
        serde_json::json!({"VRM":{"meta":{"licenseName":"Other"}}}),
        serde_json::json!({}),
    ] {
        doc["extensions"] = blocked;
        glb.json = serde_json::to_vec(&doc).unwrap().into();
        fs::write(&path, glb.to_vec().unwrap()).unwrap();
        let prohibited = l.import(&path, Source::default()).unwrap();
        assert!(ws.convert(&l, &prohibited.id, "glb-static").is_err());
    }
}

#[test]
#[ignore = "requires the local verified Hullyeah installation and generated Blender box fixtures"]
fn generated_blender_meshes_and_real_hullyeah() {
    let dir = tempfile::tempdir().unwrap();
    let l = Library::open(dir.path().join("library")).unwrap();
    let fixtures = PathBuf::from(std::env::var_os("MW_BOX_FIXTURES").unwrap());
    let ws = Workstation::load().unwrap();
    let mut cases = vec![];
    let plane = dir.path().join("flat.obj");
    fs::write(&plane, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let flat = l.import(&plane, Source::default()).unwrap();
    assert!(ws.convert(&l, &flat.id, "glb-collision").is_err());
    for ext in ["obj", "fbx", "stl", "ply"] {
        let input = fixtures.join(format!("box.{ext}"));
        let original = l.link(&input, Source::default()).unwrap();
        let mesh = ws.convert(&l, &original.id, "glb-static").unwrap();
        assert_eq!(Model::load(&l, &mesh).unwrap().triangles, 12);
        println!(
            "{ext}: {} B static GLB, {} triangles",
            mesh.bytes, mesh.technical["triangles"]
        );
        if ext == "obj" {
            let glb = dir.path().join("cube.glb");
            fs::copy(l.path(&mesh).unwrap(), &glb).unwrap();
            cases.push(l.import(&glb, Source::default()).unwrap());
        }
        cases.push(original);
    }
    for original in cases {
        let convert = |f| ws.convert(&l, &original.id, f).unwrap();
        let out = convert("glb-collision");
        assert_eq!(
            out.derivative.as_ref().unwrap().target_version,
            ws.tool("hullyeah").unwrap().sha256
        );
        let doc = gltf::Gltf::open(l.path(&out).unwrap()).unwrap();
        assert!(doc.nodes().any(|n| n.name() == Some("UCX_mesh_01")));
        assert!(Model::load(&l, &out).unwrap().triangles > 12);
        let scene = convert("godot-collision");
        let data = fs::read_to_string(l.path(&scene).unwrap()).unwrap();
        assert!(data.contains("StaticBody3D") && data.contains("ConvexPolygonShape3D"));
        assert!(!data.contains("script") && !data.contains("ext_resource"));
        assert_eq!(convert("godot-collision").id, scene.id);
        let mut changed = ws.clone();
        changed.tools.get_mut("hullyeah").unwrap().sha256 = "0".repeat(64);
        assert!(
            changed
                .convert(&l, &original.id, "godot-collision")
                .is_err()
        );
        println!(
            "{}: {} B GLB + {} B Godot scene",
            original.format, out.bytes, scene.bytes
        );
        l.verify(&original.id).unwrap();
    }
}

#[test]
#[ignore = "requires the configured local Hullyeah and Godot 4 console binaries"]
fn godot_loads_the_script_free_collision_scene() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let lib = Library::open(root.join("library")).unwrap();
    let source = root.join("cube.obj");
    fs::write(&source, MESH).unwrap();
    let original = lib.import(&source, Source::default()).unwrap();
    let tools = Workstation::load().unwrap();
    let shape = tools
        .convert(&lib, &original.id, "godot-collision")
        .unwrap();
    let project = root.join("fixture");
    fs::create_dir(&project).unwrap();
    fs::copy(lib.path(&shape).unwrap(), project.join("collision.tscn")).unwrap();
    fs::write(project.join("project.godot"),
        "config_version=5\n[application]\nconfig/name=\"Workshop collision test\"\nrun/main_scene=\"res://collision.tscn\"\n").unwrap();
    let engine = tools.tool("godot").unwrap();
    if engine.gui.is_some() {
        engine.checked(true).unwrap();
    }
    let log = root.join("engine.log");
    let mut cmd = mw_sdk::tools::app_command(&engine.checked(false).unwrap());
    for key in ["APPDATA", "LOCALAPPDATA", "USERPROFILE", "HOME"] {
        cmd.env(key, root.join("profile"));
    }
    let mut child = mw_sdk::worker::supervise(
        cmd.current_dir(&project)
            .args([
                "--headless",
                "--path",
                ".",
                "--quit",
                "--verbose",
                "--log-file",
            ])
            .arg(&log)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    )
    .unwrap();
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(started.elapsed().as_secs() < 30, "Godot load timed out");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let evidence = fs::read_to_string(log).unwrap();
    assert!(
        evidence.contains("Completed load for: 'res://collision.tscn'")
            && !evidence.contains("ERROR:"),
        "{evidence}"
    );
}
