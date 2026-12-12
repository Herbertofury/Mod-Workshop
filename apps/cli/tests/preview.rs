use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn cli() -> Command {
    if std::env::var("CLI_ANYTHING_FORCE_INSTALLED").as_deref() == Ok("1") {
        Command::new("mw")
    } else {
        Command::new(env!("CARGO_BIN_EXE_mw"))
    }
}
fn call(args: &[&str]) -> Output {
    cli().args(args).arg("--json").output().unwrap()
}
fn good(args: &[&str]) -> Value {
    let output = call(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
#[test]
fn real_cli_preview_bundle_roundtrip() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("collection");
    let root = root.to_str().unwrap();
    let mut ids = vec![];
    for red in [17, 25] {
        let path = t.path().join(format!("texture{red}.png"));
        image::RgbaImage::from_pixel(92, 56, image::Rgba([red, 84, 66, 255]))
            .save(&path)
            .unwrap();
        let v = good(&["library", "--root", root, "import", path.to_str().unwrap()]);
        ids.push(v["id"].as_str().unwrap().to_owned());
    }
    let (id, second) = (&ids[0], &ids[1]);
    let read = ["preview", "--root", root, "latest", id];
    assert!(!call(&read).status.success());
    let view = good(&["preview", "--root", root, "capture", id]);
    let file = Path::new(view["_bundle_dir"].as_str().unwrap()).join("artifacts/hero.png");
    let png = image::open(&file).unwrap().into_rgba8();
    assert_eq!(png.dimensions(), (92, 56));
    assert_eq!(png.get_pixel(21, 37).0, [17, 84, 66, 255]);
    eprintln!(
        "Real preview {} ({} bytes)",
        file.display(),
        file.metadata().unwrap().len()
    );
    let time = file.metadata().unwrap().modified().unwrap();
    assert_eq!(good(&read), view);
    assert_eq!(time, file.metadata().unwrap().modified().unwrap());
    assert!(
        !call(&["preview", "--root", root, "latest", second])
            .status
            .success()
    );
    let diff = good(&["preview", "--root", root, "diff", id, second]);
    assert_eq!(
        diff["manifest"]["metrics"]["changed_preview_pixels"],
        92 * 56
    );
    let buf = Path::new(diff["_bundle_dir"].as_str().unwrap()).join("artifacts/difference.png");
    assert_eq!(
        image::open(buf).unwrap().into_rgba8().get_pixel(10, 10).0,
        [8, 0, 0, 255]
    );
    fs::write(file, "damaged").unwrap();
    assert!(!call(&read).status.success());
}
