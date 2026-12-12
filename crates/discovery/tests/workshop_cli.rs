//! End-to-end consumer test through the native Workshop CLI and mw-sdk.
//! Run 'cargo build -p mw' first, then explicitly opt in using --ignored.
//! All managed originals and test state live in a new temporary target folder.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires a current debug mw CLI and two small public source transfers"]
fn managed_blender_and_motion_archive() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let binary = target
        .join("debug")
        .join(format!("mw{}", std::env::consts::EXE_SUFFIX));
    assert!(binary.is_file(), "Run cargo build -p mw first");
    let stage = tempfile::Builder::new()
        .prefix("discovery-sdk-")
        .tempdir_in(target)
        .unwrap();
    let root = stage.path().join("library");
    let run = |args: &[&str]| {
        Command::new(&binary)
            .current_dir(stage.path())
            .arg("--vault")
            .arg(stage.path().join("vault"))
            .args(["library", "--root"])
            .arg(&root)
            .args(args)
            .output()
            .unwrap()
    };
    let call = |args: &[&str]| -> Value {
        let output = run(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("Expected Workshop JSON")
    };
    for (source, id, variant, sha256) in [
        (
            "blender",
            "rileyb3d--quorum-soap-dispenser-4805450",
            "blend",
            "b0479cfc53c01a8e0e5c75eafee124f6e59325089a9c1bec71deb04996daa3fb",
        ),
        (
            "huggingface",
            "kinemiq--free-game-animations",
            "fbx",
            "4ecea37e2117a762c8d2be10c7e0f06d9c7c9005af0f9caa64c8ce5d424efb0e",
        ),
    ] {
        let plan = call(&["plan", source, id, variant]);
        assert!(plan["existing"].is_null());
        assert_eq!(plan["free"], true);
        let download = call(&["download", source, id, variant]);
        let asset = &download["asset"];
        let local = asset["id"].as_str().unwrap();
        let path = Path::new(download["local_path"].as_str().unwrap())
            .canonicalize()
            .unwrap();
        assert!(path.starts_with(root.canonicalize().unwrap()));
        assert_eq!(asset["sha256"], sha256);
        assert_eq!(
            format!("{:x}", Sha256::digest(fs::read(path).unwrap())),
            sha256
        );
        assert_eq!(call(&["inspect", local])["asset"], *asset);
        assert_eq!(call(&["verify", local])["asset"], *asset);
        assert_eq!(
            call(&["plan", source, id, variant])["existing"]["id"],
            local
        );
        assert_eq!(
            call(&["download", source, id, variant])["asset"]["id"],
            local
        );
        let proof = &asset["source"];
        assert_eq!(proof["site"], source);
        assert_eq!(proof["source_id"], id);
        assert_eq!(proof["license"], "CC0-1.0");
        assert_eq!(proof["rights"]["commercial"], true);
        assert_eq!(proof["url"], plan["url"]);
        assert_eq!(proof["download_url"], plan["variant"]["url"]);
        assert_eq!(proof["variant"], variant);
        assert_eq!(proof["evidence"], "provider");
        assert_eq!(proof["extra"]["source_sha256"], sha256);
        let info = &proof["extra"]["metadata"];
        let technical = &asset["technical"];
        assert!(technical["inspection_error"].is_null(), "{technical}");
        if source == "blender" {
            assert_eq!(proof["creator"], "Riley Brown");
            assert_eq!(info["sha256"], sha256);
            assert_eq!(info["member_count"], 1);
            assert_eq!(info["blender_version"], "5.2.45");
            assert_eq!(asset["format"], "blend");
            eprintln!("Blender library inspection: {technical}");
            assert_eq!(technical["inspection"], "Blender data blocks");
            assert_eq!(technical["complete"], true);
            assert!(technical["blocks"].as_u64().is_some_and(|v| v > 0));
            assert!(!run(&["extract", local, "not-an-archive"]).status.success());
            assert!(!stage.path().join("not-an-archive").exists());
        } else {
            assert_eq!(asset["format"], "zip");
            assert_eq!(info["clip_count"], 35);
            assert_eq!(technical["container"], "zip");
            assert_eq!(technical["files"], 37);
            let members = technical["members"].as_array().unwrap();
            assert_eq!(members.iter().filter(|m| m["format"] == "fbx").count(), 36);
            assert!(
                members
                    .iter()
                    .all(|m| m["sha256"].as_str().is_some_and(|s| s.len() == 64))
            );
            let existing = stage.path().join("existing");
            fs::create_dir(&existing).unwrap();
            assert!(
                !run(&["extract", local, existing.to_str().unwrap()])
                    .status
                    .success()
            );
            assert!(existing.read_dir().unwrap().next().is_none());
            eprintln!("KinemIQ release: 37 members with hashes, existing destination refused");
        }
    }
    assert!(!root.read_dir().unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".mw-transfer-")
    }));
}
