//! Live proof that recovery through the shared acquisition service commits
//! only complete originals and preserves linked bundle members.
use mw_sdk::{
    acquire_controlled, checkpoints, checkpoints_dir,
    library::Library,
    online::{self, TransferControl},
};
use std::{fs, path::Path};

#[test]
#[ignore = "transfers two public provider files into isolated temporary libraries"]
fn resume_verified_library_acquisitions() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    for (site, id, variant, stop, size, dependencies, hash) in [
        (
            "blender",
            "cube-diorama--cube_diorama",
            "blend",
            5 << 20,
            10_834_616,
            0,
            "56ed3c6ae8c57e633240cc66667a6361f1c3e4b24467f8b575059d805dce32e9",
        ),
        (
            "polyhaven",
            "dirty_football",
            "blend/1k/blend",
            1_900_000,
            1_736_192,
            3,
            "7bd80d5b119884d4109fd85737e1e8cde79f77fe50cb842c3e494248f492b197",
        ),
    ] {
        let scratch = tempfile::Builder::new()
            .prefix("mw-sdk-restart-")
            .tempdir_in(&target)
            .unwrap();
        let root = scratch.path();
        let unrelated = root.join(".mw-transfer-unrelated");
        fs::create_dir(&unrelated).unwrap();
        fs::write(unrelated.join("notes.txt"), b"user material").unwrap();
        let mut saved = 0;
        {
            let handle = TransferControl::default();
            let error = acquire_controlled(root, site, id, variant, &handle, |n, total| {
                if n > stop && n < total.unwrap() {
                    saved = n;
                    handle.suspend();
                }
                true
            })
            .unwrap_err();
            assert_eq!(error, "Download suspended");
            assert!(saved > stop);
        }
        let library = Library::open(root).unwrap();
        assert!(library.list().unwrap().is_empty());
        assert!(checkpoints_dir(library.root()).is_dir());
        drop(library);
        let rows = checkpoints(root).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.bytes, saved);
        assert_eq!(row.key, online::checkpoint_id(site, id, variant));
        let fresh = TransferControl::default();
        let mut done = 0;
        let asset = acquire_controlled(
            root,
            &row.source,
            &row.id,
            &row.variant,
            &fresh,
            |n, total| {
                done = n;
                assert_eq!(total, Some(row.total));
                true
            },
        )
        .unwrap();
        assert_eq!(done, row.total);
        assert_eq!(
            fresh.resumed_bytes(),
            if dependencies == 0 {
                saved
            } else {
                saved - size
            }
        );
        assert_eq!(asset.bytes, size);
        assert_eq!(asset.sha256, hash);
        assert_eq!(asset.source.site, site);
        assert_eq!(asset.source.source_id, id);
        assert_eq!(asset.source.variant, variant);
        assert_eq!(asset.source.evidence, "provider");
        assert_eq!(asset.source.license, "CC0-1.0");
        assert_eq!(asset.dependencies.len(), dependencies);
        assert!(checkpoints(root).unwrap().is_empty());
        let library = Library::open(root).unwrap();
        assert_eq!(library.list().unwrap().len(), 1);
        let verified = library.verify(&asset.id).unwrap();
        assert_eq!(verified.sha256, hash);
        for dep in &verified.dependencies {
            assert_eq!(dep.sha256.len(), 64);
            assert!(dep.bytes > 0);
        }
        let existing = acquire_controlled(
            root,
            site,
            id,
            variant,
            &TransferControl::default(),
            |_, _| panic!("unexpected duplicate transfer"),
        )
        .unwrap();
        assert_eq!(existing.id, verified.id);
        assert_eq!(
            fs::read(unrelated.join("notes.txt")).unwrap(),
            b"user material"
        );
        assert_eq!(
            fs::read_dir(root)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with(".mw-transfer-"))
                .count(),
            1
        );
        eprintln!(
            "{site} restored {saved}/{} bytes, verified {} dependencies, SHA256 {}",
            row.total,
            verified.dependencies.len(),
            verified.sha256
        );
    }
}
