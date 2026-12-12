//! Real two-process transfer recovery with graceful and ungraceful exits.
//! The parent only receives the checkpoint directory.
use mw_discovery::{TransferControl, checkpoint_id, checkpoints, details, download_checkpointed};
use std::{fs, path::Path, process::Command};

const ZIP: (&str, &str, &str) = ("ambientcg", "Wood099", "1K-JPG");
const BLEND: (&str, &str, &str) = ("blender", "cube-diorama--cube_diorama", "blend");
const BUNDLE: (&str, &str, &str) = ("polyhaven", "dirty_football", "blend/1k/blend");

fn target() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

#[test]
#[ignore = "child fixture for selected public restart checks"]
fn save_prefix() {
    let Some(name) = std::env::var_os("MW_CHECKPOINT_TEST_JOB") else {
        return;
    };
    let name = name.to_str().unwrap();
    assert!(
        name.starts_with("mw-restart-")
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    );
    let root = target().join("target").join(name);
    let dir = root.join("cache");
    let staging = root.join("stage");
    let kind = std::env::var("MW_CHECKPOINT_TEST_ASSET").unwrap();
    let ((source, id, variant), pause_after) = match kind.as_str() {
        "zip" => (ZIP, 128 << 10),
        "bundle" => (BUNDLE, 1_900_000),
        "blend" | "abrupt" => (BLEND, 5 << 20),
        _ => panic!("unsupported test file"),
    };
    let control = TransferControl::default();
    let asset = details(source, id).unwrap();
    let mut saved = 0;
    let error = download_checkpointed(&asset, variant, &staging, &dir, &control, |n, total| {
        if n > pause_after && n < total.unwrap() {
            if kind == "abrupt" {
                // Skip all Rust destructors in this isolated test child.
                std::process::exit(71);
            }
            saved = n;
            control.suspend();
        }
        true
    })
    .unwrap_err();
    assert_eq!(error, "Download suspended");
    assert!(control.is_suspended());
    assert!(fs::read_dir(staging).unwrap().next().is_none());
    let rows = checkpoints(&dir).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bytes, saved);
    assert!(saved > pause_after);
    eprintln!("saved {source} {id} {variant} prefix {saved}");
}

fn restart(kind: &str, selection: (&str, &str, &str)) {
    let root = tempfile::Builder::new()
        .prefix("mw-restart-")
        .tempdir_in(target().join("target"))
        .unwrap();
    let staging = root.path().join("stage");
    fs::create_dir(&staging).unwrap();
    let dir = root.path().join("cache");
    assert!(checkpoints(&dir).unwrap().is_empty() && !dir.exists());
    let exit = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "save_prefix", "--ignored", "--nocapture"])
        .env("MW_CHECKPOINT_TEST_JOB", root.path().file_name().unwrap())
        .env("MW_CHECKPOINT_TEST_ASSET", kind)
        .status()
        .unwrap();
    assert_eq!(exit.code(), Some(if kind == "abrupt" { 71 } else { 0 }));
    let (source, id, variant) = selection;
    let rows = checkpoints(&dir).unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.key, checkpoint_id(source, id, variant));
    assert!(row.bytes > 0 && row.bytes < row.total);
    if kind == "abrupt" {
        assert_eq!(row.bytes, 4 << 20);
        // The staging directory may survive the test process. It must
        // contain no partial source file, nor be used for restoration.
        for child in fs::read_dir(&staging).unwrap() {
            assert!(
                fs::read_dir(child.unwrap().path())
                    .unwrap()
                    .next()
                    .is_none()
            );
        }
    }
    let item = details(&row.source, &row.id).unwrap();
    let control = TransferControl::default();
    let sentinel = dir.join("private-material");
    fs::write(&sentinel, b"untouched").unwrap();
    let mut progress = 0;
    let receipt =
        download_checkpointed(&item, &row.variant, &staging, &dir, &control, |n, total| {
            progress = n;
            assert_eq!(total, Some(row.total));
            true
        })
        .unwrap();
    let expected = match kind {
        "zip" => "0079225aac7c93679f1a263a79f1d698c15069cea6e5898a262a489083eb7558",
        "blend" | "abrupt" => item.metadata["sha256"].as_str().unwrap(),
        "bundle" => {
            assert_eq!(receipt.dependencies.len(), 3);
            assert_eq!(receipt.bytes, 1_736_192);
            "7bd80d5b119884d4109fd85737e1e8cde79f77fe50cb842c3e494248f492b197"
        }
        _ => unreachable!(),
    };
    assert_eq!(receipt.sha256, expected);
    assert_eq!(progress, row.total);
    assert!(checkpoints(&dir).unwrap().is_empty());
    assert_eq!(fs::read(&sentinel).unwrap(), b"untouched");
    let resumed = control.resumed_bytes();
    eprintln!(
        "restored {kind} prefix {} last range offset {resumed} SHA256 {}",
        row.bytes, receipt.sha256
    );
    assert_eq!(
        resumed,
        if kind == "bundle" {
            row.bytes - receipt.bytes
        } else {
            row.bytes
        }
    );
}

#[test]
#[ignore = "transfers public ambientCG ZIP from two processes"]
fn resume_zip_after_restart() {
    restart("zip", ZIP);
}

#[test]
#[ignore = "transfers public Blender library across multiple segments"]
fn resume_blend_after_restart() {
    restart("blend", BLEND);
}

#[test]
#[ignore = "child stops mid-read on a public Blender library"]
fn resume_committed_segments_after_abrupt_exit() {
    restart("abrupt", BLEND);
}

#[test]
#[ignore = "transfers public Poly Haven bundle across a dependency boundary"]
fn resume_bundle_after_restart() {
    restart("bundle", BUNDLE);
}

#[test]
#[ignore = "cancels a public provider file after a partial transfer"]
fn cancel_retires_only_this_job() {
    let root = tempfile::tempdir_in(target().join("target")).unwrap();
    let cache = root.path().join("cache");
    let (source, id, variant) = ZIP;
    let item = details(source, id).unwrap();
    let control = TransferControl::default();
    let mut cancelled_at = 0;
    let result = download_checkpointed(&item, variant, root.path(), &cache, &control, |n, _| {
        if n > 128 * 1024 {
            cancelled_at = n;
            return false;
        }
        true
    });
    assert_eq!(result.unwrap_err(), "Download cancelled");
    assert!(control.is_cancelled());
    assert!(cancelled_at > 0);
    assert!(checkpoints(&cache).unwrap().is_empty());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}
