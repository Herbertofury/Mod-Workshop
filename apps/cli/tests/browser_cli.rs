use serde_json::Value;
#[cfg(feature = "noxviola-browser")]
use serde_json::json;
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn browser(command: &str, input: &[u8]) -> Output {
    let dir = std::env::temp_dir().join(format!("mw-plan-no-files-{}", std::process::id()));
    assert!(!dir.exists());
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw"))
        .args([
            "--vault",
            dir.to_str().unwrap(),
            "browser",
            command,
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!dir.exists(), "browser inspection must not create a vault");
    out
}

#[test]
fn status_reports_the_exact_sdk_lock_and_does_not_promote_the_renderer() {
    let out = browser("status", &[]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.lines().count(), 1);
    let value: Value = serde_json::from_str(&text).unwrap();
    let pin = value["source_revision"].as_str().unwrap();
    assert_eq!(pin.len(), 40);
    let uri = "https://github.com/Herbertofury/Noxviola.git";
    assert!(include_str!("../Cargo.toml").contains(&format!("git = \"{uri}\", rev = \"{pin}\"")));
    assert!(include_str!("../../../Cargo.lock").contains(&format!("git+{uri}?rev={pin}#{pin}")));
    assert_eq!(
        value["compiled_with_host"],
        cfg!(feature = "noxviola-browser")
    );
    for key in [
        "docked_rendering_verified",
        "native_runtime_verified",
        "stable_release",
    ] {
        assert_eq!(value[key], false);
    }
}

#[cfg(not(feature = "noxviola-browser"))]
#[test]
fn reports_feature_requirement_without_prompting() {
    let out = browser("check", &[]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let err: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert!(err["error"].as_str().unwrap().contains("noxviola-browser"));
}

#[cfg(feature = "noxviola-browser")]
fn request() -> Value {
    json!({"version":1,"consumer":"mod-workshop","profile":"creator",
           "data_root":std::env::temp_dir().join(format!("mw-unused-root-{}", std::process::id())),
           "url":"https://example.invalid/catalog?item=private-marker"})
}

#[cfg(feature = "noxviola-browser")]
#[test]
fn roundtrips_real_sdk_without_profile_or_network() {
    let req = request();
    let root = std::path::Path::new(req["data_root"].as_str().unwrap());
    assert!(!root.exists());
    let out = browser("check", &serde_json::to_vec(&req).unwrap());
    assert!(!root.exists());
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        !text.contains("private-marker")
            && !text.contains("creator")
            && !text.contains("mw-unused-root")
    );
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["schema"], "mw.browser.check.v1");
    assert_eq!(result["protocol"], 1);
    assert_eq!(result["request_verified"], true);
    for key in ["launched", "rendering_verified", "profile_checked"] {
        assert_eq!(result[key], false);
    }
}

#[cfg(feature = "noxviola-browser")]
#[test]
fn malformed_cross_consumer_and_oversize_requests_fail_without_echoing_input() {
    for (key, value) in [
        ("version", json!(2)),
        ("consumer", json!("unrelated")),
        ("profile", json!("../not-portable")),
        ("data_root", json!("relative")),
        ("url", json!("file:///private-marker")),
        ("private-marker", json!(0)),
        (
            "url",
            json!(format!("https://example.invalid/{}", "a".repeat(1_048_576))),
        ),
    ] {
        let mut req = request();
        req[key] = value;
        let out = browser("check", &serde_json::to_vec(&req).unwrap());
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        let text = String::from_utf8(out.stderr).unwrap();
        assert!(
            !text.contains("private-marker")
                && !text.contains("unrelated")
                && !text.contains("mw-unused-root")
        );
        assert!(serde_json::from_str::<Value>(&text).unwrap()["error"].is_string());
    }
}
