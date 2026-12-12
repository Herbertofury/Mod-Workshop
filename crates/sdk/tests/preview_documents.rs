//! Explicit rendering of generated project documents using the checked local workstation.
use mw_library::{Library, Source};
use mw_sdk::{
    preview::{Media, Settings},
    tools::Workstation,
};
use std::{fs, path::PathBuf};
#[test]
#[ignore = "Requires generated .pcraft and .tcraft samples and local registered applications"]
fn checked_document_renders_preserve_sources_and_remove_scratch() {
    let root = PathBuf::from(std::env::var_os("MW_FORMAT_PROBES").unwrap());
    let dir = tempfile::tempdir_in(&root).unwrap();
    let lib = Library::open(dir.path().join("docs")).unwrap();
    let tools = Workstation::load().unwrap();
    let import = |name: &str| lib.import(&root.join(name), Source::default()).unwrap();
    let pixel = import("pixel.pcraft");
    let layers = import("layers.pcraft");
    let photo = Media::load_document(&lib, &pixel, &Workstation::default()).unwrap();
    let flat = Media::load_document(&lib, &layers, &tools).unwrap();
    let saved = photo.render(&Settings::default()).unwrap();
    let rebuilt = flat.render(&Settings::default()).unwrap();
    println!(
        "Saved composite {:?}, reconstructed {:?}",
        saved.dimensions(),
        rebuilt.dimensions()
    );
    assert!(saved == rebuilt);
    let flat_poster = mw_sdk::preview::local(lib.root(), &layers).unwrap();
    assert!(image::open(flat_poster).unwrap().into_rgba8() == rebuilt);
    let unsupported = import("unsupported.tcraft");
    let result = lib.document_preview_input(&unsupported);
    assert!(result.is_err());
    for name in ["cube.tcraft", "paint.tcraft", "panel.tcraft"] {
        let a = import(name);
        if a.technical["builtin_mesh"].is_string() {
            assert!(mw_sdk::preview::local(lib.root(), &a).is_err())
        }
        let image = |m: Media| m.render(&Settings::default()).unwrap();
        let first = image(
            Media::load_document(&lib, &a, &tools)
                .unwrap_or_else(|e| panic!("{name} initial render: {e}")),
        );
        let second = image(Media::load_document_view(&lib, &a, &tools, 1.5, -0.45, false).unwrap());
        let uv = image(Media::load_document_view(&lib, &a, &tools, 1.5, -0.45, true).unwrap());
        assert_eq!(first.dimensions(), (640, 640));
        assert!(first != second);
        assert!(uv != second);
        let poster = mw_sdk::preview::local(lib.root(), &a).unwrap();
        assert!(image::open(poster).unwrap().into_rgba8() == first);
        assert_eq!(lib.verify(&a.id).unwrap().sha256, a.sha256);
        println!("Rendered {name} twice with different angles plus UV");
    }
    for a in [pixel, layers] {
        assert_eq!(lib.verify(&a.id).unwrap().sha256, a.sha256)
    }
    assert!(
        !fs::read_dir(lib.root().join(".modworkshop"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".document-"))
    )
}
