//! Bounded derivative cache. Never load remote URLs supplied in local manifests.
use super::*;
use image::{DynamicImage, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::io::Cursor;
mod document;
mod media;
mod panorama;
mod video;
mod waveform;
pub use media::{Media, Settings};
fn redirected(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}
fn cache_path(root: &Path, key: &str) -> Result<PathBuf> {
    let dir = root.join(".modworkshop").join("thumbs-v1");
    for p in dir.ancestors().take(3) {
        match p.symlink_metadata() {
            Ok(m) if !m.is_dir() || redirected(&m) => {
                return Err("Preview cache requires a regular directory".into());
            }
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(msg(e)),
            _ => {}
        }
    }
    fs::create_dir_all(&dir).map_err(msg)?;
    let file = dir.join(format!("{:x}.png", Sha256::digest(key.as_bytes())));
    if file
        .symlink_metadata()
        .is_ok_and(|m| !m.is_file() || redirected(&m))
    {
        return Err("Unexpected preview cache entry".into());
    }
    Ok(file)
}
fn poster(root: &Path, a: &Asset) -> Result<PathBuf> {
    cache_path(root, &format!("poster-v1-{}-{}", a.id, a.sha256))
}
fn remember(lib: &Library, a: &Asset, m: &Media) -> Result<()> {
    let path = poster(lib.root(), a)?;
    if !path.is_file() {
        cache(
            &path,
            &DynamicImage::ImageRgba8(m.render(&Settings::default())?),
        )?
    }
    Ok(())
}
pub fn thumbnail(
    root: &Path,
    key: &str,
    read: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<PathBuf> {
    let file = cache_path(root, key)?;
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
    // Reuse the first frame from a person's explicit request. A gallery scan never starts
    // an editor or video decoder for a cold cache.
    if Media::document(&a.format) || Media::video(&a.format) {
        let saved = poster(root, a)?;
        if saved.is_file() {
            return Ok(saved);
        }
        if Media::video(&a.format)
            || a.format == "tcraft" && a.technical["builtin_mesh"].is_string()
        {
            return Err("Open the interactive preview to generate a poster image".into());
        }
    }
    let model = crate::mesh::Model::supports(&a.format);
    if model || matches!(a.format.as_str(), "hdr" | "exr") || Media::audio(&a.format) {
        let path = cache_path(root, &format!("media-v3-{}-{}", a.id, a.sha256))?;
        if path.is_file() {
            return Ok(path);
        }
        let lib = Library::open(root).map_err(msg)?;
        let image = if model {
            crate::mesh::Model::load(&lib, a)?.render_view(&crate::mesh::View::default())?
        } else {
            Media::load(&lib, a)?.render(&Settings::default())?
        };
        cache(&path, &DynamicImage::ImageRgba8(image))?;
        return Ok(path);
    }
    thumbnail(root, &a.sha256, || {
        let l = Library::open(root).map_err(msg)?;
        if a.format == "svg" && a.bytes <= 4 << 20 {
            let asset = l.verify(&a.id).map_err(msg)?;
            return online::svg_preview(&fs::read(l.path(&asset).map_err(msg)?).map_err(msg)?);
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
    if a.source == "kaykit" {
        let path = cache_path(
            root,
            &format!("embedded-v1-{key}-{}", a.version.as_deref().unwrap_or("")),
        )?;
        if !path.is_file() {
            let model = crate::mesh::Model::from_embedded_glb(online::glb_preview(a)?)?;
            let image = model.render_view(&crate::mesh::View::default())?;
            cache(&path, &DynamicImage::ImageRgba8(image))?;
        }
        return Ok(path);
    }
    thumbnail(root, &key, || online::preview(a))
}
pub fn trim(root: &Path) -> io::Result<()> {
    let dir = root.join(".modworkshop").join("thumbs-v1");
    if !dir.is_dir()
        || dir
            .ancestors()
            .take(3)
            .any(|p| p.symlink_metadata().map_or(true, |m| redirected(&m)))
    {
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
