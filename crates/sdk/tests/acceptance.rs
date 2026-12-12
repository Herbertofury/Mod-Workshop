use mw_sdk::{
    broker::{self, Scope},
    library::{Library, Source},
    mesh::Model,
    preview,
};
use serde_json::json;
#[test]
fn read_only_consumer_cannot_write_or_execute() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for method in [
        "edit",
        "rebuild",
        "download",
        "open",
        "run",
        "convert",
        "export",
        "reference",
        "import",
    ] {
        assert!(
            broker::execute(
                root,
                &Scope::default(),
                method,
                json!({"source":"polyhaven","id":"example"})
            )
            .is_err(),
            "{method}"
        );
    }
    let tools = broker::dispatch(
        root,
        &Scope::default(),
        json!({"id":3,"method":"tools/list"}),
    )
    .unwrap();
    assert!(
        tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "search")
    );
    assert!(
        broker::dispatch(
            root,
            &Scope::default(),
            json!({"method":"notifications/initialized"})
        )
        .is_none()
    );
}
#[test]
fn mcp_import_is_local_and_scoped() {
    let t = tempfile::tempdir().unwrap();
    let folder = t.path().join("incoming");
    std::fs::create_dir(&folder).unwrap();
    let lib = t.path().join("library");
    let scope = Scope {
        import: Some(folder.clone()),
        ..Default::default()
    };
    std::fs::write(t.path().join("outside.txt"), "forbidden").unwrap();
    std::fs::write(folder.join("allowed.obj"), "v 0 0 0\n").unwrap();
    assert!(broker::execute(&lib, &scope, "import", json!({"path":"../outside.txt"})).is_err());
    let a = broker::execute(&lib, &scope, "import", json!({"path":"allowed.obj"})).unwrap();
    assert_eq!(
        broker::execute(&lib, &scope, "inspect", json!({"id":a["asset"]["id"]})).unwrap(),
        a
    );
    let _ = Source::default();
}
#[test]
#[ignore = "requires an explicitly chosen GLB fixture and a DX12 device"]
fn model_orbit() {
    let root = std::env::var("MW_TEST_ROOT").unwrap();
    let id = std::env::var("MW_TEST_MODEL").unwrap();
    let l = Library::open(&root).unwrap();
    let asset = l.get(&id).unwrap();
    let m = Model::load(&l, &asset).unwrap();
    assert!(m.triangles > 0);
    let a = m.render(0.52, 0.32, 1.55, false).unwrap();
    let b = m.render(1.52, 0.42, 1.9, true).unwrap();
    let count = a.pixels().filter(|p| p[3] > 0).count();
    assert!(count > 1000);
    assert_ne!(a, b);
    println!(
        "{} triangles, {} covered pixels, orbit/wireframe differ, cache {:?}",
        m.triangles,
        count,
        preview::local(l.root(), &asset).unwrap()
    );
}
#[test]
#[ignore = "requires explicitly enabled Noxviola test binary"]
fn shared_host() {
    use mw_sdk::browser::Browser;
    let mut browser = Browser::default();
    let id = browser.navigate("https://example.com/").unwrap();
    std::thread::sleep(std::time::Duration::from_secs(4));
    assert_eq!(browser.navigate("https://example.org/").unwrap(), id);
    std::thread::sleep(std::time::Duration::from_secs(3));
    browser.close().unwrap();
    println!("Shared browser process {id} shut down cleanly");
}
