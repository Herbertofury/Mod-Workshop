use mw_sdk::broker::{Scope, execute, serve_io};
use serde_json::{Value, json};
use std::path::Path;
fn dialogue(root: &Path, scope: &Scope, requests: &[Value]) -> Vec<Value> {
    let input = requests
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    let mut writer = Vec::new();
    serve_io(root, scope, input.as_bytes(), &mut writer).unwrap();
    String::from_utf8(writer)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
fn rpc(id: usize, name: &str, a: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":a}})
}
fn body(item: &Value) -> Value {
    serde_json::from_str(item["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}
#[test]
fn warm_session_observes_new_receipts_and_edits() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("catalog");
    let inbox = t.path().join("inbox");
    std::fs::create_dir(&inbox).unwrap();
    std::fs::write(inbox.join("tree.obj"), "v 0 1 2\n").unwrap();
    let scope = Scope {
        import: Some(inbox),
        edit: true,
        ..Default::default()
    };
    let requests = [
        rpc(1, "search", json!({})),
        rpc(
            2,
            "import",
            json!({"path":"tree.obj","listing":"https://opengameart.org/content/forest-background","creator":"Sample author","license":"CC0-1.0","game":"Harbor"}),
        ),
        rpc(3, "search", json!({"query":"site:oga"})),
        rpc(4, "scope", json!({})),
        rpc(
            5,
            "import",
            json!({"path":"tree.obj","listing":"https://example.org/unknown"}),
        ),
    ];
    let result = dialogue(&root, &scope, &requests);
    assert_eq!(result.len(), 5);
    assert_eq!(body(&result[0])["total_local"], 0);
    let asset = body(&result[1])["asset"].clone();
    assert_eq!(asset["source"]["evidence"], "user");
    assert_eq!(asset["source"]["creator"], "Sample author");
    assert_eq!(body(&result[2])["total_local"], 1);
    assert_eq!(body(&result[3])["import"], true);
    assert_eq!(result[4]["result"]["isError"], true);
    let id = &asset["id"];
    let edit = rpc(
        7,
        "edit",
        json!({"id":id,"expected_revision":asset["revision"],"tags":["Evergreen"]}),
    );
    let edits = dialogue(
        &root,
        &scope,
        &[
            rpc(6, "search", json!({"query":"tag:Evergreen"})),
            edit.clone(),
            rpc(8, "search", json!({"query":"tag:Evergreen"})),
            edit,
            rpc(10, "suggest_tags", json!({"id":id})),
        ],
    );
    assert_eq!(body(&edits[0])["total_local"], 0);
    assert_eq!(edits[1]["result"]["isError"], false);
    assert_eq!(body(&edits[2])["total_local"], 1);
    assert_eq!(edits[3]["result"]["isError"], true);
    assert!(
        body(&edits[4])["suggestions"]
            .as_array()
            .unwrap()
            .contains(&json!("harbor"))
    );
    assert!(
        execute(
            &root,
            &Scope {
                export: Some(t.path().into()),
                ..Default::default()
            },
            "export",
            json!({"ids":[id],"project":"Restricted"})
        )
        .is_err()
    );
}
#[test]
fn progress_is_bound_to_the_user_request_and_grant() {
    let t = tempfile::tempdir().unwrap();
    let mut request = rpc(
        1,
        "download",
        json!({"source":"unavailable","id":"1","variant":"test"}),
    );
    request["params"]["_meta"] = json!({"progressToken":"sample"});
    let none = dialogue(t.path(), &Scope::default(), &[request.clone()]);
    assert_eq!(none.len(), 1);
    assert_eq!(none[0]["result"]["isError"], true);
    let result = dialogue(
        t.path(),
        &Scope {
            downloads: vec!["unavailable".into()],
            ..Default::default()
        },
        &[request],
    );
    assert_eq!(result.len(), 2);
    assert_eq!(result[0]["method"], "notifications/progress");
    assert_eq!(result[0]["params"]["progressToken"], "sample");
    assert_eq!(result[0]["params"]["progress"], 0);
    assert_eq!(result[1]["result"]["isError"], true);
}
