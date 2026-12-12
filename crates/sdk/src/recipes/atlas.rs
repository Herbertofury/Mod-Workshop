//! Ordered, lossless sprite packing. A single-source derivative record cannot
//! describe several originals, so each immutable atlas carries its own receipt.
use super::*;
use image::{DynamicImage, ImageDecoder, ImageEncoder, RgbaImage, codecs::png};
use sha2::{Digest, Sha256};
use std::{
    cmp::Reverse,
    collections::HashSet,
    io::{Cursor, Read},
};

const SCHEMA: u32 = 1;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 16_777_216;
const PNG: &str = "atlas.png";
const JSON: &str = "atlas.json";

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Options {
    /// Maximum packed width. The output is cropped to the occupied area.
    pub width: u32,
    /// Edge extrusion per side in pixels.
    pub padding: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            width: 2048,
            padding: 2,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub key: String,
    pub image: PathBuf,
    pub manifest: PathBuf,
    pub width: u32,
    pub height: u32,
    pub frames: usize,
    pub sha256: String,
    pub dry_run: bool,
    pub reused: bool,
}
struct Product {
    report: Report,
    png: Vec<u8>,
    json: Vec<u8>,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn check_path(path: &Path) -> Result<()> {
    for entry in path.ancestors() {
        let meta = match fs::symlink_metadata(entry) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(msg(e)),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err("Atlas path includes a reparse point".into());
            }
        }
        if meta.file_type().is_symlink() {
            return Err("Atlas path includes a symlink".into());
        }
    }
    Ok(())
}

fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    check_path(path)?;
    let m = fs::symlink_metadata(path).map_err(msg)?;
    if !m.is_file() || m.len() == 0 || m.len() > max {
        return Err("Missing or oversized atlas input".into());
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    fs::File::open(path)
        .map_err(msg)?
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(msg)?;
    if bytes.len() as u64 != m.len() {
        return Err("Atlas input changed while reading".into());
    }
    Ok(bytes)
}

struct Sprite {
    id: String,
    hash: String,
    pixels: RgbaImage,
    x: u32,
    y: u32,
}
fn sprites(lib: &Library, ids: &[String], opts: Options) -> Result<Vec<Sprite>> {
    if !(1..=512).contains(&ids.len()) || !(1..=MAX_SIDE).contains(&opts.width) || opts.padding > 32
    {
        return Err("Choose 1–512 PNGs, a width of 1–8192 and 0–32 padding pixels".into());
    }
    let mut seen = HashSet::new();
    let mut remaining_pixels = MAX_PIXELS;
    let mut remaining_bytes = 256_u64 << 20;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if !seen.insert(id) {
            return Err("Select each sprite once".into());
        }
        let item = lib.get(id).map_err(msg)?;
        if item.format != "png"
            || item.source.mature
            || item.derivative.is_some()
            || item.source.rights.modification == Some(false)
            || !item.dependencies.is_empty()
            || item.bytes > 32 << 20
        {
            return Err("Select eligible standalone PNG masters of up to 32 MiB each".into());
        }
        remaining_bytes = remaining_bytes
            .checked_sub(item.bytes)
            .ok_or("Atlas inputs exceed 256 MiB")?;
        let bytes = read(&lib.path(&item).map_err(msg)?, item.bytes)?;
        if bytes.len() as u64 != item.bytes || hash(&bytes) != item.sha256 {
            return Err("Sprite changed since import".into());
        }
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(opts.width);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(96 << 20);
        let decoder = png::PngDecoder::with_limits(Cursor::new(bytes), limits).map_err(msg)?;
        if decoder.is_apng().map_err(msg)?
            || decoder.color_type().bits_per_pixel()
                > u16::from(decoder.color_type().channel_count()) * 8
        {
            return Err(
                "Animated and 16-bit PNGs need an explicit frame or precision conversion".into(),
            );
        }
        let (w, h) = decoder.dimensions();
        let border = opts.padding * 2;
        if w == 0
            || w > opts.width
            || h == 0
            || h > MAX_SIDE
            || w + border > opts.width
            || h + border > MAX_SIDE
        {
            return Err("A sprite including padding exceeds the atlas dimensions".into());
        }
        remaining_pixels = remaining_pixels
            .checked_sub(u64::from(w + border) * u64::from(h + border))
            .ok_or("Too many sprite pixels")?;
        let pixels = DynamicImage::from_decoder(decoder)
            .map_err(msg)?
            .into_rgba8();
        out.push(Sprite {
            id: item.id,
            hash: item.sha256,
            pixels,
            x: 0,
            y: 0,
        });
    }
    Ok(out)
}

// Best-fit decreasing shelves. Keep the caller's order in the manifest even
// when the largest sprite needs to be placed first.
fn pack(input: &mut [Sprite], opts: Options) -> Result<(u32, u32)> {
    let mut order: Vec<_> = input.iter_mut().collect();
    order.sort_by_key(|s| Reverse((s.pixels.height(), s.pixels.width())));
    let mut shelves: Vec<(u32, u32)> = Vec::new(); // occupied width, top
    let mut width = 0;
    let mut height = 0;
    let pad = opts.padding;
    for sprite in order {
        let w = sprite.pixels.width() + 2 * pad;
        let h = sprite.pixels.height() + 2 * pad;
        let idx = shelves
            .iter()
            .enumerate()
            .filter(|(_, (x, _))| x + w <= opts.width)
            .min_by_key(|(_, (x, _))| opts.width - x - w)
            .map(|(i, _)| i)
            .unwrap_or_else(|| {
                shelves.push((0, height));
                height += h;
                shelves.len() - 1
            });
        let (x, y) = &mut shelves[idx];
        sprite.x = *x + pad;
        sprite.y = *y + pad;
        *x += w;
        width = width.max(*x);
    }
    if height > MAX_SIDE || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Packed image exceeds 8192 px per side or 16,777,216 pixels. Adjust width or split the set.".into());
    }
    Ok((width, height))
}

fn render(lib: &Library, ids: &[String], options: Options) -> Result<Product> {
    let mut input = sprites(lib, ids, options)?;
    let (width, height) = pack(&mut input, options)?;
    let mut canvas = vec![[0u8; 4]; (width * height) as usize];
    let mut frames = Vec::with_capacity(input.len());
    let pad = options.padding;
    for Sprite {
        id,
        hash: sha256,
        pixels,
        x,
        y,
    } in input
    {
        let (w, h) = pixels.dimensions();
        let source: &[[u8; 4]] = bytemuck::cast_slice(pixels.as_raw());
        for j in 0..h + 2 * pad {
            let sy = j.saturating_sub(pad).min(h - 1);
            let row = &source[(sy * w) as usize..((sy + 1) * w) as usize];
            let start = ((y - pad + j) * width + x) as usize;
            let end = start + w as usize;
            canvas[start - pad as usize..start].fill(row[0]);
            canvas[start..end].copy_from_slice(row);
            canvas[end..end + pad as usize].fill(row[w as usize - 1]);
        }
        frames.push(json!({
            "filename":format!("{id}.png"),"frame":{"x":x,"y":y,"w":w,"h":h},
            "rotated":false,"trimmed":false,"spriteSourceSize":{"x":0,"y":0,"w":w,"h":h},
            "sourceSize":{"w":w,"h":h},"source":{"id":id,"sha256":sha256},
            "uv":[x as f64/width as f64, y as f64/height as f64, (x+w) as f64/width as f64, (y+h) as f64/height as f64]
        }));
    }
    let mut png = Vec::new();
    png::PngEncoder::new_with_quality(
        &mut png,
        png::CompressionType::Fast,
        png::FilterType::Adaptive,
    )
    .write_image(
        bytemuck::cast_slice(&canvas),
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(msg)?;
    let sha256 = hash(&png);
    let meta = json!({
        "app":"Mod Workshop","schema":SCHEMA,"format":"RGBA8888","image":PNG,
        "size":{"w":width,"h":height},"scale":"1","sha256":sha256,"options":options
    });
    // Workspace feature unification can change serde_json's object order.
    // Sort keys explicitly without reordering frames, UVs or other arrays.
    let mut document = json!({"frames":frames,"meta":meta});
    document.sort_all_objects();
    let json = serde_json::to_vec_pretty(&document).map_err(msg)?;
    let key = hash(&json);
    let base = lib.root().join("Atlases").join(&key);
    let report = Report {
        key,
        image: base.join(PNG),
        manifest: base.join(JSON),
        width,
        height,
        frames: ids.len(),
        sha256,
        dry_run: false,
        reused: false,
    };
    Ok(Product { report, png, json })
}

impl Product {
    fn check(&self, directory: &Path) -> Result<()> {
        check_path(directory)?;
        if fs::read_dir(directory).map_err(msg)?.count() != 2
            || read(&directory.join(JSON), self.json.len() as u64)? != self.json
            || read(&directory.join(PNG), self.png.len() as u64)? != self.png
        {
            return Err(
                "Atlas contents differ from the verified recipe. Existing files left in place."
                    .into(),
            );
        }
        Ok(())
    }
}

fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path).map_err(msg)?;
    file.write_all(bytes).map_err(msg)?;
    file.sync_all().map_err(msg)
}

/// Build or verify an immutable PNG with companion JSON. Dry runs do all of
/// the same input, packing and encoding work without publishing either file.
pub fn build(lib: &Library, ids: &[String], options: Options, dry_run: bool) -> Result<Report> {
    let mut product = render(lib, ids, options)?;
    let parent = lib.root().join("Atlases");
    let dest = parent.join(&product.report.key);
    check_path(&dest)?;
    product.report.dry_run = dry_run;
    if dest.try_exists().map_err(msg)? {
        product.check(&dest)?;
        product.report.reused = true;
    } else if !dry_run {
        fs::create_dir_all(&parent).map_err(msg)?;
        check_path(&parent)?;
        let stage = tempfile::Builder::new()
            .prefix(".mw-atlas-")
            .tempdir_in(&parent)
            .map_err(msg)?;
        save(&stage.path().join(PNG), &product.png)?;
        save(&stage.path().join(JSON), &product.json)?;
        product.check(stage.path())?;
        for id in ids {
            lib.verify(id).map_err(msg)?;
        }
        if let Err(e) = fs::rename(stage.path(), &dest) {
            if !dest.try_exists().map_err(msg)? {
                return Err(msg(e));
            }
            product.report.reused = true;
        }
        product.check(&dest)?;
    }
    Ok(product.report)
}

/// Rebuild from the manifest's source order and options. Only
/// the fixed filenames above are read, regardless of manifest contents.
pub fn verify(lib: &Library, key: &str) -> Result<Report> {
    if key.len() != 64
        || !key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("Expected a lowercase SHA-256 atlas key".into());
    }
    let dir = lib.root().join("Atlases").join(key);
    let bytes = read(&dir.join(JSON), 2 << 20)?;
    if hash(&bytes) != key {
        return Err("Atlas manifest digest mismatch".into());
    }
    let mut doc: Value = serde_json::from_slice(&bytes).map_err(msg)?;
    if doc["meta"]["schema"] != SCHEMA {
        return Err("Unsupported atlas schema".into());
    }
    let options = serde_json::from_value(doc["meta"]["options"].clone()).map_err(msg)?;
    let ids = doc["frames"]
        .as_array()
        .ok_or("Missing atlas frames")?
        .iter()
        .map(|f| {
            f["source"]["id"]
                .as_str()
                .map(str::to_owned)
                .ok_or("Missing sprite ID")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut product = render(lib, &ids, options)?;
    if product.report.key != key {
        // Accept early schema-1 files with insertion-ordered object keys. The
        // original key still authenticates the exact JSON bytes above. Check
        // every regenerated field, preserving the order of sprite arrays.
        doc.sort_all_objects();
        if doc != serde_json::from_slice::<Value>(&product.json).map_err(msg)? {
            return Err("Atlas inputs, settings or layout changed".into());
        }
        product.report.key = key.to_owned();
        product.report.image = dir.join(PNG);
        product.report.manifest = dir.join(JSON);
        product.json = bytes;
    }
    product.check(&dir)?;
    product.report.reused = true;
    Ok(product.report)
}
