//! Exercise the real native CLI, a temporary catalog and the pinned web runtime.
//! Every source is generated here. No user-configured catalog or project is consulted.
use mw_library::{Library, ProjectManifest, Rights, Source};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Workshop {
    exe: PathBuf,
    runtime: PathBuf,
    scratch: tempfile::TempDir,
}
impl Workshop {
    fn new(workspace: &Path) -> Self {
        let target = workspace.join("target");
        for path in [workspace, &target] {
            let m = path.symlink_metadata().unwrap();
            assert!(m.is_dir() && !m.is_symlink());
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                assert_eq!(m.file_attributes() & 0x400, 0);
            }
        }
        let scratch = tempfile::Builder::new()
            .prefix("mw-scene-cli-")
            .tempdir_in(&target)
            .unwrap();
        assert_eq!(
            scratch.path().canonicalize().unwrap().parent(),
            Some(target.canonicalize().unwrap().as_path())
        );
        let exe = PathBuf::from(
            env::var_os("MW_SCENE_TEST_CLI")
                .expect("Set MW_SCENE_TEST_CLI to a verified local mw executable"),
        );
        let runtime = PathBuf::from(
            env::var_os("MW_SCENE_TEST_RUNTIME")
                .expect("Set MW_SCENE_TEST_RUNTIME to its verified runtime directory"),
        );
        assert!(exe.is_absolute() && exe.is_file());
        assert!(runtime.is_absolute() && runtime.join("runtime.json").is_file());
        Self {
            exe,
            runtime,
            scratch,
        }
    }
    fn run(&self, args: &[&str]) -> Output {
        let dir = self.scratch.path();
        Command::new(&self.exe)
            .current_dir(dir)
            .env("TMP", dir)
            .env("TEMP", dir)
            .args(["--vault", "vault", "scene", "--root", "library"])
            .args(args)
            .output()
            .unwrap()
    }
    fn scene(&self, args: &[&str]) -> Value {
        let result = self.run(args);
        assert!(
            result.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice(&result.stdout).unwrap()
    }
    fn read(&self, path: &str) -> Value {
        serde_json::from_slice(&fs::read(self.scratch.path().join(path)).unwrap()).unwrap()
    }
    fn apply(&self, map: &str, commands: Value) {
        fs::write(
            self.scratch.path().join("commands.json"),
            serde_json::to_vec_pretty(&commands).unwrap(),
        )
        .unwrap();
        self.scene(&["apply", map, "commands.json"]);
    }
}

// Split the synthetic GLB's last buffer view into a PNG and preserve the other
// (skin, geometry and animation) bytes as a separate companion in a subfolder.
fn split_fixture(dir: &Path, library: &Library, mut receipt: Source) -> mw_library::Asset {
    let glb = fs::read(dir.join("animated.glb")).unwrap();
    let end = 20 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let mut doc: Value = serde_json::from_slice(&glb[20..end]).unwrap();
    let payload = &glb[end + 8..];
    let views = doc["bufferViews"].as_array_mut().unwrap();
    let texture = views.pop().unwrap();
    let offset = texture["byteOffset"].as_u64().unwrap() as usize;
    let size = texture["byteLength"].as_u64().unwrap() as usize;
    assert_eq!(
        doc["images"][0]["bufferView"],
        doc["bufferViews"].as_array().unwrap().len()
    );
    fs::create_dir(dir.join("textures")).unwrap();
    fs::create_dir(dir.join("mesh")).unwrap();
    let texture = dir.join("textures/checker.png");
    let mesh = dir.join("mesh/rig.bin");
    fs::write(&texture, &payload[offset..offset + size]).unwrap();
    fs::write(&mesh, &payload[..offset]).unwrap();
    doc["images"][0] = json!({"uri":"textures/checker.png"});
    doc["buffers"][0] = json!({"uri":"mesh/rig.bin","byteLength":offset});
    receipt.filename = "animated.gltf".into();
    let path = dir.join(&receipt.filename);
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    library
        .import_bundle(&path, receipt, &[mesh, texture])
        .unwrap()
}

#[test]
#[ignore = "Requires the native CLI, its matching local web runtime and Node"]
fn pinned_scene_roundtrip_and_scoped_export() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let app = Workshop::new(workspace);
    let dir = app.scratch.path();
    let runtime = app.runtime.to_str().unwrap();
    let script = workspace.join("crates/scene/tests/animated-fixture.mjs");
    let result=Command::new("node").current_dir(dir)
        .env("TMP",dir).env("TEMP",dir).args(["--input-type=module","-e",
        "import{pathToFileURL}from'node:url';import{writeFileSync}from'node:fs';const {fixture}=await import(pathToFileURL(process.argv[1]));writeFileSync('animated.glb',fixture(),{flag:'wx'})"])
        .arg(script).status().unwrap();
    assert!(result.success());
    let source = dir.join("animated.glb");
    let library = Library::open(dir.join("library")).unwrap();
    // Two synthetic receipts point at one generated master. Only the fixture
    // receipt carries the test's explicit permission for local package output.
    let private = library.import(&source, Source::default()).unwrap();
    let approved = library
        .import(
            &source,
            Source {
                site: "Synthetic fixtures".into(),
                creator: "Workshop tests".into(),
                license: "Local test fixture".into(),
                rights: Rights {
                    redistribution: Some(true),
                    credit: "Generated checker".into(),
                    evidence_url: "https://example.invalid/fixture".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(private.sha256, approved.sha256);
    assert_ne!(private.id, approved.id);
    let gltf = split_fixture(dir, &library, approved.source.clone());
    drop(library);

    app.scene(&["new", "local.json", "--name", "Local test"]);
    app.scene(&["place", "local.json", &private.id]);
    app.scene(&["export", "local.json", "private", "--reference"]);
    assert!(app.read("private/assets.json")["assets"][0]["path"].is_null());
    let denied = app.run(&["web", "local.json", "denied", "--runtime", runtime]);
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("redistribution review"));
    assert!(!dir.join("denied").exists());

    app.scene(&["new", "map.json", "--name", "Receipt test"]);
    app.apply("map.json",json!([
        {"op":"add","kind":"terrain","name":"Sand","position":[0,-0.1,0]},
        {"op":"place_at","name":"Checker","asset_id":approved.id,"sha256":approved.sha256,
         "placement":{"xz":[1.6,2.1],"grid":0.25,"surface":true}},
        {"op":"configure","id":2,"components":{"clip":{"name":"Bounce","rate":1.0,"offset":0.125,"looping":true}}},
        {"op":"add","kind":"box","name":"Base","position":[-1,0.5,3]},
        {"op":"arrange","ids":[2,3],"axis":"z","operation":{"mode":"align","anchor":2}},
        {"op":"group","ids":[2,3],"name":"Pair"},
        {"op":"relocate","id":4,"xz":[0,0.5],"grid":0.25,"surface":true},
        {"op":"ungroup","id":4}
    ]));
    let authored = app.read("map.json");
    for index in [1, 2] {
        assert_eq!(authored["nodes"][index]["transform"]["position"][2], 0.5);
    }
    let bytes = fs::read(dir.join("map.json")).unwrap();
    app.scene(&["undo", "map.json"]);
    assert_eq!(app.read("map.json")["nodes"], json!([]));
    app.scene(&["redo", "map.json"]);
    assert_eq!(fs::read(dir.join("map.json")).unwrap(), bytes);
    let checked = app.scene(&["validate", "map.json", "--assets", "--play"]);
    assert_eq!(checked["assets_checked"], true);
    assert_eq!(checked["play_checked"], true);
    app.scene(&["web", "map.json", "game", "--runtime", runtime]);
    let manifest: ProjectManifest = serde_json::from_value(app.read("game/assets.json")).unwrap();
    assert_eq!(manifest.assets.len(), 1);
    assert_eq!(manifest.assets[0].id, approved.id);
    assert_eq!(
        fs::read_to_string(dir.join("game/CREDITS.txt")).unwrap(),
        manifest.credits()
    );
    assert_eq!(
        fs::read(
            dir.join("game")
                .join(manifest.assets[0].path.as_ref().unwrap())
        )
        .unwrap(),
        fs::read(source).unwrap()
    );
    assert_eq!(app.read("game/scene.json"), authored);
    assert_eq!(
        app.scene(&["serve", "game", "--check"])["status"],
        "checked"
    );
    app.scene(&["new", "split.json", "--name", "Companion test"]);
    app.apply("split.json",json!([
        {"op":"place_at","name":"Checker","asset_id":gltf.id,"sha256":gltf.sha256,"placement":{}},
        {"op":"configure","id":1,"components":{"clip":{"name":"Bounce","rate":1.0,"offset":0.125,"looping":true}}}
    ]));
    app.scene(&["web", "split.json", "split", "--runtime", runtime]);
    let split: ProjectManifest = serde_json::from_value(app.read("split/assets.json")).unwrap();
    assert_eq!(split.assets.len(), 1);
    assert_eq!(split.assets[0].dependencies.len(), 2);
    let home = dir
        .join("split")
        .join(split.assets[0].path.as_ref().unwrap());
    for dep in &split.assets[0].dependencies {
        assert_eq!(
            fs::read(home.parent().unwrap().join(&dep.path)).unwrap(),
            fs::read(dir.join(&dep.path)).unwrap()
        );
    }
    assert_eq!(
        app.scene(&["serve", "split", "--check"])["status"],
        "checked"
    );
    if env::var_os("MW_SCENE_TEST_PLAY").as_deref() == Some(std::ffi::OsStr::new("1")) {
        for site in ["game", "split"] {
            let run = Command::new("node")
                .current_dir(dir)
                .env("TMP", dir)
                .env("TEMP", dir)
                .arg(workspace.join("crates/scene/tests/receipt-smoke.mjs"))
                .arg(&app.exe)
                .arg(site)
                .status()
                .unwrap();
            assert!(run.success());
        }
    }
    // A same-length change to a copied companion must prevent a new host from
    // accepting the package even if all metadata and the main glTF are intact.
    let companion = home.parent().unwrap().join("mesh/rig.bin");
    let original = fs::read(dir.join("mesh/rig.bin")).unwrap();
    let mut edited = original.clone();
    edited[0] ^= 1;
    fs::write(companion, edited).unwrap();
    assert!(!app.run(&["serve", "split", "--check"]).status.success());
    assert_eq!(fs::read(dir.join("mesh/rig.bin")).unwrap(), original);
    app.scratch.close().unwrap();
}
