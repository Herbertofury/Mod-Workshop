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

#[test]
#[ignore = "checks small public offers through the shared acquisition and reuse service"]
fn verified_mirrored_offers() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let stage = tempfile::tempdir_in(target).unwrap();
    let root = stage.path();
    for (site, id, variant, creator, total) in [
        (
            "oga-kenney",
            "models--cube-pets--af2594bd1d5664d1",
            "glb",
            "Kenney",
            73_737,
        ),
        (
            "oga-kenney",
            "models--cube-pets--af2594bd1d5664d1",
            "fbx",
            "Kenney",
            157_753,
        ),
        (
            "oga-kenney",
            "models--cube-pets--af2594bd1d5664d1",
            "obj",
            "Kenney",
            36_678,
        ),
        (
            "oga-kenney",
            "cues--85-short-music-jingles--20243cf45c656b84",
            "ogg",
            "Kenney",
            8_650,
        ),
        (
            "oga-quaternius",
            "blend--animated-fish--4c5128571357785d",
            "blend",
            "Quaternius",
            539_900,
        ),
        ("freesound-loops", "150088", "wav", "Vicces1212", 302_286),
        (
            "oga-quaternius",
            "blend--animated-fish--4c5128571357785d",
            "fbx",
            "Quaternius",
            130_796,
        ),
        (
            "oga-quaternius",
            "blend--animated-fish--4c5128571357785d",
            "obj",
            "Quaternius",
            20_702,
        ),
        ("kitpile", "pixel-oak-tree-1", "png", "Kitpile", 2_436),
        ("kitpile", "mage-19", "glb", "Kay Lousberg", 981_252),
        (
            "godot-library",
            "godot-2129--mage",
            "glb",
            "Kay Lousberg",
            3_589_240,
        ),
        (
            "godot-library",
            "godot-2566--skeleton-mage",
            "glb",
            "Kay Lousberg",
            4_761_048,
        ),
    ] {
        let mut transferred = 0;
        let asset = acquire_controlled(
            root,
            site,
            id,
            variant,
            &TransferControl::default(),
            |n, planned| {
                assert_eq!(planned, Some(total));
                transferred = n;
                true
            },
        )
        .unwrap_or_else(|msg| panic!("{site} {id} {msg}"));
        assert_eq!(transferred, total);
        let library = Library::open(root).unwrap();
        let verified = library.verify(&asset.id).unwrap();
        assert_eq!(verified.source.creator, creator);
        assert_eq!(verified.source.site, site);
        assert_eq!(verified.source.source_id, id);
        assert_eq!(verified.source.variant, variant);
        assert_eq!(verified.source.license, "CC0-1.0");
        assert_eq!(verified.source.evidence, "provider");
        let metadata = &verified.source.extra["metadata"];
        if site == "kitpile" {
            assert!(metadata["sha256"].is_null());
            assert_eq!(
                metadata["delivery"]["sha256_prefix"],
                &verified.sha256[..12]
            );
            assert_eq!(metadata["ai_generated"], variant == "png");
            assert_eq!(verified.source.extra["source_sha256"], verified.sha256);
            assert!(metadata["attribution"].as_str().unwrap().contains(creator));
        } else {
            assert_eq!(metadata["sha256"], verified.sha256);
        }
        if site.starts_with("oga-") {
            assert_eq!(metadata["original_provider"], "OpenGameArt");
            assert!(
                metadata["original_url"]
                    .as_str()
                    .unwrap()
                    .starts_with("https://opengameart.org/content/")
            );
            assert_eq!(verified.source.version.len(), 40);
        }
        match variant {
            "png" => assert_eq!(verified.source.version.len(), 12),
            "obj" | "fbx" if site == "oga-kenney" => {
                assert_eq!(
                    verified.dependencies.len(),
                    if variant == "obj" { 2 } else { 1 }
                );
                let palette = verified
                    .dependencies
                    .iter()
                    .find(|dep| dep.bytes == 11_017)
                    .unwrap();
                assert_eq!(
                    metadata["dependency_sha256"]["Textures/colormap.png"],
                    palette.sha256
                );
                assert!(
                    metadata["dependency_members"]["Textures/colormap.png"]
                        .as_str()
                        .unwrap()
                        .contains(&variant.to_ascii_uppercase())
                );
                assert!(verified.technical["triangles"].as_u64().unwrap() > 0);
                if variant == "obj" {
                    assert!(verified.dependencies.iter().any(|dep| dep.bytes == 98));
                }
            }
            "glb" if site == "godot-library" => {
                assert!(verified.dependencies.is_empty());
                assert_eq!(verified.source.version.len(), 40);
                for key in [
                    "animations",
                    "bones",
                    "meshes",
                    "materials",
                    "textures",
                    "triangles",
                    "vertices",
                ] {
                    assert_eq!(
                        verified.technical[key], metadata["stats"][key],
                        "{id} {key}"
                    );
                }
            }
            "glb" if site == "kitpile" => {
                assert_eq!(metadata["clip_count"], 25);
                assert!(verified.dependencies.is_empty());
            }
            "glb" => {
                assert_eq!(verified.dependencies.len(), 1);
                assert_eq!(
                    metadata["dependency_sha256"]["Textures/colormap.png"],
                    verified.dependencies[0].sha256
                );
            }
            "blend" => assert_eq!(verified.technical["thumbnail"]["width"], 128),
            "fbx" => {
                assert!(verified.technical["animations"].as_u64().unwrap() > 0);
                assert!(verified.technical["triangles"].as_u64().unwrap() > 0);
                assert_eq!(metadata["original_filename"], "Dolphin.fbx");
            }
            "obj" => {
                assert_eq!(verified.dependencies.len(), 1);
                assert_eq!(verified.dependencies[0].bytes, 411);
                assert_eq!(
                    metadata["dependency_sha256"]["Dolphin.mtl"],
                    verified.dependencies[0].sha256
                );
                assert!(verified.technical["triangles"].as_u64().unwrap() > 0);
            }
            "wav" => assert_eq!(metadata["rating_count"], 53),
            "ogg" => assert!(verified.source.filename.ends_with(".ogg")),
            _ => unreachable!(),
        }
        assert!(checkpoints(root).unwrap().is_empty());
        let reused = acquire_controlled(
            root,
            site,
            id,
            variant,
            &TransferControl::default(),
            |_, _| panic!("unexpected duplicate"),
        )
        .unwrap();
        assert_eq!(verified.id, reused.id);
        eprintln!(
            "{site} {id} {variant} verified and reused {total} bytes, SHA-256 {}",
            verified.sha256
        );
    }
    assert_eq!(Library::open(root).unwrap().list().unwrap().len(), 12);
}
