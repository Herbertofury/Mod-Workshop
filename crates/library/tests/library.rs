use mw_library::*;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};
use tempfile::TempDir;

fn fixture() -> TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target")
        .join("mw-library-tests");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}
fn source() -> Source {
    Source {
        title: "Copper lantern".into(),
        creator: "Aster".into(),
        site: "Example".into(),
        source_id: "entry-42".into(),
        url: "https://assets.example.test/listing/42".into(),
        download_url: "https://assets.example.test/get?file=lantern.png".into(),
        license: "CC0-1.0".into(),
        tags: vec!["Outdoor".into(), "Warm Light".into()],
        evidence: "provider".into(),
        variant: "1k".into(),
        version: "1.1".into(),
        extra: json!({"free":true,"data":{"label":"retained"}}),
        ..Default::default()
    }
}
fn image_file(d: &TempDir) -> PathBuf {
    let p = d.path().join("Fixture image.png");
    image::RgbaImage::from_pixel(23, 12, image::Rgba([12, 34, 56, 120]))
        .save(&p)
        .unwrap();
    p
}
fn setup() -> (TempDir, Library, PathBuf) {
    let d = fixture();
    let library = Library::open(d.path().join("Assets")).unwrap();
    let path = image_file(&d);
    (d, library, path)
}
fn archive(path: &Path, items: &[(&str, &[u8])]) {
    let output = fs::File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(output);
    for (name, data) in items {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn distinct_receipts_single_copy_and_portable_edits() {
    let (dir, l, p) = setup();
    let a = l.import(&p, source()).unwrap();
    let same = l.import(&p, source()).unwrap();
    assert_eq!(a, same);
    assert_eq!(a.format, "png");
    assert_eq!(a.category, "Textures");
    assert_eq!(a.technical["width"], 23);
    assert_eq!(a.technical["height"], 12);
    assert_eq!(a.technical["alpha"], true);
    assert_eq!(a.source.filename, "Fixture image.png");
    assert_eq!(
        a.source.download_url,
        "https://assets.example.test/get?file=lantern.png"
    );
    assert!(!a.path.contains('\\'));
    assert!(!Path::new(&a.path).is_absolute());
    assert_eq!(l.preview_path(&a).unwrap(), Some(l.path(&a).unwrap()));
    let b = l
        .import(
            &p,
            Source {
                site: "Site B".into(),
                license: "Unknown".into(),
                ..source()
            },
        )
        .unwrap();
    let c = l
        .import(
            &p,
            Source {
                version: "2".into(),
                ..source()
            },
        )
        .unwrap();
    assert_eq!(l.path(&a).unwrap(), l.path(&b).unwrap());
    assert_ne!(a.id, b.id);
    assert_ne!(a.id, c.id);
    assert_eq!(l.duplicates().unwrap()[&a.sha256].len(), 3);
    assert_eq!(l.similar(&a.id).unwrap().len(), 2);
    assert_eq!(l.list().unwrap().len(), 3);
    let update = Edit {
        notes: Some("Studio only".into()),
        favorite: Some(true),
        rating: Some(4),
        tags: Some(vec![" Fog ".into(), "fog".into()]),
        collections: Some(vec!["Harbor".into(), "Beacon".into()]),
        fields: Some([("season".into(), "winter".into())].into()),
        expected_revision: Some(1),
        ..Default::default()
    };
    let edited = l.update(&a.id, update.clone()).unwrap();
    assert!(l.update(&a.id, update).is_err());
    assert!(
        l.update(
            &a.id,
            Edit {
                rating: Some(6),
                ..Default::default()
            }
        )
        .is_err()
    );
    assert_eq!(edited.tags, ["Fog"]);
    assert_eq!(l.collections().unwrap(), ["Beacon", "Harbor"]);
    assert!(!l.get(&b.id).unwrap().favorite);
    assert_eq!(l.search("favorite:true tag:\"Warm Light\" creator:Aster -site:B size:>10 category:Textures width:>=20 season winter").unwrap(),std::slice::from_ref(&edited));
    assert_eq!(
        l.search("rating:4 tag:Fog collection:beacon").unwrap(),
        std::slice::from_ref(&edited)
    );
    assert!(!l.undo(&a.id).unwrap().favorite);
    let restored = l.redo(&a.id).unwrap();
    assert_eq!(restored.notes, edited.notes);
    l.save_search("Favorites", "favorite:true").unwrap();
    l.save_search("favorites", "favorite:true format:png")
        .unwrap();
    assert_eq!(l.smart_collections().unwrap().len(), 1);
    let old = l.root().to_owned();
    let new = dir.path().join("Relocated Assets");
    drop(l);
    fs::rename(old, &new).unwrap();
    for f in ["index.jsonl", "index.head"] {
        fs::remove_file(new.join(".modworkshop").join(f)).unwrap();
    }
    let reopened = Library::open(&new).unwrap();
    assert_eq!(reopened.rebuild().unwrap(), 3);
    assert_eq!(reopened.verify(&a.id).unwrap(), restored);
    let query = &reopened.smart_collections().unwrap()[0].query;
    assert_eq!(reopened.search(query).unwrap(), [restored]);
    assert_eq!(reopened.get(&c.id).unwrap(), c);
    assert_eq!(reopened.get(&b.id).unwrap(), b);
    assert_eq!(
        fs::read(reopened.path(&a).unwrap()).unwrap(),
        fs::read(p).unwrap()
    );
}

#[test]
fn concurrent_import_edit_reopen_and_cache_corruption() {
    let (_dir, l, p) = setup();
    let input = Arc::new(p);
    let mut handlers = vec![];
    for i in 0..10 {
        let path = input.clone();
        let root = l.root().to_owned();
        handlers.push(thread::spawn(move || {
            let lib = Library::open(root).unwrap();
            lib.import(
                &path,
                Source {
                    site: format!("Site {}", i % 3),
                    ..source()
                },
            )
            .unwrap()
        }));
    }
    let assets: Vec<_> = handlers.into_iter().map(|t| t.join().unwrap()).collect();
    assert!(assets.iter().all(|a| a.path == assets[0].path));
    assert_eq!(l.list().unwrap().len(), 3);
    let other = Library::open(l.root()).unwrap();
    other
        .update(
            &assets[0].id,
            Edit {
                notes: Some("From the other client".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(l.search("other client").unwrap().len(), 1);
    fs::write(
        l.root().join(".modworkshop/index.jsonl"),
        b"interrupted index",
    )
    .unwrap();
    assert_eq!(Library::open(l.root()).unwrap().list().unwrap().len(), 3);
    assert_eq!(l.rebuild().unwrap(), 3);
    let meta = l
        .root()
        .join(".modworkshop/records")
        .join(format!("{}.json", assets[1].id));
    let mut json: Value = serde_json::from_slice(&fs::read(&meta).unwrap()).unwrap();
    json["payload"]["asset"]["source"]["license"] = json!("incorrect");
    fs::write(meta, serde_json::to_vec_pretty(&json).unwrap()).unwrap();
    assert!(l.get(&assets[1].id).is_err());
    assert!(l.rebuild().is_err());
}

#[test]
fn source_safety_integrity_cancellation_restore_and_repair() {
    let (dir, l, p) = setup();
    for bad in [
        "../other.png",
        "J:/photo.png",
        "hi:photos.jpg",
        "NUL.png",
        "COM2.txt",
        "safe./ok.png",
        "unsafe .",
        "a\\b.jpg",
    ] {
        assert!(
            l.import(
                &p,
                Source {
                    filename: bad.into(),
                    ..source()
                }
            )
            .is_err()
        );
    }
    for bad in [
        "file:///private",
        "javascript:void(0)",
        "https://dummy@example.test/",
    ] {
        assert!(
            l.import(
                &p,
                Source {
                    url: bad.into(),
                    ..source()
                }
            )
            .is_err()
        );
    }
    assert!(
        l.import_with_progress(&p, source(), &[], |n| n == 0)
            .is_err()
    );
    assert!(
        l.import(
            &p,
            Source {
                extra: json!({"source_sha256":"not-the-right-digest"}),
                ..source()
            }
        )
        .is_err()
    );
    assert_eq!(l.list().unwrap().len(), 0);
    assert_eq!(
        fs::read_dir(l.root().join(".modworkshop/stage"))
            .unwrap()
            .count(),
        0
    );
    let a=l.import(&p,Source{download_url:"https://assets.example.test/file?X-Amz-Signature=omit-this".into(),
        extra:json!({"session_id":"omit-this","links":[{"api_key":"omit-this","href":"https://example.test/a?token=omit-this"}]}),..source()}).unwrap();
    assert!(!serde_json::to_string(&a).unwrap().contains("omit-this"));
    assert!(l.get("../file").is_err());
    let dest = dir.path().join("restore.png");
    l.restore(&a.id, &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), fs::read(&p).unwrap());
    assert!(l.restore(&a.id, &dest).is_err());
    let path = l.path(&a).unwrap();
    fs::remove_file(&path).unwrap();
    assert!(l.verify(&a.id).is_err());
    l.repair(&a.id, &p).unwrap();
    assert_eq!(l.verify(&a.id).unwrap().id, a.id);
    fs::write(&path, b"damaged").unwrap();
    let corrupt = dir.path().join("failed.png");
    assert!(l.restore(&a.id, &corrupt).is_err());
    assert!(!corrupt.exists());
    assert!(l.verify(&a.id).is_err());
    assert!(l.import(&p, source()).is_err());
    assert!(l.repair(&a.id, &p).is_err());
    assert_eq!(fs::read(path).unwrap(), b"damaged");
    assert_eq!(fs::read(&p).unwrap(), fs::read(&dest).unwrap());
}

#[test]
fn linked_folders_rebind_by_hash_no_copy() {
    let (dir, l, p) = setup();
    let folder = dir.path().join("linked");
    let sub = folder.join("noise");
    fs::create_dir_all(&sub).unwrap();
    let linked = sub.join("background.png");
    fs::copy(&p, &linked).unwrap();
    fs::write(sub.join("skip.exe"), b"do not run").unwrap();
    fs::write(sub.join(".private.txt"), b"hidden").unwrap();
    let report = l.index(&folder).unwrap();
    assert_eq!(
        (report.indexed, report.skipped, report.errors),
        (1, 2, vec![])
    );
    assert_eq!(l.index(&folder).unwrap().indexed, 1);
    let list = l.list().unwrap();
    assert_eq!(list.len(), 1);
    let a = &list[0];
    assert!(a.linked);
    assert_eq!(l.path(a).unwrap(), linked);
    assert!(!l.root().join("Textures").exists());
    let moved = dir.path().join("moved.png");
    fs::rename(&linked, &moved).unwrap();
    assert!(l.verify(&a.id).is_err());
    assert!(l.relink(&a.id, &sub.join(".private.txt")).is_err());
    l.relink(&a.id, &moved).unwrap();
    assert_eq!(l.verify(&a.id).unwrap().id, a.id);
    assert_eq!(l.path(a).unwrap(), moved);
    assert_eq!(fs::read(moved).unwrap(), fs::read(p).unwrap());
}

#[test]
fn checked_exports_publish_only_an_approved_manifest() {
    let (dir, l, p) = setup();
    let public = l.import(&p, source()).unwrap();
    let local = l.import(&p, Source::default()).unwrap();
    let target = dir.path().join("Scoped");
    let ids = [public.id.clone(), public.id.clone()];
    let blocked = l
        .export_checked(&ids, &target, "Scope", false, |preview| {
            assert_eq!(preview.mode, "package");
            assert_eq!(preview.assets.len(), 1);
            assert!(!target.exists());
            Err(std::io::Error::other("Scope rejected"))
        })
        .unwrap_err();
    assert_eq!(blocked.to_string(), "Scope rejected");
    assert!(!target.exists());
    assert!(l.get(&public.id).unwrap().projects.is_empty());
    assert!(
        l.export_checked(&[local.id], &target, "Scope", false, |_| panic!(
            "policy ran before rights review"
        ))
        .is_err()
    );
    let mut verified = None;
    let path = l
        .export_checked(&ids, &target, "Scope", false, |manifest| {
            verified = Some(manifest.clone());
            Ok(())
        })
        .unwrap();
    let published: ProjectManifest = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(verified.as_ref().unwrap(), &published);
    assert_eq!(
        fs::read_to_string(target.join("CREDITS.txt")).unwrap(),
        published.credits()
    );
    assert_eq!(l.get(&public.id).unwrap().projects, ["Scope"]);
}

#[test]
fn changed_linked_bytes_during_review_leave_no_export() {
    let (dir, l, p) = setup();
    let linked = l.link(&p, source()).unwrap();
    let target = dir.path().join("Pending");
    let result = l.export_checked(
        std::slice::from_ref(&linked.id),
        &target,
        "Linked",
        false,
        |manifest| {
            assert_eq!(manifest.assets[0].sha256, linked.sha256);
            fs::write(&p, b"different source")
        },
    );
    assert!(result.is_err());
    assert!(!target.exists());
    assert!(l.get(&linked.id).unwrap().projects.is_empty());
}

#[test]
fn independent_inspection_shares_active_content_and_parse_rules() {
    let (dir, _, p) = setup();
    assert_eq!(inspect_asset_file(&p).unwrap()["width"], 23);
    let unsafe_name = dir.path().join("test.cmd");
    fs::write(&unsafe_name, b"plain fixture").unwrap();
    assert!(inspect_asset_file(&unsafe_name).is_err());
    let disguised = dir.path().join("model.obj");
    fs::write(&disguised, b"MZ not a model").unwrap();
    assert!(inspect_asset_file(&disguised).is_err());
    let invalid = dir.path().join("incomplete.gltf");
    fs::write(&invalid, b"{").unwrap();
    assert!(inspect_asset_file(&invalid).unwrap()["inspection_error"].is_string());
    assert!(inspect_asset_file(dir.path()).is_err());
}

#[test]
fn private_reference_export_rights_and_minimal_credits() {
    let (dir, l, p) = setup();
    let a = l.import(&p, source()).unwrap();
    let unknown = l.import(&p, Source::default()).unwrap();
    let restricted = l
        .import(
            &p,
            Source {
                rights: Rights {
                    redistribution: Some(false),
                    ..Default::default()
                },
                ..source()
            },
        )
        .unwrap();
    let private_view = l.clone().with_mature(true);
    let private = private_view
        .import(
            &p,
            Source {
                mature: true,
                ..source()
            },
        )
        .unwrap();
    assert!(l.get(&private.id).is_err());
    assert!(l.import(&p, private.source.clone()).is_err());
    assert!(l.search("mature:true").unwrap().is_empty());
    assert_eq!(private_view.search("mature:true").unwrap().len(), 1);
    assert!(
        private_view
            .plan_export(std::slice::from_ref(&private.id), "Game")
            .is_err()
    );
    for asset in [&unknown, &restricted, &private] {
        let denied = dir.path().join("denied");
        assert!(
            l.export(&[a.id.clone(), asset.id.clone()], &denied, "Game")
                .is_err()
        );
        assert!(!denied.exists());
    }
    l.update(
        &a.id,
        Edit {
            name: Some("PRIVATE-NAME".into()),
            notes: Some("PRIVATE-NOTE".into()),
            collections: Some(vec!["PRIVATE-SET".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    let project = dir.path().join("references");
    let refs = [a.id.clone(), unknown.id.clone()];
    let preview = l.plan_reference(&refs, "Example").unwrap();
    assert_eq!(preview.mode, "reference");
    assert!(preview.assets.iter().all(|e| e.path.is_none()));
    assert!(!preview.credits().contains("PRIVATE-"));
    assert!(!project.exists());
    assert!(l.get(&a.id).unwrap().projects.is_empty());
    assert!(l.plan_reference(&refs, "Bad/Name").is_err());
    assert!(
        l.plan_reference(std::slice::from_ref(&private.id), "Example")
            .is_err()
    );
    let signed = l.reference(&refs, &project, "Example").unwrap();
    assert!(signed.is_file());
    assert_eq!(
        serde_json::from_slice::<ProjectManifest>(&fs::read(&signed).unwrap()).unwrap(),
        preview
    );
    assert_eq!(
        fs::read_to_string(project.join("CREDITS.txt")).unwrap(),
        preview.credits()
    );
    assert!(!project.join("assets").exists());
    assert_eq!(l.resolve(&signed).unwrap().len(), 2);
    let release = dir.path().join("runtime");
    let manifest = l
        .export(&[a.id.clone(), a.id.clone()], &release, "Example")
        .unwrap();
    let bytes = fs::read_to_string(&manifest).unwrap();
    assert!(
        !bytes.contains("PRIVATE-")
            && !bytes.contains("download_url")
            && !bytes.contains(&unknown.id)
    );
    let item: ProjectManifest = serde_json::from_str(&bytes).unwrap();
    assert_eq!(item.assets.len(), 1);
    assert_eq!(
        fs::read_to_string(release.join("CREDITS.txt")).unwrap(),
        item.credits()
    );
    assert_eq!(item.assets[0].license, "CC0-1.0");
    let path = release.join(item.assets[0].path.as_ref().unwrap());
    assert_eq!(fs::read(path).unwrap(), fs::read(&p).unwrap());
    assert_eq!(l.get(&a.id).unwrap().projects, ["Example"]);
    assert!(
        fs::read_to_string(release.join("CREDITS.txt"))
            .unwrap()
            .contains("Aster")
    );
    assert!(l.export(&[a.id], &release, "Example").is_err());
    assert_eq!(l.resolve(&manifest).unwrap().len(), 1);
}

#[test]
fn safe_zip_inventory_preview_and_explicit_extraction() {
    let (dir, l, p) = setup();
    let png = fs::read(&p).unwrap();
    let zip = dir.path().join("material.zip");
    archive(
        &zip,
        &[
            ("Material/Color.png", &png),
            ("Material/Normal.png", &png),
            ("Material/LICENSE.txt", b"Test data"),
        ],
    );
    let a = l.import(&zip, source()).unwrap();
    assert_eq!(a.category, "Asset Packs");
    assert_eq!(a.technical["files"], 3);
    assert_eq!(a.technical["preview"], "Material/Color.png");
    assert_eq!(
        a.technical["members"][0]["sha256"],
        a.technical["members"][1]["sha256"]
    );
    assert_eq!(
        fs::read(l.path(&a).unwrap()).unwrap(),
        fs::read(&zip).unwrap()
    );
    let preview = l.preview_path(&a).unwrap().unwrap();
    assert!(preview.starts_with(l.root().join(".modworkshop/previews")));
    assert!(image::open(&preview).is_ok());
    assert_eq!(l.preview_path(&a).unwrap(), Some(preview));
    let destination = dir.path().join("unpacked");
    l.extract(&a.id, &destination).unwrap();
    assert_eq!(
        fs::read(destination.join("Material/Color.png")).unwrap(),
        png
    );
    assert_eq!(
        fs::read(destination.join("Material/LICENSE.txt")).unwrap(),
        b"Test data"
    );
    assert!(l.extract(&a.id, &destination).is_err());
    assert!(l.extract(&a.id, &l.root().join("accidental")).is_err());
}

#[test]
fn unsafe_members_no_partial_assets_or_escape() {
    let (dir, l, _) = setup();
    let p = dir.path().join("rejected.zip");
    for name in [
        "../file.txt",
        "..\\file.txt",
        "/file.txt",
        "C:/file.txt",
        "data.dll",
        "evil.js",
        "nested.zip",
        "auth.py",
        "other.cmd",
        "x.y:z",
        "CON.png",
        "folder./file",
        "file.prefab ",
        "a//b",
        "folder/./bad.txt",
    ] {
        archive(&p, &[(name, b"not executed")]);
        assert!(
            l.import(&p, source()).is_err(),
            "{name:?} should require manual review"
        );
    }
    for entries in [
        [
            ("Tile/a.png", b"A".as_slice()),
            ("tile/A.png", b"B".as_slice()),
        ],
        [("one", b"A"), ("one/two", b"B")],
        [("one/two", b"A"), ("one", b"B")],
        [("a.png", b"MZhidden"), ("b.png", b"normal payload")],
        [("a.png", b"PK\x03\x04hidden"), ("b.png", b"nested archive")],
    ] {
        archive(&p, &entries);
        assert!(l.import(&p, source()).is_err());
    }
    archive(&p, &[("first.txt", b"one"), ("other.txt", b"two")]);
    let mut bytes = fs::read(&p).unwrap();
    for i in 0..bytes.len() - 9 {
        if &bytes[i..i + 9] == b"other.txt" {
            bytes[i..i + 9].copy_from_slice(b"first.txt");
        }
    }
    fs::write(&p, bytes).unwrap();
    assert!(
        l.import(&p, source()).is_err(),
        "central directory duplicate name collapsed by ZIP reader"
    );
    let zeros = vec![0; 2 << 20];
    archive(&p, &[("compressed.txt", &zeros)]);
    assert!(l.import(&p, source()).is_err());
    assert!(l.list().unwrap().is_empty());
    assert!(!dir.path().join("file.txt").exists());
    assert!(!l.root().join("Asset Packs").exists());
}

#[test]
fn related_files_glb_and_project_relocation() {
    let (dir, l, p) = setup();
    let folder = dir.path().join("assets-src");
    fs::create_dir_all(folder.join("textures")).unwrap();
    fs::create_dir_all(folder.join("mesh")).unwrap();
    let json = json!({"asset":{"version":"2.0"},"buffers":[{"uri":"mesh/cube.bin"}],
        "images":[{"uri":"textures/diffuse.png"}],"materials":[{}],
        "accessors":[{"count":4,"min":[-1,-1,-1],"max":[1,1,1]},{"count":6},{"count":3,"max":[1.25]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1,"targets":[{}]}]}],
        "skins":[{"joints":[1,2]}],"animations":[{"name":"Turn","samplers":[{"input":2}]}]});
    let main = folder.join("cube.gltf");
    fs::write(&main, serde_json::to_vec(&json).unwrap()).unwrap();
    let standalone = inspect_asset_file(&main).unwrap();
    assert_eq!(
        standalone["dependencies"],
        json!(["mesh/cube.bin", "textures/diffuse.png"])
    );
    let tex = folder.join("textures/diffuse.png");
    let bin = folder.join("mesh/cube.bin");
    fs::copy(&p, &tex).unwrap();
    fs::write(&bin, b"mesh geometry for fixture").unwrap();
    assert!(l.import(&main, source()).is_err());
    let solo = l
        .import(
            &main,
            Source {
                evidence: "user-provided".into(),
                ..source()
            },
        )
        .unwrap();
    assert!(l.plan_export(&[solo.id], "Missing").is_err());
    let a = l
        .import_bundle(&main, source(), &[tex.clone(), bin.clone()])
        .unwrap();
    let b = l
        .import_bundle(&main, source(), &[bin.clone(), tex.clone()])
        .unwrap();
    assert_eq!(a, b);
    assert_eq!(a.technical["vertices"], 4);
    assert_eq!(a.technical["triangles"], 2);
    assert_eq!(a.technical["bones"], 2);
    assert_eq!(a.technical["morph_targets"], 1);
    assert_eq!(a.technical["clips"][0]["end_seconds"], 1.25);
    assert_eq!(a.dependencies.len(), 2);
    assert_eq!(a.dependencies[0].path, "mesh/cube.bin");
    assert!(
        l.import_bundle(&main, source(), std::slice::from_ref(&p))
            .is_err()
    );
    assert!(
        l.import_bundle(&main, source(), &[tex.clone(), tex.clone()])
            .is_err()
    );
    let dest = dir.path().join("Runtime");
    let manifest = l
        .export(std::slice::from_ref(&a.id), &dest, "Harbor")
        .unwrap();
    let project: ProjectManifest = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    let runtime = dest.join(project.assets[0].path.as_ref().unwrap());
    assert_eq!(
        fs::read(runtime.parent().unwrap().join("textures/diffuse.png")).unwrap(),
        fs::read(&p).unwrap()
    );
    assert_eq!(
        fs::read(runtime.parent().unwrap().join("mesh/cube.bin")).unwrap(),
        fs::read(&bin).unwrap()
    );
    let managed = l.path(&a).unwrap();
    let removed = managed.parent().unwrap().join("mesh/cube.bin");
    fs::remove_file(&removed).unwrap();
    assert!(l.verify(&a.id).is_err());
    l.repair(&a.id, &main).unwrap();
    assert_eq!(fs::read(&removed).unwrap(), fs::read(&bin).unwrap());
    let mut gltf = serde_json::to_vec(&json).unwrap();
    while !gltf.len().is_multiple_of(4) {
        gltf.push(32);
    }
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend((20 + gltf.len() as u32).to_le_bytes());
    glb.extend((gltf.len() as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(gltf);
    let file = folder.join("cube.glb");
    fs::write(&file, glb).unwrap();
    assert!(l.import(&file, source()).is_err());
    assert_eq!(
        l.import(&file, Source::default()).unwrap().technical,
        a.technical
    );
}

#[test]
fn legacy_vault_identity_and_immutable_derivative_lineage() {
    let (dir, l, p) = setup();
    let vault_root = dir.path().join("legacy");
    let vault = workshop_core::vault::Vault::open(&vault_root).unwrap();
    let old = vault
        .import(
            &p,
            "https://assets.example.test/listing/42".into(),
            "CC0-1.0".into(),
        )
        .unwrap();
    let linked = l.link_vault(&vault_root, &old.id).unwrap();
    let original = l.import(&p, source()).unwrap();
    assert_eq!(linked.original_receipt().unwrap(), old);
    assert_eq!(original.original_receipt().unwrap(), old);
    let out = dir.path().join("converted.png");
    image::open(&p).unwrap().thumbnail(4, 4).save(&out).unwrap();
    let record = Derivative {
        original_id: original.id.clone(),
        original_sha256: original.sha256.clone(),
        target: "Standalone Game".into(),
        target_version: "1.0".into(),
        recipe: "image-0.25 thumbnail(4,4)".into(),
        quality_changes: "Reduced resolution".into(),
    };
    let a = l.attach_derivative(&out, record.clone()).unwrap();
    let b = l
        .attach_derivative(
            &out,
            Derivative {
                target: "Other".into(),
                ..record.clone()
            },
        )
        .unwrap();
    assert_eq!(l.verify(&a.id).unwrap(), a);
    assert_eq!(l.verify(&b.id).unwrap(), b);
    assert_ne!(a.id, b.id);
    assert_eq!(a.path, b.path);
    assert_ne!(a.path, original.path);
    assert!(a.original_receipt().is_err());
    assert!(
        l.attach_derivative(
            &out,
            Derivative {
                original_id: a.id,
                original_sha256: a.sha256,
                ..record
            }
        )
        .is_err()
    );
    assert_eq!(l.verify(&original.id).unwrap(), original);
    assert_eq!(vault.verify_original(&old.id).unwrap(), old.record);
}

#[test]
fn inspect_wave_and_mesh_with_corrupt_data_safe_fallback() {
    let (dir, l, _) = setup();
    let p = dir.path().join("test.wav");
    let mut data = b"RIFF".to_vec();
    data.extend(16036u32.to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(16u32.to_le_bytes());
    data.extend(1u16.to_le_bytes());
    data.extend(1u16.to_le_bytes());
    data.extend(8000u32.to_le_bytes());
    data.extend(16000u32.to_le_bytes());
    data.extend(2u16.to_le_bytes());
    data.extend(16u16.to_le_bytes());
    data.extend(b"data");
    data.extend(16000u32.to_le_bytes());
    data.extend([0; 16000]);
    fs::write(&p, data).unwrap();
    let wave = l.import(&p, Source::default()).unwrap();
    assert_eq!(wave.technical["channels"], 1);
    assert_eq!(wave.technical["duration_ms"], 1000);
    assert_eq!(wave.technical["sample_rate"], 8000);
    let obj = dir.path().join("panel.obj");
    fs::write(
        &obj,
        b"mtllib panel.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n",
    )
    .unwrap();
    let a = l.import(&obj, Source::default()).unwrap();
    assert_eq!(inspect_asset_file(&obj).unwrap(), a.technical);
    assert_eq!(a.technical["triangles"], 2);
    assert_eq!(a.technical["vertices"], 4);
    assert_eq!(a.technical["dependencies"][0], "panel.mtl");
    let p = dir.path().join("corrupt.glb");
    fs::write(&p, b"bad").unwrap();
    let invalid = l.import(&p, Source::default()).unwrap();
    assert!(invalid.technical["inspection_error"].is_string());
    assert!(l.plan_export(&[invalid.id], "Test").is_err());
}

#[test]
fn editor_documents_allow_only_recognized_container_exceptions() {
    let (dir, lib, image) = setup();
    let png = fs::read(image).unwrap();
    let key = "a".repeat(64);
    let tile = format!("tiles/{key}.zst");
    let data=json!({"format_version":1,"generator":"photocraft-format 0.24.6","document":{
        "size":{"width":23,"height":12},"resolution_dpi":72,"mode":"Rgb","depth":"U8",
        "layers":[{"id":1,"visible":true,"content":{"kind":"raster","surface":{"tiles":[{"hash":key}]}}}]},
        "thumbnail":"thumb.png"}).to_string();
    let path = dir.path().join("art.pcraft");
    archive(
        &path,
        &[
            ("manifest.json", data.as_bytes()),
            ("thumb.png", &png),
            (&tile, b"\x28\xb5\x2f\xfdopaque"),
        ],
    );
    let a = lib.import(&path, Source::default()).unwrap();
    assert_eq!(a.technical["document"], "PhotoCraft");
    assert_eq!(a.technical["layers"], 1);
    assert_eq!(a.technical["referenced_tiles"], 1);
    assert!(lib.preview_path(&a).unwrap().unwrap().is_file());
    assert!(lib.extract(&a.id, &dir.path().join("out")).is_err());
    let copy = dir.path().join("unsafe.zip");
    fs::copy(&path, &copy).unwrap();
    assert!(lib.import(&copy, Source::default()).is_err());
    archive(
        &path,
        &[("manifest.json", data.as_bytes()), ("thumb.png", &png)],
    );
    assert!(lib.import(&path, Source::default()).is_err());
    archive(
        &path,
        &[
            ("manifest.json", data.as_bytes()),
            ("thumb.png", &png),
            (&tile, b"\x28\xb5\x2f\xfd"),
            ("run.cmd", b"example"),
        ],
    );
    assert!(lib.import(&path, Source::default()).is_err());
    archive(
        &path,
        &[
            ("manifest.json", data.as_bytes()),
            ("thumb.png", &png),
            (&tile, b"not zstd"),
        ],
    );
    assert!(lib.import(&path, Source::default()).is_err());
    let project = dir.path().join("brush.tcraft");
    let meta=json!({"format_version":3,"mesh":"mesh.obj","normal_format":"OpenGl",
       "texture_sets":[{"resolution":256,"channels":[["BaseColor","Srgb8"]]}],"layers":{"5":{"id":5,"visible":true}}}).to_string();
    let mesh = b"v 0 0 0\nv 1 0 0\nv 0 0 1\nf 1 2 3\n";
    archive(
        &project,
        &[("project.json", meta.as_bytes()), ("mesh.obj", mesh)],
    );
    let model = lib.import(&project, Source::default()).unwrap();
    assert_eq!(model.technical["document"], "TextureCraft");
    assert_eq!(model.technical["texture_resolutions"], json!([256]));
    assert_eq!(
        fs::read(lib.embedded_mesh(&model).unwrap().unwrap()).unwrap(),
        mesh
    );
    archive(
        &project,
        &[("project.json", meta.as_bytes()), ("other.obj", mesh)],
    );
    assert!(lib.import(&project, Source::default()).is_err());
    archive(&project, &[("project.json", b"{}"), ("mesh.obj", mesh)]);
    assert!(lib.import(&project, Source::default()).is_err());
}

#[test]
#[ignore = "requires actual authorized PhotoCraft and TextureCraft sample paths in MW_DOCUMENT_SAMPLES"]
fn actual_editor_projects_and_previews() {
    let dir = fixture();
    let lib = Library::open(dir.path().join("Library")).unwrap();
    let root = PathBuf::from(std::env::var_os("MW_DOCUMENT_SAMPLES").unwrap());
    let image = lib
        .import(&root.join("forest.pcraft"), Source::default())
        .unwrap();
    assert_eq!(image.technical["width"], 1024);
    let png = lib.preview_path(&image).unwrap().unwrap();
    let model = lib
        .import(&root.join("kelp.tcraft"), Source::default())
        .unwrap();
    let mesh = lib.embedded_mesh(&model).unwrap().unwrap();
    assert_eq!(mesh.extension().unwrap(), "glb");
    eprintln!(
        "PhotoCraft layers={} tiles={} preview={:?}. TextureCraft sets={} resolution={} embedded GLB bytes={}.",
        image.technical["layers"],
        image.technical["referenced_tiles"],
        image::image_dimensions(png).unwrap(),
        model.technical["texture_sets"],
        model.technical["texture_resolutions"],
        fs::metadata(mesh).unwrap().len()
    );
}
