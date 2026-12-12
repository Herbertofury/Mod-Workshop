//! Real CLI subprocess workflows. Set MW_TEST_PACK_CLI to select an installed mw build.
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use workshop_core::artifact;

fn invoke(dir: &Path, args: &[&str]) -> Output {
    let executable =
        std::env::var_os("MW_TEST_PACK_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_mw").into());
    Command::new(executable)
        .current_dir(dir)
        .args(["--json", "pack"])
        .args(args)
        .output()
        .unwrap()
}
fn success(dir: &Path, args: &[&str]) -> Value {
    let r = invoke(dir, args);
    assert!(
        r.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&r.stderr)
    );
    serde_json::from_slice(&r.stdout).unwrap()
}
fn setup(dir: &Path, target: &str) {
    success(
        dir,
        &[
            "init",
            "--target",
            target,
            "--title",
            "Tide Paper",
            "--namespace",
            "tidepaper",
            "--out",
            "blank.json",
        ],
    );
    let before = fs::read(dir.join("blank.json")).unwrap();
    success(
        dir,
        &[
            "recipe",
            "blank.json",
            "stationery",
            "--ingredient",
            "minecraft:stick",
            "--ingredient",
            "minecraft:string",
            "--result",
            "minecraft:paper",
            "--count",
            "2",
            "--out",
            "edition.json",
        ],
    );
    assert_eq!(before, fs::read(dir.join("blank.json")).unwrap());
}

#[test]
fn command_creates_java_and_bedrock_packs_and_checks_every_member() {
    let root = tempfile::tempdir().unwrap();
    assert!(invoke(root.path(), &["--help"]).status.success());
    assert!(success(root.path(), &["targets"]).as_array().unwrap().len() >= 3);
    for (target, name, manifest) in [
        ("java-1.21.4", "data.zip", "java-pack-metadata"),
        ("java-26.4", "data.zip", "java-pack-metadata"),
        ("bedrock-1.21.0", "behavior.mcpack", "bedrock-pack-manifest"),
    ] {
        let folder = root.path().join(target);
        fs::create_dir(&folder).unwrap();
        setup(&folder, target);
        let check = success(&folder, &["check", "edition.json"]);
        assert_eq!(check["target"]["target"], target);
        let draft = success(&folder, &["build", "edition.json", name, "--dry-run"]);
        assert_eq!(draft["dry_run"], true);
        assert!(!folder.join(name).exists());
        let built = success(&folder, &["build", "edition.json", name]);
        let audit = artifact::inspect_archive(&folder.join(name)).unwrap();
        assert_eq!(audit.entries.len(), 2);
        assert_eq!(audit.manifests[0].family, manifest);
        assert_eq!(built["fingerprint"]["sha256"], audit.fingerprint.sha256);
        let report = success(
            &folder,
            &[
                "review",
                name,
                "--strict",
                "--target",
                target,
                "--project",
                "edition.json",
            ],
        );
        assert_eq!(report["structure"], "checked");
        assert_eq!(report["runtime_verified"], false);
        assert!(
            !invoke(&folder, &["build", "edition.json", name])
                .status
                .success()
        );
        assert_eq!(
            artifact::fingerprint_file(&folder.join(name)).unwrap(),
            audit.fingerprint
        );
    }
}
#[test]
fn native_document_and_strict_comparison_report_differences() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    setup(dir, "java-26.4");
    fs::write(dir.join("extra.json"), br#"{"values":["minecraft:paper"]}"#).unwrap();
    let path = "data/tidepaper/tags/item/supplies.json";
    success(
        dir,
        &[
            "document",
            "edition.json",
            path,
            "extra.json",
            "--out",
            "next.json",
        ],
    );
    success(dir, &["build", "next.json", "project.zip"]);
    let failure = invoke(
        dir,
        &[
            "review",
            "project.zip",
            "--project",
            "edition.json",
            "--strict",
        ],
    );
    assert!(!failure.status.success());
    let data: Value = serde_json::from_slice(&failure.stdout).unwrap();
    assert_eq!(data["different_files"][0], path);
    assert_eq!(data["issues"][0], "project-members-differ");
    success(
        dir,
        &[
            "review",
            "project.zip",
            "--project",
            "next.json",
            "--strict",
        ],
    );
}

#[test]
fn invalid_or_empty_source_never_leaves_an_archive() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    setup(p, "bedrock-1.21.0");
    assert!(
        !invoke(p, &["build", "blank.json", "empty.mcpack"])
            .status
            .success()
    );
    assert!(!p.join("empty.mcpack").exists());
    let before = fs::read(p.join("edition.json")).unwrap();
    assert!(
        !invoke(
            p,
            &[
                "recipe",
                "edition.json",
                "bad",
                "--ingredient",
                "stone",
                "--result",
                "invalid",
                "--out",
                "bad.json"
            ]
        )
        .status
        .success()
    );
    assert_eq!(before, fs::read(p.join("edition.json")).unwrap());
    assert!(!p.join("bad.json").exists());
    assert!(!p.join(".mw-vault").exists());
}
