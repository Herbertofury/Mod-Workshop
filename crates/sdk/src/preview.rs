//! Bounded derivative cache. Never load remote URLs supplied in local manifests.
use super::*;
use image::{DynamicImage, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::io::Cursor;
pub fn thumbnail(
    root: &Path,
    key: &str,
    read: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<PathBuf> {
    let dir = root.join(".modworkshop").join("thumbs-v1");
    fs::create_dir_all(&dir).map_err(msg)?;
    let file = dir.join(format!("{:x}.png", Sha256::digest(key.as_bytes())));
    if file.is_file() {
        return Ok(file);
    }
    let data = read()?;
    if data.len() > 96 * 1024 * 1024 {
        return Err("Preview exceeds memory budget".into());
    }
    let mut reader = ImageReader::new(Cursor::new(&data))
        .with_guessed_format()
        .map_err(msg)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let image = reader.decode().map_err(msg)?;
    let thumb = if image.width() > 720 || image.height() > 720 {
        image.thumbnail(720, 720)
    } else {
        image
    };
    cache(&file, &thumb)?;
    Ok(file)
}
fn cache(path: &Path, image: &DynamicImage) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(msg)?;
    image.write_to(&mut f, ImageFormat::Png).map_err(msg)?;
    f.flush().map_err(msg)?;
    f.persist(path).map_err(msg)?;
    Ok(())
}
pub fn local(root: &Path, a: &Asset) -> Result<PathBuf> {
    thumbnail(root, &a.sha256, || {
        let l = Library::open(root).map_err(msg)?;
        if crate::mesh::Model::supports(&a.format) {
            let model = crate::mesh::Model::load(&l, a)?;
            let frame = model.render(0.52, 0.32, 1.55, false)?;
            let mut stream = Cursor::new(Vec::new());
            frame.write_to(&mut stream, ImageFormat::Png).map_err(msg)?;
            return Ok(stream.into_inner());
        }
        if a.format == "svg" && a.bytes <= 4 << 20 {
            let asset = l.verify(&a.id).map_err(msg)?;
            return online::svg_preview(&fs::read(l.path(&asset).map_err(msg)?).map_err(msg)?);
        }
        if matches!(a.format.as_str(), "ogg" | "wav") && a.bytes <= 4 << 20 {
            let asset = l.verify(&a.id).map_err(msg)?;
            return online::waveform(&fs::read(l.path(&asset).map_err(msg)?).map_err(msg)?);
        }
        let p = l.preview_path(a).map_err(msg)?.ok_or("No image preview")?;
        if fs::metadata(&p).map_err(msg)?.len() > 96 << 20 {
            return Err("Large file".into());
        }
        fs::read(p).map_err(msg)
    })
}
pub fn remote(root: &Path, a: &online::RemoteAsset) -> Result<PathBuf> {
    let key = format!(
        "{}:{}:{}",
        a.source,
        a.id,
        a.preview_url.as_deref().unwrap_or("")
    );
    thumbnail(root, &key, || online::preview(a))
}
pub fn trim(root: &Path) -> io::Result<()> {
    let dir = root.join(".modworkshop").join("thumbs-v1");
    if !dir.is_dir() || dir.symlink_metadata()?.file_type().is_symlink() {
        return Ok(());
    }
    let mut entries = vec![];
    let mut total = 0;
    for f in fs::read_dir(dir)?.flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if !f.file_type()?.is_file()
            || !n.ends_with(".png")
            || n.len() != 68
            || !n.as_bytes()[..64].iter().all(u8::is_ascii_hexdigit)
        {
            continue;
        }
        let m = f.metadata()?;
        total += m.len();
        entries.push((m.modified()?, m.len(), f.path()));
    }
    entries.sort_unstable();
    for (_, size, path) in entries {
        if total <= 256 << 20 {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= size
        }
    }
    Ok(())
}
