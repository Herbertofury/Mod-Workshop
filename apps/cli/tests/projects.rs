//! The CLI client and independent stdio consumer share only generated assets.
use mw_sdk::library::{Edit, Library, Source};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(
        std::env::var_os("MW_TEST_PROJECT_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_mw").into()),
    );
    cmd.current_dir(root)
        .env("APPDATA", root)
        .env("LOCALAPPDATA", root)
        .arg("--json");
    cmd
}
fn run(root: &Path, args: &[&str]) -> Value {
    let out = cli(root).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
fn mcp(root: &Path, flags: &[&str], calls: &[(&str, Value)]) -> Vec<Value> {
    let mut child = cli(root)
        .args(["library", "--root", "lib", "mcp"])
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (i, (method, args)) in calls.iter().enumerate() {
        let call = json!({"jsonrpc":"2.0","id":i+1,"method":"tools/call","params":{"name":method,"arguments":args}});
        writeln!(input, "{call}").unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success() && out.stderr.is_empty());
    let lines = String::from_utf8(out.stdout).unwrap();
    assert!(!lines.contains("PRIVATE-"));
    let replies = lines
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let msg: Value = serde_json::from_str(line).unwrap();
            assert_eq!(msg["id"], i + 1);
            let body: Value =
                serde_json::from_str(msg["result"]["content"][0]["text"].as_str().unwrap())
                    .unwrap();
            assert_eq!(msg["result"]["isError"], body["status"] == "error");
            body
        })
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), calls.len());
    replies
}
fn inputs(root: &Path) -> Vec<String> {
    fs::create_dir(root.join("projects")).unwrap();
    let lib = Library::open(root.join("lib")).unwrap();
    let mut ids = vec![];
    for index in 0..2 {
        let file = root.join(format!("art-{index}.png"));
        image::RgbaImage::from_pixel(11, 13, image::Rgba([index, 3, 5, 255]))
            .save(&file)
            .unwrap();
        let a = lib
            .link(
                &file,
                Source {
                    license: "CC0-1.0".into(),
                    creator: "Synthetic Studio".into(),
                    source_id: format!("generated-{index}"),
                    extra: json!({"internal":"PRIVATE-FIELD"}),
                    ..Source::default()
                },
            )
            .unwrap();
        lib.update(
            &a.id,
            Edit {
                notes: Some("PRIVATE-ANNOTATION".into()),
                projects: Some(vec!["PRIVATE-PROJECT".into()]),
                ..Edit::default()
            },
        )
        .unwrap();
        ids.push(a.id);
    }
    ids
}
#[test]
fn direct_and_mcp_clients_share_the_same_plan_and_references() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let ids = inputs(d);
    let review = run(
        d,
        &[
            "project", "--root", "lib", "review", "One", &ids[0], &ids[1],
        ],
    );
    assert_eq!(review["package_ready"], true);
    let args = json!({"project":"One","ids":ids});
    let api = run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "call",
            "project_review",
            &args.to_string(),
        ],
    );
    assert_eq!(api, review);
    let credits = run(
        d,
        &["project", "--root", "lib", "credits", &ids[1], &ids[0]],
    );
    let pin = review["reference_sha256"].as_str().unwrap();
    let mut write = args.clone();
    write["fingerprint"] = json!(pin);
    let grants = ["--export-to", "projects", "--projects-from", "projects"];
    let out = mcp(
        d,
        &grants,
        &[
            ("scope", json!({})),
            ("project_review", args.clone()),
            ("project_credits", json!({"ids":ids})),
            ("reference", write.clone()),
            ("project_check", json!({"project":"One","fingerprint":pin})),
            ("project_usage", json!({"id":ids[0]})),
            ("reference", write),
        ],
    );
    assert_eq!(out[0]["projects"], true);
    assert_eq!(out[1], review);
    assert_eq!(out[2], credits);
    assert_eq!(out[3]["manifest_sha256"], pin);
    assert_eq!(out[4]["files_checked"], 0);
    assert!(out[4]["assets"][0]["sha256"].is_string());
    assert_eq!(out[5]["verified"][0]["project"], "One");
    assert!(out[5]["verified"][0].get("assets").is_none());
    assert_eq!(out[6]["status"], "error");
    assert!(!d.join("projects/One/assets").exists());
    assert_eq!(
        fs::read_to_string(d.join("projects/One/CREDITS.txt")).unwrap(),
        credits["credits"].as_str().unwrap()
    );
    let second = run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "export",
            "projects/Two",
            "--project",
            "Two",
            "--reference",
            &ids[1],
            &ids[0],
        ],
    );
    assert_eq!(second["asset_count"], 2);
    let direct = run(
        d,
        &[
            "project",
            "--root",
            "lib",
            "usage",
            &ids[0],
            "--projects-from",
            "projects",
        ],
    );
    let usage = mcp(
        d,
        &["--projects-from", "projects"],
        &[("project_usage", json!({"id":ids[0]}))],
    );
    assert_eq!(usage[0], direct);
    assert_eq!(usage[0]["verified"].as_array().unwrap().len(), 2);
    for name in ["One", "Two"] {
        let result = run(
            d,
            &[
                "library",
                "--root",
                "lib",
                "resolve-project",
                &format!("projects/{name}/assets.json"),
            ],
        );
        assert_eq!(result["paths"].as_array().unwrap().len(), 2);
    }
    assert_eq!(
        Library::open(d.join("lib")).unwrap().list().unwrap().len(),
        2
    );
}
#[test]
fn portable_verification_never_opens_a_catalog_and_catches_edited_payloads() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let ids = inputs(d);
    let review = run(
        d,
        &[
            "project", "--root", "lib", "review", "Game", &ids[0], &ids[1],
        ],
    );
    let pin = review["package_sha256"].as_str().unwrap();
    let make = run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "export",
            "projects/Game",
            "--project",
            "Game",
            "--fingerprint",
            pin,
            &ids[1],
            &ids[0],
        ],
    );
    assert_eq!(make["manifest_sha256"], pin);
    let args = [
        "project",
        "--root",
        "must-not-open",
        "check",
        "projects/Game",
        "--portable",
        "--fingerprint",
        pin,
    ];
    let report = run(d, &args);
    assert_eq!(report["matched_library"], false);
    assert_eq!(report["files_checked"], 2);
    assert!(!d.join("must-not-open").exists());
    let manifest = fs::read_to_string(d.join("projects/Game/assets.json")).unwrap();
    assert!(!manifest.contains("PRIVATE-"));
    let data: Value = serde_json::from_str(&manifest).unwrap();
    let target = d
        .join("projects/Game")
        .join(data["assets"][0]["path"].as_str().unwrap());
    fs::write(target, "tampered").unwrap();
    assert!(!cli(d).args(args).output().unwrap().status.success());
    assert!(!d.join("must-not-open").exists());
}
#[test]
fn project_grants_are_independent_and_cannot_name_outside_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let ids = inputs(d);
    let write = json!({"project":"Game","ids":ids});
    let check = json!({"project":"Game"});
    let denied = mcp(
        d,
        &[],
        &[
            ("project_usage", json!({"id":ids[0]})),
            ("project_check", check.clone()),
            ("reference", write.clone()),
            ("export", write.clone()),
        ],
    );
    assert_eq!(denied[0]["recorded_count"], 1);
    assert_eq!(denied[0]["verified"], json!([]));
    assert!(denied[1..].iter().all(|r| r["status"] == "error"));
    let output = mcp(
        d,
        &["--export-to", "projects"],
        &[
            (
                "reference",
                json!({"project":"Bad","ids":ids,"fingerprint":"wrong"}),
            ),
            ("export", write.clone()),
            ("project_check", check.clone()),
            ("project_usage", json!({"id":ids[0]})),
        ],
    );
    assert_eq!(output[0]["status"], "error");
    assert_eq!(output[1]["mode"], "package");
    assert_eq!(output[2]["status"], "error");
    assert_eq!(output[3]["verified"], json!([]));
    assert!(!d.join("projects/Bad").exists());
    let output = mcp(
        d,
        &["--projects-from", "projects"],
        &[
            ("project_check", check),
            ("project_check", json!({"project":"../Game"})),
            (
                "project_check",
                json!({"project":"Game","path":"PRIVATE-OTHER"}),
            ),
            ("project_usage", json!({"id":ids[0],"directory":".."})),
            ("reference", json!({"project":"Another","ids":ids})),
            ("project_credits", json!({"ids":ids,"include_notes":true})),
            (
                "project_review",
                json!({"project":"Game","ids":ids,"profile":"PRIVATE-PROFILE"}),
            ),
        ],
    );
    assert_eq!(output[0]["asset_ids"].as_array().unwrap().len(), 2);
    assert!(output[1..].iter().all(|r| r["status"] == "error"));
    assert!(!d.join("projects/Another").exists());
}

#[test]
fn personal_collection_names_require_a_distinct_read_grant() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let ids = inputs(d);
    let lib = Library::open(d.join("lib")).unwrap();
    lib.update(
        &ids[0],
        Edit {
            collections: Some(vec![
                "Scene study".into(),
                "https://example.invalid/PRIVATE-LABEL".into(),
            ]),
            ..Edit::default()
        },
    )
    .unwrap();
    lib.save_search("Storyboards", "format:png").unwrap();
    lib.save_search("Hidden", "https://example.invalid/PRIVATE-QUERY")
        .unwrap();
    let calls = [
        ("scope", json!({})),
        ("collections", json!({})),
        ("collections", json!({"profile":"PRIVATE-OTHER"})),
    ];
    for flags in [
        &[][..],
        &[
            "--allow-edit",
            "--allow-saved",
            "--projects-from",
            "projects",
        ][..],
    ] {
        let out = mcp(d, flags, &calls);
        assert_eq!(out[0]["collections"], false);
        assert_eq!(out[1]["collection_count"], 2);
        assert_eq!(out[1]["smart_count"], 2);
        assert_eq!(out[1]["collections"], json!([]));
        assert_eq!(out[1]["smart"], json!([]));
        assert_eq!(out[2]["status"], "error");
    }
    let out = mcp(d, &["--allow-collections"], &calls);
    assert_eq!(out[0]["collections"], true);
    assert_eq!(out[0]["edit"], false);
    assert_eq!(out[1]["collections"], json!(["Scene study"]));
    assert_eq!(
        out[1]["smart"],
        json!([{"name":"Storyboards","query":"format:png"}])
    );
    assert_eq!(out[2]["status"], "error");
    let direct = run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "call",
            "collections",
            "--allow-collections",
        ],
    );
    assert_eq!(out[1], direct);
}

#[test]
fn explicit_nested_companions_resolve_without_a_directory_scan() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let source = d.join("incoming/model");
    fs::create_dir_all(source.join("maps")).unwrap();
    fs::write(
        source.join("asset.gltf"),
        serde_json::to_vec(&json!({
            "asset":{"version":"2.0"},"buffers":[{"uri":"mesh.bin","byteLength":12}],
            "images":[{"uri":"maps/pattern.png"}]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(source.join("mesh.bin"), [0; 12]).unwrap();
    fs::write(source.join("notes.txt"), "PRIVATE-UNRELATED").unwrap();
    image::RgbaImage::new(4, 4)
        .save(source.join("maps/pattern.png"))
        .unwrap();
    let args = [
        "library",
        "--root",
        "lib",
        "import",
        "incoming/model/asset.gltf",
        "--dependency",
        "mesh.bin",
        "--dependency",
        "maps/pattern.png",
    ];
    let mut clash = cli(d);
    assert!(
        !clash
            .args(args)
            .arg("--link")
            .output()
            .unwrap()
            .status
            .success()
    );
    let request = json!({"path":"model/asset.gltf","dependencies":["mesh.bin","maps/pattern.png"]});
    let calls = [("import", request.clone())];
    assert_eq!(mcp(d, &[], &calls)[0]["status"], "error");
    let grant = ["--import-from", "incoming"];
    for list in [
        json!(["mesh.bin"]),
        json!(["mesh.bin", "maps/pattern.png", "notes.txt"]),
        json!(["mesh.bin", "../maps/pattern.png"]),
        json!(["mesh.bin", "maps/pattern.png", "MESH.BIN"]),
        json!(["mesh.bin", "maps/pattern.png", "C:\\elsewhere.txt"]),
        json!(["mesh.bin", "maps/pattern.png", "..\\private.txt"]),
        json!("maps/pattern.png"),
    ] {
        let denied = mcp(
            d,
            &grant,
            &[(
                "import",
                json!({"path":"model/asset.gltf","dependencies":list}),
            )],
        );
        assert_eq!(denied[0]["status"], "error");
    }
    assert!(
        Library::open(d.join("lib"))
            .unwrap()
            .list()
            .unwrap()
            .is_empty()
    );
    let item = run(d, &args);
    let id = item["id"].as_str().unwrap();
    assert_eq!(item["dependencies"].as_array().unwrap().len(), 2);
    let approved = mcp(d, &grant, &calls);
    assert_eq!(approved[0]["asset"]["id"], id);
    let plan = run(d, &["project", "--root", "lib", "review", "Sample", id]);
    assert_eq!(plan["reference_ready"], true);
    assert_eq!(plan["file_count"], 3);
    assert_eq!(plan["package_ready"], false);
    assert_eq!(
        Library::open(d.join("lib")).unwrap().list().unwrap().len(),
        1
    );
    assert_eq!(
        fs::read_to_string(source.join("notes.txt")).unwrap(),
        "PRIVATE-UNRELATED"
    );
}

#[test]
fn pinned_package_recovers_missing_links_and_files_then_recreates_the_same_pixels() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let linked = inputs(d).remove(0);
    let lib = Library::open(d.join("lib")).unwrap();
    let original = d.join("managed.png");
    let pixels = image::RgbaImage::from_fn(32, 24, |x, y| image::Rgba([x as u8, y as u8, 87, 255]));
    pixels.save(&original).unwrap();
    let stored = lib
        .import(
            &original,
            Source {
                license: "CC0-1.0".into(),
                ..Source::default()
            },
        )
        .unwrap();
    let managed = stored.id.as_str();
    let main = lib.path(&stored).unwrap();
    let payload = "projects/Backup";
    let export = run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "export",
            payload,
            "--project",
            "Backup",
            &linked,
            managed,
        ],
    );
    let pin = export["manifest_sha256"].as_str().unwrap();
    run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "export",
            "projects/Working",
            "--project",
            "Working",
            "--reference",
            &linked,
            managed,
        ],
    );
    let capture = |id: &str, folder: &str| {
        let cmd = [
            "preview", "--root", "lib", "--output", folder, "capture", id,
        ];
        let take = run(d, &cmd);
        let latest = run(
            d,
            &["preview", "--root", "lib", "--output", folder, "latest", id],
        );
        assert_eq!(take, latest);
        assert!(!take.to_string().contains("PRIVATE-"));
        let image = Path::new(take["_bundle_dir"].as_str().unwrap()).join("artifacts/hero.png");
        (
            take["manifest"]["artifacts"][0]["sha256"].clone(),
            image::open(image).unwrap().into_rgba8(),
        )
    };
    let old_link = capture(&linked, "before");
    let old_managed = capture(managed, "before");
    fs::rename(d.join("art-0.png"), d.join("held-link.png")).unwrap();
    fs::rename(&main, d.join("held-main.png")).unwrap();
    let local = [
        "project",
        "--root",
        "lib",
        "check",
        payload,
        "--fingerprint",
        pin,
    ];
    assert!(!cli(d).args(local).output().unwrap().status.success());
    let verified = run(
        d,
        &[
            "project",
            "check",
            payload,
            "--portable",
            "--fingerprint",
            pin,
        ],
    );
    assert_eq!(verified["files_checked"], 2);
    let attempt = |id: &str, fingerprint: &str| {
        let mut cmd = cli(d);
        cmd.args([
            "project",
            "--root",
            "lib",
            "recover",
            payload,
            id,
            "--fingerprint",
            fingerprint,
            "--apply",
        ]);
        cmd
    };
    let bad = "f".repeat(64);
    assert!(!attempt(managed, &bad).output().unwrap().status.success());
    assert!(!main.exists());
    fs::write(&main, "different bytes").unwrap();
    assert!(!attempt(managed, pin).output().unwrap().status.success());
    assert_eq!(fs::read(&main).unwrap(), b"different bytes");
    fs::rename(&main, d.join("held-different.png")).unwrap();
    for (id, action) in [(managed, "repair"), (linked.as_str(), "relink")] {
        let options = [
            "project",
            "--root",
            "lib",
            "recover",
            payload,
            id,
            "--fingerprint",
            pin,
        ];
        let review = run(d, &options);
        assert_eq!(review["action"], action);
        assert_eq!(review["applied"], false);
        assert_eq!(review["missing_files"], 1);
        assert!(
            !cli(d)
                .args([
                    "preview", "--root", "lib", "--output", "before", "latest", id
                ])
                .output()
                .unwrap()
                .status
                .success()
        );
        let mut options = options.to_vec();
        options.push("--apply");
        let done = run(d, &options);
        assert_eq!(done["verified"], true);
        assert_eq!(done["applied"], true);
        assert_eq!(done["uses_package_for_link"], action == "relink");
        let repeated = run(d, &options);
        assert_eq!(repeated["action"], "unchanged");
        assert_eq!(repeated["applied"], false);
        assert_eq!(
            run(d, &["library", "--root", "lib", "verify", id])["asset"]["id"],
            id
        );
    }
    let done = run(d, &local);
    assert_eq!(done["matched_library"], true);
    let working = run(
        d,
        &[
            "library",
            "--root",
            "lib",
            "resolve-project",
            "projects/Working/assets.json",
        ],
    );
    assert_eq!(working["paths"].as_array().unwrap().len(), 2);
    assert!(!d.join("projects/Working/assets").exists());
    assert!(!d.join("art-0.png").exists());
    assert!(
        lib.path(&lib.verify(&linked).unwrap())
            .unwrap()
            .starts_with(d.join(payload))
    );
    assert_eq!(old_link, capture(&linked, "after"));
    assert_eq!(old_managed, capture(managed, "after"));
    assert_eq!(pixels, old_managed.1);
}
