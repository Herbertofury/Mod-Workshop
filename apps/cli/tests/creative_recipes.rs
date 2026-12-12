//! CLI coverage using only generated art and a temporary library.
use image::{Rgba, RgbaImage};
use mw_sdk::library::{Library, Source};
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn run(dir: &Path, args: &[&str]) -> Output {
    command(dir, "app", args)
}
fn command(dir: &Path, group: &str, args: &[&str]) -> Output {
    let exe =
        std::env::var_os("MW_TEST_RECIPE_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_mw").into());
    Command::new(exe)
        .current_dir(dir)
        .args(["--json", group, "--root", "library"])
        .args(args)
        .output()
        .unwrap()
}
fn ok(dir: &Path, args: &[&str]) -> Value {
    let out = run(dir, args);
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
#[test]
fn atlas_manifest_round_trips_every_pixel_and_reuses_exact_work() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let lib = Library::open(root.join("library")).unwrap();
    let mut ids = vec![];
    let mut originals = vec![];
    for (n, (w, h)) in [(3, 2), (7, 11), (1, 1), (5, 3), (3, 4)]
        .into_iter()
        .enumerate()
    {
        let img = RgbaImage::from_fn(w, h, |x, y| {
            Rgba([n as u8, x as u8, y as u8, ((x + y) * 15) as u8])
        });
        let path = root.join(format!("frame {n}.png"));
        img.save(&path).unwrap();
        ids.push(lib.link(&path, Source::default()).unwrap().id);
        originals.push(img);
    }
    let mut args = vec!["atlas", "--width", "15", "--padding", "1"];
    args.extend(ids.iter().map(String::as_str));
    args.push("--dry-run");
    let plan = ok(root, &args);
    assert_eq!(plan["dry_run"], true);
    assert!(!lib.root().join("Atlases").exists());
    args.pop();
    let built = ok(root, &args);
    assert_eq!(built["key"], plan["key"]);
    assert_eq!(built["frames"], ids.len());
    assert_eq!(built["sha256"], plan["sha256"]);
    assert_eq!(built["reused"], false);
    assert_eq!(ok(root, &args)["reused"], true);
    let key = built["key"].as_str().unwrap();
    assert_eq!(ok(root, &["verify-atlas", key])["key"], key);
    let output = built["image"].as_str().unwrap();
    let manifest = built["manifest"].as_str().unwrap();
    let json = fs::read_to_string(manifest).unwrap();
    assert!(!json.contains("frame 0.png"));
    let doc: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(doc["meta"]["sha256"], built["sha256"]);
    assert_eq!(doc["meta"]["image"], "atlas.png");
    let atlas = image::open(output).unwrap().into_rgba8();
    assert!(atlas.width() <= 15);
    let mut occupied = std::collections::HashSet::new();
    for (i, original) in originals.iter().enumerate() {
        let frame = &doc["frames"][i];
        assert_eq!(frame["source"]["id"], ids[i]);
        assert_eq!(
            frame["source"]["sha256"],
            lib.verify(&ids[i]).unwrap().sha256
        );
        let x = frame["frame"]["x"].as_u64().unwrap() as u32;
        let y = frame["frame"]["y"].as_u64().unwrap() as u32;
        assert_eq!(frame["frame"]["w"], original.width());
        assert_eq!(frame["frame"]["h"], original.height());
        assert!((frame["uv"][0].as_f64().unwrap() - x as f64 / atlas.width() as f64).abs() < 1e-6);
        for dx in 0..original.width() + 2 {
            for dy in 0..original.height() + 2 {
                let p = (x + dx - 1, y + dy - 1);
                assert!(occupied.insert(p), "frames overlap");
                assert_eq!(
                    atlas.get_pixel(p.0, p.1),
                    original.get_pixel(
                        dx.saturating_sub(1).min(original.width() - 1),
                        dy.saturating_sub(1).min(original.height() - 1)
                    )
                );
            }
        }
    }
    assert_eq!(lib.list().unwrap().len(), ids.len());
    args.swap(5, 6);
    assert_ne!(ok(root, &args)["key"], key);
    args.swap(5, 6);
    fs::write(output, b"edited").unwrap();
    assert!(!run(root, &args).status.success());
    assert_eq!(fs::read(output).unwrap(), b"edited");
    assert!(!run(root, &["verify-atlas", key]).status.success());
    fs::write(manifest, b"{}").unwrap();
    let err = run(root, &["verify-atlas", key]);
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("manifest digest"));
}

#[test]
fn atlas_rejects_disallowed_or_changed_sources_and_untrusted_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let lib = Library::open(root.join("library")).unwrap();
    let path = root.join("sprite.png");
    RgbaImage::new(16, 16).save(&path).unwrap();
    let id = lib.link(&path, Source::default()).unwrap().id;
    let mut restricted = Source::default();
    restricted.rights.modification = Some(false);
    let denied = lib.import(&path, restricted).unwrap().id;
    let deep = root.join("16bit.png");
    image::ImageBuffer::<Rgba<u16>, Vec<u16>>::new(1, 1)
        .save(&deep)
        .unwrap();
    let high = lib.import(&deep, Source::default()).unwrap().id;
    for args in [
        vec!["atlas", &denied],
        vec!["atlas", &high],
        vec!["atlas", &id, &id],
        vec!["atlas", "--width", "19", &id],
        vec!["atlas", "--padding", "33", &id],
        vec!["verify-atlas", "../outside"],
        vec!["verify-atlas", "incomplete"],
    ] {
        assert!(!run(root, &args).status.success(), "{args:?}");
    }
    assert!(!lib.root().join("Atlases").exists());
    let out = ok(root, &["atlas", "--padding", "0", &id]);
    fs::write(&path, "changed master").unwrap();
    assert!(
        !run(root, &["verify-atlas", out["key"].as_str().unwrap()])
            .status
            .success()
    );
    assert!(!run(root, &["atlas", &id]).status.success());
}

#[test]
fn single_and_batch_static_mesh_cli_retain_originals() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let lib = Library::open(root.join("library")).unwrap();
    let path = root.join("triangle.obj");
    let src = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    fs::write(&path, src).unwrap();
    let id = lib.link(&path, Source::default()).unwrap().id;
    let available = ok(root, &["recipes", &id]);
    assert!(
        available
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["format"] == "glb-static"
                && v["installed"] == true
                && v["tool"] == "workshop")
    );
    let converted = ok(root, &["convert", &id, "glb-static"]);
    assert_eq!(converted["technical"]["triangles"], 1);
    let body = serde_json::json!({"id":id,"format":"glb-static"}).to_string();
    assert!(
        !command(root, "library", &["call", "convert", &body])
            .status
            .success()
    );
    let scoped = command(
        root,
        "library",
        &["call", "convert", &body, "--allow-convert"],
    );
    assert!(scoped.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&scoped.stdout).unwrap()["asset"]["id"],
        converted["id"]
    );
    let batch = ok(root, &["batch", "glb-static", &id, &id]);
    assert_eq!(batch[0]["asset"], converted["id"]);
    assert_eq!(batch.as_array().unwrap().len(), 1);
    let failed = run(root, &["batch", "glb-static", "invalid", &id]);
    assert!(!failed.status.success());
    let report: Value = serde_json::from_slice(&failed.stdout).unwrap();
    assert!(report[0]["error"].is_string());
    assert_eq!(report[1]["asset"], converted["id"]);
    assert_eq!(fs::read(path).unwrap(), src);
}

#[test]
fn cli_checks_avatar_metadata_before_conversion() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let lib = Library::open(root.join("library")).unwrap();
    let path = root.join("triangle.obj");
    fs::write(&path, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let id = lib.link(&path, Source::default()).unwrap().id;
    let output = ok(root, &["convert", &id, "glb-static"]);
    let bytes = fs::read(lib.root().join(output["path"].as_str().unwrap())).unwrap();
    let end = 20 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut doc: Value = serde_json::from_slice(&bytes[20..end]).unwrap();
    for (extension, meta, allowed) in [
        (
            "VRMC_vrm",
            serde_json::json!({"modification":"allowModification"}),
            true,
        ),
        (
            "VRMC_vrm",
            serde_json::json!({"modification":"prohibited"}),
            false,
        ),
        ("VRMC_vrm", serde_json::json!({}), false),
        ("VRM", serde_json::json!({"licenseName":"CC_BY_ND"}), false),
    ] {
        doc["extensionsUsed"] = serde_json::json!([extension]);
        doc["extensions"] = serde_json::json!({(extension):{"meta":meta}});
        let mut chunk = serde_json::to_vec(&doc).unwrap();
        chunk.resize(chunk.len().next_multiple_of(4), b' ');
        let mut glb = bytes[..20].to_vec();
        glb[12..16].copy_from_slice(&(chunk.len() as u32).to_le_bytes());
        glb.extend_from_slice(&chunk);
        glb.extend_from_slice(&bytes[end..]);
        let length = glb.len() as u32;
        glb[8..12].copy_from_slice(&length.to_le_bytes());
        fs::write(root.join("fixture.vrm"), glb).unwrap();
        // Call the selected binary for both import and export, so an older
        // installed reader cannot get a newer library's permission metadata.
        let imported = command(root, "library", &["import", "fixture.vrm"]);
        assert!(imported.status.success());
        let asset: Value = serde_json::from_slice(&imported.stdout).unwrap();
        assert_eq!(
            run(
                root,
                &["convert", asset["id"].as_str().unwrap(), "glb-static"]
            )
            .status
            .success(),
            allowed,
            "{meta}"
        );
    }
}

#[test]
#[ignore = "writes a new generated Hyperfine corpus to MW_ATLAS_STAGE"]
fn generate_atlas_measurement_set() {
    let root = std::path::PathBuf::from(std::env::var_os("MW_ATLAS_STAGE").unwrap());
    fs::create_dir(&root).unwrap();
    let lib = Library::open(root.join("library")).unwrap();
    let mut ids = vec![];
    for n in 0..48 {
        let path = root.join(format!("tile-{n}.png"));
        RgbaImage::from_fn(192, 192, |x, y| {
            Rgba([
                (x + n * 5) as u8,
                (y + n * 3) as u8,
                ((x + y) / 16) as u8,
                if (x / 32 + y / 32 + n) % 2 == 0 {
                    255
                } else {
                    0
                },
            ])
        })
        .save(&path)
        .unwrap();
        ids.push(lib.link(&path, Source::default()).unwrap().id);
    }
    fs::write(root.join("ids.txt"), ids.join(" ")).unwrap();
}
