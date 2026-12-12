//! Repeatable diagnostic, off by default. All paths stay inside the workspace target directory.
//! cargo test -p mw-library --test throughput -- --ignored --nocapture
use mw_library::{Library, Source};
use std::{fs, path::Path, time::Instant};

#[test]
#[ignore = "full filesystem timing run"]
fn equivalent_catalog_queries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target")
        .join("mw-library-tests");
    fs::create_dir_all(&root).unwrap();
    let scratch = tempfile::tempdir_in(root).unwrap();
    let payload = scratch.path().join("sample.obj");
    fs::write(&payload, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let path = scratch.path().join("library");
    let library = Library::open(&path).unwrap();
    let start = Instant::now();
    let mut ids = vec![];
    let count = 256;
    for i in 0..count {
        let a = library
            .import(
                &payload,
                Source {
                    title: format!("Tile {i}"),
                    source_id: i.to_string(),
                    tags: vec![format!("batch-{}", i % 16)],
                    ..Default::default()
                },
            )
            .unwrap();
        ids.push(a.id);
    }
    let ingest = start.elapsed();
    assert_eq!(library.duplicates().unwrap().len(), 1);
    drop(library);
    let start = Instant::now();
    let lib = Library::open(&path).unwrap();
    let all = lib.list().unwrap();
    let first_list = start.elapsed();
    assert_eq!(all.len(), count);
    let mut timings = vec![];
    for i in 0..100 {
        let query = format!("tag:batch-{} format:obj triangles:>0", i % 16);
        let start = Instant::now();
        let result = lib.search(&query).unwrap();
        timings.push(start.elapsed());
        let mut expected: Vec<_> = ids.iter().skip(i % 16).step_by(16).collect();
        let mut actual: Vec<_> = result.iter().map(|a| &a.id).collect();
        expected.sort();
        actual.sort();
        assert_eq!(expected, actual);
    }
    timings.sort();
    let start = Instant::now();
    for id in ids.iter().step_by(16) {
        assert_eq!(&Library::open(&path).unwrap().get(id).unwrap().id, id);
    }
    let one_record = start.elapsed() / 16;
    let start = Instant::now();
    assert_eq!(lib.rebuild().unwrap(), count);
    let rebuild = start.elapsed();
    assert_eq!(lib.list().unwrap(), all);
    println!(
        "records={count} unique_objects=1 ingest={ingest:?} first_list={first_list:?} warm_query_p50={:?} warm_query_p95={:?} open_and_get_mean={one_record:?} rebuild={rebuild:?}",
        timings[49], timings[94]
    );
}
