use mw_sdk::{library::Library, recipes, tools::Workstation};

#[test]
#[ignore = "requires a local configured workstation plus a self-contained GLB, image and Ogg"]
fn creative_conversions() {
    let src = Library::open(std::env::var("MW_TEST_ROOT").unwrap()).unwrap();
    let tools = Workstation::load().unwrap();
    let temp = tempfile::Builder::new()
        .prefix("mw-recipes")
        .tempdir_in(std::env::var("MW_TEST_STAGE").unwrap())
        .unwrap();
    let lib = Library::open(temp.path()).unwrap();
    let mut failures = vec![];
    for env in ["MW_TEST_MODEL", "MW_TEST_IMAGE", "MW_TEST_AUDIO"] {
        let chosen = src.verify(&std::env::var(env).unwrap()).unwrap();
        assert!(chosen.dependencies.is_empty());
        let item = lib
            .link(&src.path(&chosen).unwrap(), chosen.source.clone())
            .unwrap();
        let mut vertices = vec![];
        for f in recipes::supported(&item) {
            let start = std::time::Instant::now();
            match tools.convert(&lib, &item.id, f) {
                Ok(result) => {
                    let d = result.derivative.as_ref().unwrap();
                    assert_eq!(d.original_sha256, chosen.sha256);
                    assert_eq!(d.original_id, item.id);
                    assert_eq!(
                        d.target_version,
                        tools.tool(recipes::provider(f).unwrap()).unwrap().sha256
                    );
                    lib.verify(&result.id).unwrap();
                    assert!(result.bytes > 0);
                    if result.format == "glb" {
                        let model = mw_sdk::mesh::Model::load(&lib, &result).unwrap();
                        assert!(model.triangles > 0);
                        if matches!(*f, "glb" | "glb-lod50" | "glb-lod25") {
                            vertices.push(model.triangles);
                        }
                    }
                    println!(
                        "{f}: {} bytes in {:?} · triangles {:?}",
                        result.bytes,
                        start.elapsed(),
                        result.technical["triangles"].as_u64()
                    );
                }
                Err(err) => {
                    eprintln!("FAIL {f} {err}");
                    failures.push(*f);
                }
            }
        }
        if recipes::supported(&item).contains(&"glb-lod25") {
            assert_eq!(vertices.len(), 3, "missing static mesh or LOD");
            println!("Rendered triangle counts alongside all node instances {vertices:?}");
            assert!(vertices[2] < vertices[1] && vertices[1] < vertices[0]);
        }
        src.verify(&chosen.id).unwrap();
    }
    assert!(failures.is_empty(), "failed {failures:?}");
}
