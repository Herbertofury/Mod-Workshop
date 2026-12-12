//! Build the Windows shell and GPUI icon from one editable vector source.
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Tree},
};
use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=mark.svg");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = dir.join("workshop.ico");
    let tree = Tree::from_data(include_bytes!("mark.svg"), &Options::default()).unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for w in sizes {
        let mut pixmap = Pixmap::new(w, w).unwrap();
        let scale = w as f32 / tree.size().width();
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let png = pixmap.encode_png().unwrap();
        header.extend([w as u8, w as u8, 0, 0, 1, 0, 32, 0]);
        header.extend((png.len() as u32).to_le_bytes());
        header.extend(((6 + sizes.len() * 16 + data.len()) as u32).to_le_bytes());
        data.extend(png);
    }
    header.extend(data);
    fs::write(&icon, header).unwrap();
    let rc = dir.join("workshop.rc");
    fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
