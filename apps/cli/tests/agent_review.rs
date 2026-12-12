//! End-to-end tests over the real stdio process, using a disposable library.
use mw_sdk::{
    broker::{self, Scope, bookmarks},
    library::{
        Library,
        follows::{Entry, Kind, Store},
    },
};
use serde_json::{Value, json};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn cli(dir: &Path) -> Command {
    let mut cmd = Command::new(
        std::env::var_os("MW_TEST_AI_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_mw").into()),
    );
    cmd.current_dir(dir)
        .env("LOCALAPPDATA", dir)
        .env("APPDATA", dir)
        .arg("--json");
    cmd
}
fn cli_json(dir: &Path, args: &[&str]) -> Value {
    let output = cli(dir).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
fn call(name: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})
}
fn session(dir: &Path, flags: &[&str], requests: &[Value]) -> Vec<Value> {
    let mut child = cli(dir)
        .args(["library", "--root", "library", "mcp"])
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut buffer = Vec::new();
    for (i, request) in requests.iter().enumerate() {
        let mut obj = request.clone();
        obj["id"] = json!(i + 1);
        writeln!(buffer, "{obj}").unwrap();
    }
    // Large paging checks can fill both pipe buffers. Drain the replies while sending.
    let mut input = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || input.write_all(&buffer));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(output.status.success() && output.stderr.is_empty());
    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let r: Value = serde_json::from_str(line).unwrap();
            assert_eq!(r["id"], i + 1);
            let v: Value =
                serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
            assert_eq!(r["result"]["isError"], v["status"] == "error");
            v
        })
        .collect();
    assert_eq!(responses.len(), requests.len());
    responses
}
const URL: &str = "https://polyhaven.com/a/forest_ground_01";

#[test]
fn every_advertised_sort_preserves_pages_in_a_shared_offline_session() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let library = Library::open(root.join("library")).unwrap();
    let mut ids = std::collections::BTreeSet::new();
    for i in [4, 12, 2, 9] {
        let path = root.join(format!("Tree {i}.obj"));
        std::fs::write(&path, format!("v {i} 0 0\nv 1 1 0\nv 0 1 1\nf 1 2 3\n")).unwrap();
        ids.insert(library.import(&path, Default::default()).unwrap().id);
    }
    let fields = cli_json(root, &["library", "--root", "library", "sorts"]);
    assert_eq!(
        fields.as_array().unwrap().len(),
        mw_sdk::ordering::FIELDS.len()
    );
    let mut requests = vec![call("sorts", json!({}))];
    let mut keys = std::collections::BTreeSet::new();
    for field in fields.as_array().unwrap() {
        let key = field["key"].as_str().unwrap();
        assert!(keys.insert(key));
        for order in ["asc", "desc"] {
            for (offset, limit) in [(0, 4), (0, 2), (2, 2)] {
                requests.push(call(
                    "search",
                    json!({"query":"","sort":key,"order":order,"limit":limit,"offset":offset}),
                ));
            }
        }
    }
    let responses = session(root, &[], &requests);
    assert_eq!(responses[0], fields);
    let (groups, remainder) = responses[1..].as_chunks::<3>();
    assert!(remainder.is_empty());
    for pages in groups {
        let rows = |p: &Value| -> Vec<String> {
            assert_eq!(p["status"], "success");
            assert_eq!(p["total_local"], 4);
            p["local"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v["asset"]["id"].as_str().unwrap().to_owned())
                .collect()
        };
        let complete = rows(&pages[0]);
        assert_eq!(rows(&pages[1]), complete[..2]);
        assert_eq!(rows(&pages[2]), complete[2..]);
        assert_eq!(
            complete
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            ids
        );
        assert_eq!(pages[1]["next_local"], 2);
        assert!(pages[2]["next_local"].is_null());
    }
}

#[test]
fn readiness_grant_cannot_name_a_profile_or_change_an_account() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for flags in [
        vec![],
        vec![
            "--allow-edit",
            "--allow-saved",
            "--allow-download",
            "polyhaven",
        ],
    ] {
        let out = session(
            root,
            &flags,
            &[call("scope", json!({})), call("account_status", json!({}))],
        );
        assert_eq!(out[0]["account_status"], false);
        assert_eq!(out[1]["status"], "error");
    }
    let out = session(
        root,
        &["--allow-account-status"],
        &[
            call("scope", json!({})),
            call("account_status", json!({"login":"test-user"})),
            call("account_status", json!({"provider":"github"})),
            call("account_status", json!({"url":URL})),
            call("account_sync", json!({"action":"star"})),
            call("account_switch", json!({})),
            call("profiles", json!({})),
        ],
    );
    assert_eq!(out[0]["account_status"], true);
    assert!(out[1..].iter().all(|v| v["status"] == "error"));
}

#[test]
fn agent_bookmarks_use_explicit_separate_grants_and_persist_across_processes() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let root = d.join("library");
    let agent = bookmarks::entry(URL).unwrap();
    assert_eq!(agent, bookmarks::entry(&format!("{URL}/")).unwrap());
    let mut personal = agent.clone();
    personal.title = "Personal-only annotation".into();
    personal.collections = vec!["Private collection".into()];
    let local = Store::open(&root, "local", "default").unwrap();
    let synced = Store::open(&root, "github", "test-profile").unwrap();
    local.save(personal.clone()).unwrap();
    synced
        .snapshot(vec![Entry {
            kind: Kind::Creator,
            id: "profileonly".into(),
            title: "Synced creator".into(),
            url: "https://github.com/profileonly".into(),
            collections: vec![],
        }])
        .unwrap();
    let save = call("save", json!({"url":URL}));
    let add = call(
        "save",
        json!({"url":"https://kenney.nl/assets/city-kit-commercial"}),
    );
    let list = call("saved_list", json!({}));
    let unsave = call("unsave", json!({"id":agent.id}));
    for opts in [vec![], vec!["--allow-edit"], vec!["--allow-saved"]] {
        let out = session(
            d,
            &opts,
            &[
                call("scope", json!({})),
                save.clone(),
                list.clone(),
                unsave.clone(),
            ],
        );
        let can_read = opts.contains(&"--allow-saved");
        assert_eq!(out[0]["saved"], can_read);
        assert_eq!(out[1]["status"], "error");
        assert_eq!(out[2]["status"] == "error", !can_read);
        if can_read {
            assert_eq!(out[2]["total"], 0)
        }
        assert_eq!(out[3]["status"], "error");
    }
    let write = ["--allow-saved", "--allow-edit"];
    let out = session(
        d,
        &write,
        &[
            save.clone(),
            save,
            add,
            call("saved_list", json!({"limit":1})),
            call("saved_list", json!({"limit":1,"offset":1})),
            call("saved_list", json!({"query":"forest"})),
            call("saved_list", json!({"provider":"github"})),
            call("saved_list", json!({"account":"default"})),
            call("save", json!({"url":URL,"title":"Custom title"})),
            call("unsave", json!({"kind":"creator","id":agent.id})),
            call("saved_list", json!({"limit":0})),
        ],
    );
    assert_eq!(out[0], out[1]);
    assert_eq!(out[0]["entry"], json!(agent));
    assert_eq!(out[3]["next_offset"], 1);
    assert_eq!(out[3]["total"], 2);
    assert_ne!(out[3]["entries"][0]["id"], out[4]["entries"][0]["id"]);
    assert!(out[4]["next_offset"].is_null());
    assert_eq!(out[5]["entries"], json!([agent]));
    assert!(out[6..].iter().all(|r| r["status"] == "error"));
    let raw = serde_json::to_string(&out).unwrap();
    for text in [
        "Personal-only",
        "Private collection",
        "profileonly",
        "Synced creator",
        "test-profile",
    ] {
        assert!(!raw.contains(text))
    }
    let records = cli_json(
        d,
        &[
            "library",
            "--root",
            "library",
            "call",
            "saved_list",
            "--allow-saved",
        ],
    );
    assert_eq!(records["total"], 2);
    assert_eq!(records["entries"], json!(bookmarks::list(&root).unwrap()));
    let after = session(d, &write, &[unsave.clone(), list.clone(), unsave]);
    assert_eq!(after[0]["saved"], false);
    assert_eq!(after[1]["total"], 1);
    assert_eq!(after[2]["status"], "error");
    assert_eq!(local.list().unwrap()[0].entry, personal);
    assert_eq!(synced.list().unwrap()[0].entry.id, "profileonly");
    assert_eq!(session(d, &[], &[list])[0]["status"], "error");
}

#[test]
fn no_profile_private_or_delivery_routes_and_no_untrusted_saved_fields() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let grant = Scope {
        edit: true,
        saved: true,
        ..Default::default()
    };
    assert!(broker::execute(root, &grant, "save", json!([URL])).is_err());
    for u in [
        "https://github.com/settings/profile",
        "https://github.com/users/example",
        "https://github.com/login",
        "https://kitpile.com/en/login",
        "https://github.com/example/project?tracking=sample",
        "https://github.com/example/project#fragment",
        "https://person@polyhaven.com/a/test",
        "https://polyhaven.com/a/access_token",
        "https://polyhaven.com/a/%2e%2e",
        "https://polyhaven.com/a/login",
        "https://polyhaven.com:443/a/example",
        "https://example.org/story",
        "https://127.0.0.1/a/example",
        "http://polyhaven.com/a/example",
        "https://github.com/owner/project/releases/download/v1/example.zip",
        "https://kenney.nl/assets/city-kit-commercial/download",
        "https://kitpile.com/en/assets/../assets/mage-19",
        "https://account.itch.io/item",
    ] {
        let e = broker::execute(root, &grant, "save", json!({"url":u})).unwrap_err();
        assert!(!e.contains(u))
    }
    for site in mw_sdk::online::private_manual_sources(true) {
        assert!(bookmarks::entry(&site.url).is_err());
    }
    for u in [
        URL,
        "https://kitpile.com/en/assets/pixel-oak-tree-1",
        "https://opengameart.org/content/tiny-city",
        "https://ambientcg.com/a/Rock001",
        "https://github.com/KenneyNL/Starter-Kit-3D-Platformer",
        "https://quaternius.com/packs/universalanimationlibrary.html",
    ] {
        assert_eq!(bookmarks::entry(u).unwrap().url, u);
    }
    let mut record = bookmarks::entry(URL).unwrap();
    record.collections.push("Excluded internal remark".into());
    let store = Store::open(root, "local", "agent-public-links-v1").unwrap();
    store.save(record.clone()).unwrap();
    for (op, args) in [
        ("saved_list", json!({})),
        ("save", json!({"url":URL})),
        ("unsave", json!({"id":record.id})),
    ] {
        let err = broker::execute(root, &grant, op, args).unwrap_err();
        assert!(!err.contains("Excluded internal remark"))
    }
    assert_eq!(store.list().unwrap()[0].entry, record);
}

#[test]
fn offline_intelligence_matches_cli_and_refuses_unapproved_edits_and_models() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let lib = Library::open(d.join("library")).unwrap();
    let mut ids = vec![];
    for name in ["Oak", "Pine", "Lorry"] {
        let file = d.join(format!("{name}.obj"));
        std::fs::write(&file, "v 1 2 3\nv 3 4 5\nv 5 6 7\nf 1 2 3\n").unwrap();
        ids.push(lib.import(&file, Default::default()).unwrap().id);
    }
    let id = &ids[0];
    let cli = |cmd: &str, arg: &str| cli_json(d, &["ai", "--root", "library", cmd, arg]);
    let check = call("semantic_search", json!({"query":"woodland"}));
    let nearby = call("related_assets", json!({"id":id}));
    let inspect = call("suggest_metadata", json!({"id":id}));
    let out = session(
        d,
        &[],
        &[
            check,
            nearby,
            inspect,
            call(
                "semantic_search",
                json!({"query":"tree","model":"unsupported"}),
            ),
            call(
                "semantic_search",
                json!({"query":"tree","index":"file.json"}),
            ),
            call("suggest_metadata", json!({"id":id,"model":"inactive"})),
            call("semantic_search", json!({"query":"tree","limit":201})),
            call("related_assets", json!({"id":id,"offset":u64::MAX})),
        ],
    );
    assert_eq!(out[0], cli("search", "woodland"));
    assert_eq!(out[0]["total"], 2);
    assert_eq!(out[1], cli("similar", id));
    assert_eq!(out[1]["hits"][0]["score"], 1.);
    assert_eq!(out[2], cli("suggest", id));
    assert!(out[3..].iter().all(|r| r["status"] == "error"));
    let mut picked =
        json!({"id":id,"fingerprint":out[2]["fingerprint"],"tags":["woodland"],"description":true});
    let apply = call("apply_metadata", picked.clone());
    assert_eq!(
        session(d, &[], std::slice::from_ref(&apply))[0]["status"],
        "error"
    );
    picked["fingerprint"] = json!("wrong");
    let receipts = session(
        d,
        &["--allow-edit"],
        &[call("apply_metadata", picked), apply.clone(), apply],
    );
    assert_eq!(receipts[0]["status"], "error");
    assert_eq!(receipts[1]["revision"], 2);
    assert_eq!(receipts[2]["status"], "error");
    let a = lib.get(id).unwrap();
    assert_eq!(a.sha256, out[2]["sha256"]);
    assert_eq!(a.tags, vec!["woodland"]);
    assert_eq!(a.fields["workshop.description"], out[2]["description"]);
    let schemas = cli_json(d, &["library", "--root", "library", "schema"]);
    for name in [
        "account_status",
        "saved_list",
        "save",
        "unsave",
        "semantic_search",
        "related_assets",
        "suggest_metadata",
        "apply_metadata",
    ] {
        let tool = schemas
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == name)
            .unwrap();
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
}
