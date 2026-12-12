//! All receipts and media here are generated locally. No real project is read.
use mw_sdk::{
    broker::{Scope, execute},
    library::{Edit, Library, Source},
    projects,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn source() -> Source {
    let mut s = Source {
        site: "polyhaven".into(),
        source_id: "synthetic".into(),
        creator: "Fixture Studio".into(),
        url: "https://polyhaven.com/a/synthetic".into(),
        license_url: "https://polyhaven.com/license".into(),
        download_url: "https://example.invalid/delivery/PRIVATE-PAYLOAD".into(),
        preview_url: "https://example.invalid/PRIVATE-PREVIEW".into(),
        license: "CC0-1.0".into(),
        extra: json!({"internal":"PRIVATE-EXTRA"}),
        ..Source::default()
    };
    s.rights.credit = format!("Synthetic sample · {}", s.url);
    s.rights.attribution = Some(true);
    s
}
fn fixture(root: &Path) -> (Library, String) {
    let lib = Library::open(root.join("library")).unwrap();
    let main = root.join("sample.gltf");
    fs::write(
        &main,
        serde_json::to_vec(&json!({
            "asset":{"version":"2.0"},"buffers":[{"uri":"vertices.bin","byteLength":12}],
            "images":[{"uri":"texture.png"}]
        }))
        .unwrap(),
    )
    .unwrap();
    let mesh = root.join("vertices.bin");
    fs::write(&mesh, [0; 12]).unwrap();
    let sprite = root.join("texture.png");
    image::RgbaImage::new(8, 8).save(&sprite).unwrap();
    let item = lib.import_bundle(&main, source(), &[mesh, sprite]).unwrap();
    lib.update(
        &item.id,
        Edit {
            notes: Some("PRIVATE-NOTES".into()),
            name: Some("PRIVATE-RENAME".into()),
            projects: Some(vec!["PRIVATE-PROJECT".into()]),
            collections: Some(vec!["PRIVATE-LIST".into()]),
            fields: Some([("scratch".into(), "PRIVATE-FIELD".into())].into()),
            ..Edit::default()
        },
    )
    .unwrap();
    (lib, item.id)
}

#[test]
fn two_consumers_use_the_same_verified_master_and_auto_credits() {
    let root = tempfile::tempdir().unwrap();
    let (l, id) = fixture(root.path());
    let ids = vec![id.clone(), id.clone()];
    let first = l.path(&l.verify(&id).unwrap()).unwrap();
    let outputs = root.path().join("approved");
    for project in ["Harbor", "Observatory"] {
        let destination = outputs.join(project);
        let plan = projects::review(&l, project, &ids).unwrap();
        assert!(plan.reference_ready && plan.package_ready);
        assert_eq!(
            (plan.asset_count, plan.distinct_masters, plan.file_count),
            (1, 1, 3)
        );
        assert_eq!(plan.items[0].required_dependencies, 2);
        let pin = plan.reference_sha256.unwrap();
        assert!(
            projects::publish(&l, &ids, &destination, project, true, Some(&"0".repeat(64)))
                .is_err()
        );
        assert!(!destination.exists());
        let p = projects::publish(&l, &ids, &destination, project, true, Some(&pin)).unwrap();
        assert_eq!(p.manifest_sha256, pin);
        assert_eq!(
            l.resolve(&p.manifest).unwrap(),
            std::slice::from_ref(&first)
        );
        assert!(!destination.join("assets").exists());
        let checked = projects::check(Some(&l), &destination, Some(&pin)).unwrap();
        assert!(checked.matched_library && checked.matched_expected);
        assert_eq!((checked.files_checked, checked.payload_bytes), (0, 0));
        assert!(projects::check(None, &destination, None).is_err());
        let credits = projects::credits(&l, &ids).unwrap();
        assert!(
            credits.credits.contains("Fixture Studio")
                && credits
                    .credits
                    .contains("https://polyhaven.com/a/synthetic")
        );
        assert_eq!(credits.credits_sha256, p.credits_sha256);
        assert_eq!(
            fs::read_to_string(destination.join("CREDITS.txt")).unwrap(),
            credits.credits
        );
        assert!(!credits.credits.contains("PRIVATE-"));
        assert!(!fs::read_to_string(p.manifest).unwrap().contains("PRIVATE-"));
    }
    assert_eq!(l.list().unwrap().len(), 1);
    let usage = projects::usage(&l, &id, None).unwrap();
    assert_eq!(usage.recorded_count, 3);
    assert!(usage.verified.is_empty());
    let usage = projects::usage(&l, &id, Some(&outputs)).unwrap();
    assert_eq!(usage.verified.len(), 2);
    assert!(!serde_json::to_string(&usage).unwrap().contains("PRIVATE-"));
    fs::write(outputs.join("Harbor/CREDITS.txt"), "edited").unwrap();
    assert_eq!(
        projects::usage(&l, &id, Some(&outputs))
            .unwrap()
            .verified
            .len(),
        1
    );
}

#[test]
fn package_survives_without_library_and_fails_on_missing_or_extra_material() {
    let d = tempfile::tempdir().unwrap();
    let (lib, id) = fixture(d.path());
    let ids = vec![id.clone()];
    let plan = projects::review(&lib, "Package", &ids).unwrap();
    let dest = d.path().join("Package");
    let stamp = plan.package_sha256.unwrap();
    let p = projects::publish(&lib, &ids, &dest, "Package", false, Some(&stamp)).unwrap();
    assert!(
        !fs::read_to_string(&p.manifest)
            .unwrap()
            .contains("PRIVATE-")
    );
    assert!(
        projects::check(Some(&lib), &dest, Some(&stamp))
            .unwrap()
            .matched_library
    );
    let portable = projects::check(None, &dest, Some(&stamp)).unwrap();
    assert!(!portable.matched_library && portable.matched_expected);
    assert_eq!(portable.files_checked, 3);
    assert_eq!(portable.payload_bytes, plan.payload_bytes);
    assert!(projects::check(None, &dest, Some(&"f".repeat(64))).is_err());
    let master = lib.path(&lib.verify(&id).unwrap()).unwrap();
    fs::write(master, "removed original").unwrap();
    assert!(projects::check(Some(&lib), &dest, None).is_err());
    projects::check(None, &dest, Some(&stamp)).unwrap();
    let bin = dest.join(format!("assets/{id}/vertices.bin"));
    fs::write(&bin, [1; 12]).unwrap();
    assert!(projects::check(None, &dest, None).is_err());
    fs::write(&bin, [0; 12]).unwrap();
    let moved = d.path().join("moved.bin");
    fs::rename(&bin, &moved).unwrap();
    assert!(projects::check(None, &dest, None).is_err());
    fs::rename(&moved, &bin).unwrap();
    projects::check(None, &dest, None).unwrap();
    fs::write(dest.join("unexpected.txt"), "extra").unwrap();
    assert!(projects::check(None, &dest, None).is_err());
}

#[test]
fn package_manifest_rejects_unsafe_shapes_and_unrecognized_keys() {
    let d = tempfile::tempdir().unwrap();
    let (lib, id) = fixture(d.path());
    let dest = d.path().join("Test");
    let p = projects::publish(&lib, &[id], &dest, "Test", false, None).unwrap();
    let original: Value = serde_json::from_slice(&fs::read(&p.manifest).unwrap()).unwrap();
    for (key, value) in [
        ("path", "../outside"),
        ("filename", "bad:alias"),
        ("url", "https://127.0.0.1/personal"),
        ("credit", "https://example.invalid/session"),
        ("notes", "PRIVATE"),
        ("license_url", "https://polyhaven.com/a/private?access=1"),
    ] {
        let mut doc = original.clone();
        doc["assets"][0][key] = json!(value);
        fs::write(&p.manifest, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(projects::check(None, &dest, None).is_err(), "{key}");
    }
    let mut doc = original.clone();
    doc["assets"][0]["dependencies"][0]["path"] = json!("a/../../out.png");
    fs::write(p.manifest, serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(projects::check(None, &dest, None).is_err());
}

#[test]
fn project_review_separates_unlicensed_references_and_missing_dependencies() {
    let d = tempfile::tempdir().unwrap();
    let (lib, _) = fixture(d.path());
    let solo = lib
        .import(&d.path().join("sample.gltf"), Source::default())
        .unwrap();
    let plan = projects::review(&lib, "Test", std::slice::from_ref(&solo.id)).unwrap();
    assert_eq!(plan.items[0].missing_dependencies, 2);
    assert!(!plan.reference_ready && !plan.package_ready);
    assert!(
        projects::publish(
            &lib,
            &[solo.id],
            &d.path().join("broken"),
            "Test",
            true,
            None
        )
        .is_err()
    );
    let unknown = lib
        .import(&d.path().join("texture.png"), Source::default())
        .unwrap();
    let plan = projects::review(&lib, "Private", std::slice::from_ref(&unknown.id)).unwrap();
    assert!(plan.reference_ready && !plan.package_ready);
    assert!(
        projects::publish(
            &lib,
            std::slice::from_ref(&unknown.id),
            &d.path().join("forbidden"),
            "Private",
            false,
            None
        )
        .is_err()
    );
    projects::publish(
        &lib,
        &[unknown.id],
        &d.path().join("Private"),
        "Private",
        true,
        None,
    )
    .unwrap();
    let obj = d.path().join("shape.obj");
    let mtl = d.path().join("shape.mtl");
    fs::write(
        &obj,
        "mtllib shape.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
    )
    .unwrap();
    fs::write(&mtl, "newmtl Base\nmap_Kd texture.png\n").unwrap();
    let missing = lib
        .import_bundle(&obj, source(), std::slice::from_ref(&mtl))
        .unwrap();
    assert!(
        !projects::review(&lib, "Shape", &[missing.id])
            .unwrap()
            .package_ready
    );
    let full = lib
        .import_bundle(&obj, source(), &[mtl, d.path().join("texture.png")])
        .unwrap();
    let path = d.path().join("shape");
    projects::publish(&lib, &[full.id], &path, "Shape", false, None).unwrap();
    assert_eq!(projects::check(None, &path, None).unwrap().files_checked, 3);
}

#[test]
fn outgoing_agent_views_and_project_writes_exclude_private_metadata() {
    let d = tempfile::tempdir().unwrap();
    let (lib, id) = fixture(d.path());
    let item = lib.get(&id).unwrap();
    let mut private = source();
    private.url = "https://example.invalid/account/PRIVATE-MARKER".into();
    private.rights.credit = "PRIVATE-CREDIT https://example.invalid/private".into();
    let second = lib.import(&d.path().join("texture.png"), private).unwrap();
    let scope = Scope {
        export: Some(d.path().to_owned()),
        ..Default::default()
    };
    for (name, args) in [
        ("inspect", json!({"id":id})),
        ("verify", json!({"id":id})),
        ("search", json!({})),
        ("compare", json!({"ids":[id,second.id]})),
        ("similar", json!({"id":id})),
        ("semantic_search", json!({"query":"sample"})),
        ("related_assets", json!({"id":id})),
        (
            "project_review",
            json!({"project":"Test","ids":[id,second.id]}),
        ),
        ("project_usage", json!({"id":id})),
    ] {
        let result = execute(lib.root(), &scope, name, args).unwrap();
        assert!(!result.to_string().contains("PRIVATE-"), "{name}");
        if name == "inspect" {
            assert!(result["local_path"].is_string());
            assert_eq!(result["asset"]["id"], id);
        }
    }
    assert!(lib.get(&id).unwrap() == item);
    for name in ["reference", "export", "project_credits"] {
        let args = if name == "project_credits" {
            json!({"ids":[second.id]})
        } else {
            json!({"project":"Test","ids":[second.id]})
        };
        let err = execute(lib.root(), &scope, name, args).unwrap_err();
        assert!(!err.contains("PRIVATE-"));
        assert!(!d.path().join("Test").exists());
    }
}

#[test]
fn public_release_credits_use_exact_pinned_listing_and_license_paths() {
    let d = tempfile::tempdir().unwrap();
    let (lib, _) = fixture(d.path());
    for (site, base, path, proof) in [
        (
            "github-icons",
            "https://github.com/mapbox/maki/blob/28e2a3602e4bde033a1dd388e86e9c117b425e34",
            "icons/aerialway.svg",
            "LICENSE.txt",
        ),
        (
            "superpowers",
            "https://github.com/sparklinlabs/superpowers-asset-packs/blob/e8674a03ab4456802f71f848c4df79eccca23f7a",
            "backgrounds/backgrounds/1.png",
            "LICENSE.txt",
        ),
        (
            "kaykit",
            "https://github.com/KayKit-Game-Assets/KayKit-Dungeon-Remastered-1.0/blob/b0ca9bd96a8072ab36a3a5464f00ed1e06a16d07",
            "addons/kaykit_dungeon_remastered/Assets/gltf/banner_blue.gltf.glb",
            "addons/kaykit_dungeon_remastered/Assets/LICENSE.txt",
        ),
    ] {
        let mut src = source();
        src.site = site.into();
        src.url = format!("{base}/{path}");
        src.license_url = format!("{base}/{proof}");
        src.rights.credit = format!("Generated test · {} · {}", src.url, src.license_url);
        let path = d.path().join("texture.png");
        let item = lib.import(&path, src.clone()).unwrap();
        let credits = projects::credits(&lib, &[item.id]).unwrap();
        assert!(credits.credits.contains(&src.url) && credits.credits.contains(&src.license_url));
        src.license_url = format!("{base}/unrelated/LICENSE.txt");
        src.rights.credit.clear();
        src.source_id.push_str("-unrelated");
        let item = lib.import(&path, src).unwrap();
        assert!(projects::credits(&lib, &[item.id]).is_err());
    }
}

#[test]
fn nested_text_layers_require_only_their_selected_files() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let (lib, _) = fixture(root);
    fs::create_dir(root.join("layers")).unwrap();
    let main = root.join("assembly.usda");
    fs::write(&main, "#usda 1.0\n(\nsubLayers = [@layers/mesh.usda@]\n)\n").unwrap();
    fs::write(
        root.join("layers/mesh.usda"),
        "#usda 1.0\ndef Mesh \"Panel\" {\n asset texture = @map.png@\n}\n",
    )
    .unwrap();
    image::RgbaImage::new(4, 4)
        .save(root.join("layers/map.png"))
        .unwrap();
    let selected = ["layers/mesh.usda".into(), "layers/map.png".into()];
    assert!(projects::import_bundle(&lib, &main, source(), &selected[..1]).is_err());
    assert!(projects::import_bundle(&lib, &main, source(), &selected[1..]).is_err());
    let item = projects::import_bundle(&lib, &main, source(), &selected).unwrap();
    let dir = root.join("LayersPackage");
    let receipt = projects::publish(&lib, &[item.id], &dir, "Layers", false, None).unwrap();
    let report = projects::check(None, &dir, Some(&receipt.manifest_sha256)).unwrap();
    assert_eq!(report.files_checked, 3);
}

#[test]
fn recovery_checks_every_companion_and_keeps_healthy_bytes_untouched() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let (lib, id) = fixture(root);
    let item = lib.verify(&id).unwrap();
    let main = lib.path(&item).unwrap();
    let dir = root.join("Backup");
    let receipt =
        projects::publish(&lib, std::slice::from_ref(&id), &dir, "Backup", false, None).unwrap();
    let recover = |apply| projects::recover(&lib, &dir, &id, &receipt.manifest_sha256, apply);
    let original_time = main.metadata().unwrap().modified().unwrap();
    let texture = main.with_file_name("texture.png");
    let vertices = main.with_file_name("vertices.bin");
    let saved_texture = root.join("held_texture.png");
    fs::rename(&texture, &saved_texture).unwrap();
    fs::rename(&vertices, root.join("held_vertices.bin")).unwrap();
    let review = recover(false).unwrap();
    assert_eq!(review.action, "repair");
    assert_eq!(review.missing_files, 2);
    assert_eq!(
        review.missing_bytes,
        saved_texture.metadata().unwrap().len() + 12
    );
    assert!(!texture.exists() && !vertices.exists());
    fs::write(&vertices, [1; 12]).unwrap();
    assert!(recover(true).is_err());
    assert!(!texture.exists());
    assert_eq!(fs::read(&vertices).unwrap(), [1; 12]);
    fs::rename(&vertices, root.join("held_unrelated.bin")).unwrap();
    let result = recover(true).unwrap();
    assert!(result.applied && result.verified);
    assert_eq!(main.metadata().unwrap().modified().unwrap(), original_time);
    assert_eq!(
        fs::read(&texture).unwrap(),
        fs::read(&saved_texture).unwrap()
    );
    assert_eq!(lib.verify(&id).unwrap().notes, "PRIVATE-NOTES");
    let copy = Library::open(root.join("fresh")).unwrap();
    assert!(projects::recover(&copy, &dir, &id, &receipt.manifest_sha256, true).is_err());
    assert!(copy.list().unwrap().is_empty());
}
