//! Exercise the real CLI with generated images only. No service or network.
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn cli(dir: &Path, args: &[&str]) -> Output {
    let binary =
        std::env::var_os("MW_TEST_AI_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_mw").into());
    Command::new(binary)
        .current_dir(dir)
        .args(["--json", "ai", "--root", "library"])
        .args(args)
        .output()
        .unwrap()
}
fn success(dir: &Path, args: &[&str]) -> Value {
    let out = cli(dir, args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
fn reject(dir: &Path, args: &[&str]) {
    assert!(!cli(dir, args).status.success(), "{args:?}")
}
fn asset(dir: &Path, name: &str, red: u8) -> String {
    let p = dir.join(name);
    image::RgbaImage::from_pixel(48, 32, image::Rgba([red, 202, 15, 255]))
        .save(&p)
        .unwrap();
    mw_sdk::library::Library::open(dir.join("library"))
        .unwrap()
        .import(&p, Default::default())
        .unwrap()
        .id
}
#[test]
fn plan_verify_edit_and_reuse_index() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let id = asset(d, "oak.png", 8);
    let pine = asset(d, "pine.png", 18);
    let duplicate = asset(d, "oak_copy.png", 8);
    let before = success(d, &["search", "forest", "--limit", "2"]);
    assert_eq!(before["total"], 3);
    let built = success(d, &["index", "--out", "one.json"]);
    assert_eq!(built["report"]["entries"], 3);
    assert_eq!(built["report"]["reused"], 0);
    reject(d, &["index", "--out", "one.json"]);
    assert_eq!(
        before,
        success(
            d,
            &["search", "forest", "--limit", "2", "--index", "one.json"]
        )
    );
    let similar = success(d, &["similar", &id, "--index", "one.json"]);
    assert_eq!(similar["hits"][0]["asset"]["id"], duplicate);
    assert_eq!(similar["hits"][0]["score"], 1.0);
    let filtered = success(
        d,
        &[
            "search",
            "forest",
            "--filter",
            "commercial:true",
            "--index",
            "one.json",
        ],
    );
    assert_eq!(filtered["total"], 0);
    let opts = ["suggest", &id, "--out", "review.json"];
    let p = success(d, &opts);
    assert_eq!(p["revision"], 1);
    assert_eq!(
        p,
        serde_json::from_slice::<Value>(&fs::read(d.join("review.json")).unwrap()).unwrap()
    );
    let proof = p["fingerprint"].as_str().unwrap();
    reject(d, &opts);
    reject(
        d,
        &["apply", &id, "--proposal", "review.json", "--tag", "green"],
    );
    reject(
        d,
        &["apply", &id, "--fingerprint", proof, "--tag", "unreviewed"],
    );
    reject(
        d,
        &[
            "apply",
            &pine,
            "--proposal",
            "review.json",
            "--fingerprint",
            proof,
            "--tag",
            "green",
        ],
    );
    let apply = [
        "apply",
        &id,
        "--proposal",
        "review.json",
        "--fingerprint",
        proof,
        "--tag",
        "green",
        "--description",
    ];
    let applied = success(d, &apply);
    assert_eq!(applied["revision"], 2);
    assert_eq!(applied["sha256"], p["sha256"]);
    reject(d, &apply);
    reject(d, &["search", "forest", "--index", "one.json"]);
    let fresh = success(d, &["index", "--reuse", "one.json", "--out", "two.json"]);
    assert_eq!(fresh["report"]["reused"], 2);
    let green = success(d, &["search", "emerald", "--index", "two.json"]);
    assert_eq!(green["hits"][0]["asset"]["id"], id);
    assert_eq!(
        green["hits"][0]["asset"]["fields"]["workshop.description"],
        p["description"]
    );
}
#[test]
fn missing_roots_and_mutated_artifacts_are_rejected() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    reject(d, &["search", "woods"]);
    assert!(!d.join("library").exists());
    let id = asset(d, "cedar.png", 8);
    let reserved = "library/.modworkshop/records/review.json";
    reject(d, &["suggest", &id, "--out", reserved]);
    reject(d, &["index", "--out", reserved]);
    assert!(!d.join(reserved).exists());
    let mut p = success(d, &["suggest", &id]);
    let fingerprint = p["fingerprint"].as_str().unwrap().to_string();
    p["description"] = Value::String("Different".into());
    fs::write(d.join("review.json"), serde_json::to_vec(&p).unwrap()).unwrap();
    reject(
        d,
        &[
            "apply",
            &id,
            "--proposal",
            "review.json",
            "--fingerprint",
            &fingerprint,
            "--description",
        ],
    );
    reject(
        d,
        &[
            "suggest",
            &id,
            "--model",
            "example:cloud",
            "--out",
            "not-written.json",
        ],
    );
    assert!(!d.join("not-written.json").exists());
    success(d, &["index", "--out", "snapshot.json"]);
    let mut snapshot: Value =
        serde_json::from_slice(&fs::read(d.join("snapshot.json")).unwrap()).unwrap();
    snapshot["fingerprint"] = Value::String("bad".into());
    fs::write(d.join("bad.json"), serde_json::to_vec(&snapshot).unwrap()).unwrap();
    reject(d, &["search", "tree", "--index", "bad.json"]);
    reject(d, &["index", "--reuse", "bad.json", "--out", "broken.json"]);
    assert!(!d.join("broken.json").exists());
    assert_eq!(success(d, &["suggest", &id])["revision"], 1);
}
