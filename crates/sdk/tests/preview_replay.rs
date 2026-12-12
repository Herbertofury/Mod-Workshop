//! Same fixed DX12 orbit for timing a renderer change. The input is synthetic.
use mw_library::{Library, Source};
use mw_sdk::mesh::Model;
use sha2::{Digest, Sha256};
use std::fmt::Write;

#[test]
#[ignore = "Requires DX12 and an approved temporary test area"]
fn fixed_model_replay() {
    replay::<110, 36>()
}
#[test]
#[ignore = "Requires DX12 and an approved temporary test area"]
fn dense_model_replay() {
    replay::<220, 96>()
}
fn replay<const N: i32, const FRAMES: i32>() {
    let base =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/preview-evidence");
    std::fs::create_dir_all(&base).unwrap();
    let dir = tempfile::tempdir_in(&base).unwrap();
    let path = dir.path().join("test.obj");
    let lib = Library::open(dir.path().join("vault")).unwrap();
    let mut obj = String::new();
    for i in 0..=N {
        for j in 0..=N {
            let x = i as f32 * 0.05;
            let y = j as f32 * 0.05;
            writeln!(&mut obj, "v {x} {y} {}", x.sin() * y.cos()).unwrap();
        }
    }
    for i in 0..N {
        for j in 0..N {
            let n = i * (N + 1) + j + 1;
            writeln!(&mut obj, "f {n} {} {} {}", n + N + 1, n + N + 2, n + 1).unwrap();
        }
    }
    std::fs::write(&path, obj).unwrap();
    let asset = lib.import(&path, Source::default()).unwrap();
    let m = Model::load(&lib, &asset).unwrap();
    assert_eq!(m.triangles, (N * N * 2) as usize);
    let start = std::time::Instant::now();
    let mut hash = Sha256::new();
    for i in 0..FRAMES {
        let image = m
            .render(0.52 + i as f32 * 0.03, 0.32, 1.55, i % 2 == 0)
            .unwrap();
        if i % 7 == 0 {
            assert!(image.pixels().any(|p| p[3] > 0));
            hash.update(image.as_raw());
        }
    }
    println!(
        "{} triangles, {FRAMES} frames in {:?}, sampled image digest {:x}",
        m.triangles,
        start.elapsed(),
        hash.finalize()
    );
}
