//! Site-link artwork. Only fixed official static URLs are eligible. Private
//! routes require a separate affirmative opt-in before any disk or HTTP access.
mod directory;

use crate::{
    Result,
    checkpoint::{private_file, write_new},
    http,
    transfer::check_staging_dir,
};
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use reqwest::{StatusCode, header};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::HashMap,
    fs,
    io::{Cursor, ErrorKind, Read},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const RAW_LIMIT: u64 = 512 << 10;
const CACHE_LIMIT: u64 = 96 << 10;
const SIDE: u32 = 128;
const GITHUB: &str = "https://github.githubassets.com/favicons/favicon.png";

struct Icon {
    id: &'static str,
    url: Cow<'static, str>,
    gate: Mutex<Option<Instant>>,
}
impl Icon {
    const fn new(id: &'static str, url: &'static str) -> Self {
        Self {
            id,
            url: Cow::Borrowed(url),
            gate: Mutex::new(None),
        }
    }
}

static PUBLIC: [Icon; 23] = [
    Icon::new("commons", "https://commons.wikimedia.org/favicon.ico"),
    Icon::new("kaykit", "https://kaylousberg.itch.io/favicon.ico"),
    Icon::new("godot-library", "https://godotengine.org/favicon.ico"),
    Icon::new("kitpile", "https://kitpile.com/static/favicon.svg"),
    Icon::new("polyhaven", "https://polyhaven.com/favicon.ico"),
    Icon::new(
        "ambientcg",
        "https://acg-media.struffelproductions.com/file/ambientCG-Web/media/icon/favicon-32x32.png",
    ),
    Icon::new("3dassets", "https://3dassets.dev/favicon.ico"),
    Icon::new("kitbitz", "https://kitbitz.art/kitbitz-favicon.png"),
    Icon::new("kenney", "https://kenney.nl/favicon.ico"),
    Icon::new("github-icons", GITHUB),
    Icon::new("huggingface", "https://huggingface.co/favicon.ico"),
    Icon::new(
        "blender",
        "https://extensions.blender.org/static/icons/favicon-32x32.e0cfac52225b.png",
    ),
    Icon::new(
        "oga-kenney",
        "https://opengameart.org/sites/all/themes/oga/opengameart2_favicon.ico",
    ),
    Icon::new(
        "blenderkit",
        "https://www.blendkit.com/static/img/blenderkit-logo-hexa_512x512.af0834c3e7f5.png",
    ),
    Icon::new("sketchfab", "https://sketchfab.com/favicon.ico"),
    Icon::new(
        "fab",
        "https://static.fab.com/static/builds/web/dist/frontend/assets/images/common/favicon/fa542c422510c7748b38c2d0ae41b8d7-v1.png",
    ),
    Icon::new(
        "quaternius",
        "https://quaternius.com/assets/images/site/favicon.ico",
    ),
    Icon::new("itch", "https://itch.io/favicon.ico"),
    Icon::new("mixamo", "https://www.mixamo.com/favicon.ico"),
    Icon::new("models-resource", directory::RESOURCE),
    Icon::new("freesound", "https://freesound.org/favicon.ico"),
    Icon::new("unity", "https://assetstore.unity.com/favicon.ico"),
    // The official help.nexusmods.com head points to this static CDN asset.
    Icon::new(
        "nexus",
        "https://d33v4339jhl8k0.cloudfront.net/docs/assets/580770479033604df51668fd/images/6311d90ac713d51da3edb0a3/Nexus-Icon-1.png",
    ),
];

static PRIVATE: [Icon; 3] = [
    Icon::new("smutbase", "https://smutba.se/favicon.ico"),
    Icon::new("open3dlab", "https://open3dlab.com/favicon.ico"),
    Icon::new("sfmlab", "https://sfmlab.com/favicon.ico"),
];

// The publisher lists ccMixter and dig.ccMixter together at
// https://www.artistechmedia.com/. Use its verified mark on timeout only.
static ARTISTECH: Icon = Icon::new("ccmixter--publisher", directory::ARTISTECH);

fn public(id: &str) -> Result<&'static Icon> {
    let key = match crate::source_id(id).unwrap_or(id) {
        // Free Sound Effects provides no favicon. Identify its actual GitHub Pages host.
        "github" | "free-sound-effects" | "superpowers" => "github-icons",
        "oga" => "oga-kenney",
        "oga-quaternius" => "quaternius",
        "freesound-loops" => "freesound",
        "sounds-resource" | "textures-resource" => "models-resource",
        key => key,
    };
    PUBLIC
        .iter()
        .find(|i| i.id == key)
        .ok_or_else(|| "Unsupported public site icon".into())
}

fn directory_origin(raw: &str) -> Option<reqwest::Url> {
    let url = http::clean_url(raw).ok()?;
    let host = url.domain()?;
    if !host.contains('.')
        || host.ends_with('.')
        || url.query().is_some()
        || [
            "localhost",
            "internal",
            "local",
            "onion",
            "test",
            "invalid",
            "example",
            "arpa",
        ]
        .contains(&host.rsplit('.').next()?)
        || PRIVATE.iter().any(|icon| {
            http::clean_url(&icon.url)
                .ok()
                .and_then(|u| u.domain().map(String::from))
                .is_some_and(|name| host == name || host.ends_with(&format!(".{name}")))
        })
    {
        return None;
    }
    Some(url)
}

fn directory_url(raw: &str) -> Option<String> {
    let mut url = directory_origin(raw)?;
    if let Some(official) = directory::artwork(url.domain()?) {
        return Some(official.to_owned());
    }
    url.set_path("/favicon.ico");
    Some(url.into())
}

// The only inputs to this allowlist are checked-in general directory rows.
// The caller supplies an ID only. Identical origins share a cache and gate.
fn account(id: &str) -> Result<&'static Icon> {
    if let Ok(row) = public(id) {
        return Ok(row);
    }
    struct Accounts {
        by_id: HashMap<&'static str, &'static str>,
        by_url: HashMap<String, Icon>,
    }
    static ACCOUNTS: OnceLock<Accounts> = OnceLock::new();
    let extra = ACCOUNTS.get_or_init(|| {
        let mut by_id = HashMap::new();
        let mut by_url = HashMap::new();
        for (key, raw) in crate::manual::public_origins() {
            if crate::check_id(key).is_err()
                || public(key).is_ok()
                || PRIVATE.iter().any(|p| p.id == key)
            {
                continue;
            }
            let Some(url) = directory_url(raw) else {
                continue;
            };
            let url = directory::publisher(key)
                .map(|(address, _)| address.to_owned())
                .unwrap_or(url);
            let group = match url.as_str() {
                // 100STYLE is a custom-domain GitHub Pages site with no separate icon.
                "https://github.com/favicon.ico" | "https://www.ianxmason.com/favicon.ico" => {
                    "github-icons"
                }
                "https://extensions.blender.org/favicon.ico"
                | "https://www.blender.org/favicon.ico" => "blender",
                _ => {
                    by_url
                        .entry(url.clone())
                        .or_insert_with(|| Icon {
                            id: key,
                            url: Cow::Owned(url),
                            gate: Mutex::new(None),
                        })
                        .id
                }
            };
            by_id.insert(key, group);
        }
        Accounts { by_id, by_url }
    });
    let key = *extra
        .by_id
        .get(id)
        .ok_or("No approved HTTPS icon for this general account")?;
    if let Ok(row) = public(key) {
        return Ok(row);
    }
    extra
        .by_url
        .values()
        .find(|icon| icon.id == key)
        .ok_or_else(|| "Unknown account icon".into())
}

/// Exact primary icon endpoint for a public provider or directory ID.
/// No directory write, DNS lookup or HTTP request.
pub fn site_icon_url(id: &str) -> Result<&'static str> {
    Ok(account(id)?.url.as_ref())
}

/// Read an existing public cache entry only. Safe for an account list.
pub fn cached_site_icon(id: &str, cache: &Path) -> Result<Option<PathBuf>> {
    let icon = account(id)?;
    with_previous_icon(id, icon, cache, cached(icon, cache))
}

fn cached(icon: &Icon, cache: &Path) -> Result<Option<PathBuf>> {
    let dir = icon.cache_dir(cache, false)?;
    if !dir.try_exists().map_err(|e| e.to_string())? {
        return Ok(None);
    }
    check_staging_dir(&dir)?;
    icon.read(&dir)
}

/// A prior release requested /favicon.ico on the account's own HTTPS
/// origin. Reconstruct only that former key, including for rows that now
/// share an icon with another account. Never contact this retired endpoint.
fn previous_origin(id: &str, current: &Icon) -> Option<Icon> {
    let (key, raw) = crate::manual::public_origins().find(|(key, _)| *key == id)?;
    let mut origin = directory_origin(raw)?;
    origin.set_path("/favicon.ico");
    if origin.as_str() == current.url.as_ref() && key == current.id {
        return None;
    }
    Some(Icon {
        id: key,
        url: Cow::Owned(origin.into()),
        gate: Mutex::new(None),
    })
}

/// Prefer the site's own verified artwork to a cached publisher fallback.
fn with_previous_icon(
    id: &str,
    current: &Icon,
    cache: &Path,
    result: Result<Option<PathBuf>>,
) -> Result<Option<PathBuf>> {
    if matches!(result, Ok(Some(_))) {
        return result;
    }
    if let Some(previous) = previous_origin(id, current)
        && let Ok(Some(path)) = cached(&previous, cache)
    {
        return Ok(Some(path));
    }
    if id == "ccmixter"
        && let Ok(Some(path)) = cached(&ARTISTECH, cache)
    {
        return Ok(Some(path));
    }
    result
}

/// Explicit, single-account operation. Never call this while populating
/// or scrolling the account list. Use cached_site_icon for passive reads.
pub fn fetch_account_icon(id: &str, cache: &Path) -> Result<PathBuf> {
    get_public(id, account(id)?, cache)
}

fn get_public(id: &str, icon: &Icon, cache: &Path) -> Result<PathBuf> {
    match with_previous_icon(id, icon, cache, icon.get(cache, false).map(Some)) {
        Ok(Some(path)) => Ok(path),
        Ok(None) => Err("Site artwork unavailable".into()),
        Err(error) if id == "ccmixter" && error == http::REQUEST_TIMEOUT => {
            ARTISTECH.get(cache, false)
        }
        Err(error) => Err(error),
    }
}

/// A bounded, decoded local PNG for source labels. Run on a worker thread.
/// The cache root must be caller-owned, with no symlinks or reparse points.
pub fn site_icon(id: &str, cache: &Path) -> Result<PathBuf> {
    get_public(id, public(id)?, cache)
}

/// Private source icons are never addressed through the public API. A false
/// opt-in prevents access even when the icon is available offline.
pub fn private_site_icon(id: &str, cache: &Path, opt_in: bool) -> Result<PathBuf> {
    if !opt_in {
        return Err("Private source icons are disabled".into());
    }
    let row = PRIVATE
        .iter()
        .find(|i| i.id == id)
        .ok_or("Unsupported private site icon")?;
    row.get(cache, true)
}

fn image_from(bytes: &[u8], format: ImageFormat, max: u32) -> Result<DynamicImage> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(max);
    limits.max_image_height = Some(max);
    limits.max_alloc = Some(16 << 20);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    let icon = reader.decode().map_err(|_| "Invalid site icon")?;
    if !(8..=max).contains(&icon.width()) || !(8..=max).contains(&icon.height()) {
        return Err("Invalid site icon dimensions".into());
    }
    let rgba = icon.to_rgba8();
    let first = rgba.get_pixel(0, 0);
    if !rgba.pixels().any(|p| p[3] >= 32) || !rgba.pixels().any(|p| p != first) {
        return Err("Empty site icon".into());
    }
    Ok(icon)
}

// Some ICO encoders combine a large PNG with legacy bitmap entries. The
// image crate may reject such a collection. Accept a single self-consistent
// embedded PNG only, checking both the directory and its own IHDR.
fn ico_png(bytes: &[u8]) -> Option<&[u8]> {
    let count = usize::from(u16::from_le_bytes(bytes.get(4..6)?.try_into().ok()?));
    if !(1..=64).contains(&count) || !bytes.starts_with(&[0, 0, 1, 0]) {
        return None;
    }
    let entries = bytes.get(6..6 + count * 16)?;
    entries
        .as_chunks::<16>()
        .0
        .iter()
        .filter_map(|row| {
            let len = usize::try_from(u32::from_le_bytes(row[8..12].try_into().ok()?)).ok()?;
            let off = usize::try_from(u32::from_le_bytes(row[12..16].try_into().ok()?)).ok()?;
            if off < 6 + entries.len() || len < 33 {
                return None;
            }
            let frame = bytes.get(off..off.checked_add(len)?)?;
            let side = |n: u8| if n == 0 { 256_u32 } else { u32::from(n) };
            if !frame.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                || frame[16..20] != side(row[0]).to_be_bytes()
                || frame[20..24] != side(row[1]).to_be_bytes()
            {
                return None;
            }
            Some((side(row[0]) * side(row[1]), frame))
        })
        .max_by_key(|(area, _)| *area)
        .map(|(_, frame)| frame)
}

fn render(bytes: &[u8]) -> Result<(Vec<u8>, (u32, u32))> {
    if bytes.len() as u64 > RAW_LIMIT {
        return Err("Oversized site icon".into());
    }
    let format = image::guess_format(bytes).map_err(|_| "Unsupported site artwork")?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Ico | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err("Expected a static raster site icon".into());
    }
    let original = image_from(bytes, format, 1024).or_else(|err| {
        let Some(frame) = ico_png(bytes) else {
            return Err(err);
        };
        image_from(frame, ImageFormat::Png, 256)
    })?;
    let input = (original.width(), original.height());
    let scaled = if input.0.max(input.1) > SIDE {
        original.resize(SIDE, SIDE, image::imageops::FilterType::Lanczos3)
    } else {
        original
    };
    let mut output = Cursor::new(Vec::new());
    // Strip metadata and secondary frames. Preserve the provider's alpha.
    DynamicImage::ImageRgba8(scaled.to_rgba8())
        .write_to(&mut output, ImageFormat::Png)
        .map_err(|_| "Unable to encode site icon")?;
    let png = output.into_inner();
    if png.len() as u64 > CACHE_LIMIT {
        return Err("Rendered site icon exceeds the cache budget".into());
    }
    image_from(&png, ImageFormat::Png, SIDE)?;
    Ok((png, input))
}

fn directory(dir: &Path) -> Result<()> {
    if dir.as_os_str().is_empty()
        || dir
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("Expected an explicit icon cache directory".into());
    }
    let path = std::path::absolute(dir).map_err(|e| e.to_string())?;
    let mut missing = vec![];
    for ancestor in path.ancestors() {
        if ancestor.try_exists().map_err(|e| e.to_string())? {
            check_staging_dir(ancestor)?;
            break;
        }
        missing.push(ancestor);
    }
    for next in missing.into_iter().rev() {
        match fs::create_dir(next) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.to_string()),
        }
        check_staging_dir(next)?;
    }
    Ok(())
}

impl Icon {
    fn fetch(&self) -> Result<(Vec<u8>, (u32, u32))> {
        let url = http::clean_url(&self.url)?;
        let response = http::client()?
            .get(url)
            .timeout(Duration::from_secs(8))
            .header(
                header::ACCEPT,
                "image/png,image/x-icon,image/vnd.microsoft.icon,image/jpeg,image/webp,image/svg+xml",
            )
            .header(header::ACCEPT_ENCODING, "identity")
            .send()
            .map_err(http::request_error)?;
        let mime = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|s| s.to_str().ok())
            .and_then(|s| s.split(';').next())
            .map(str::trim)
            .unwrap_or_default();
        let vector = mime == "image/svg+xml" && self.url.ends_with(".svg");
        let binary_icon =
            mime == "application/octet-stream" && self.url == "https://www.fmod.com/favicon.ico";
        if response.status() != StatusCode::OK
            || !vector
                && !binary_icon
                && !matches!(
                    mime,
                    "image/png"
                        | "image/x-icon"
                        | "image/vnd.microsoft.icon"
                        | "image/ico"
                        | "image/webp"
                        | "image/jpeg"
                )
        {
            return Err(format!(
                "Site icon unavailable (HTTP {})",
                response.status().as_u16()
            ));
        }
        let raw = http::bounded_bytes(response, RAW_LIMIT)?;
        if let Some((url, digest)) = directory::publisher(self.id)
            && (self.url != url || format!("{:x}", Sha256::digest(&raw)) != digest)
        {
            return Err("Publisher artwork changed since review".into());
        }
        if vector {
            return render(&crate::svg::site_preview(&self.url, &raw)?);
        }
        if binary_icon && !raw.starts_with(&[0, 0, 1, 0]) {
            return Err("Expected an ICO signature".into());
        }
        render(&raw)
    }

    fn file_name(&self, bytes: &[u8]) -> String {
        let mut hash = Sha256::new();
        hash.update(self.url.as_bytes());
        hash.update([0]);
        hash.update(bytes);
        format!("{:x}.png", hash.finalize())
    }

    fn read(&self, dir: &Path) -> Result<Option<PathBuf>> {
        let mut entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
        let Some(entry) = entries.next() else {
            return Ok(None);
        };
        let path = entry.map_err(|e| e.to_string())?.path();
        if entries.next().is_some() {
            return Err("Unrecognized files in site icon cache".into());
        }
        let mut bytes = vec![];
        private_file(&path, false)
            .map_err(|_| "Expected a private regular PNG in the site icon cache")?
            .take(CACHE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Failed to read the site icon cache")?;
        if bytes.len() as u64 > CACHE_LIMIT || path != dir.join(self.file_name(&bytes)) {
            return Err("Site icon cache checksum mismatch".into());
        }
        image_from(&bytes, ImageFormat::Png, SIDE)?;
        Ok(Some(path))
    }

    fn cache_dir(&self, cache: &Path, private: bool) -> Result<PathBuf> {
        if cache.as_os_str().is_empty()
            || cache
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            return Err("Choose a site icon cache folder".into());
        }
        Ok(cache
            .join(if private {
                "private-site-icons-v1"
            } else {
                "site-icons-v1"
            })
            .join(self.id))
    }
    fn get(&self, cache: &Path, private: bool) -> Result<PathBuf> {
        let mut failed = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        let dir = self.cache_dir(cache, private)?;
        directory(&dir)?;
        if let Some(path) = self.read(&dir)? {
            return Ok(path);
        }
        if failed.is_some_and(|at| at.elapsed() < Duration::from_secs(900)) {
            return Err("Site icon unavailable. Retry later".into());
        }
        let (png, _) = self.fetch().inspect_err(|_| {
            *failed = Some(Instant::now());
        })?;
        *failed = None;
        let path = dir.join(self.file_name(&png));
        if let Err(e) = write_new(&path, &png)
            && !path.is_file()
        {
            return Err(e);
        }
        self.read(&dir)?
            .ok_or_else(|| "Unable to save site artwork".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> tempfile::TempDir {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target");
        tempfile::tempdir_in(root).unwrap()
    }

    #[test]
    fn directory_reads_are_offline_and_cannot_supply_a_host() {
        let temp = temp();
        let cache = temp.path().join("never-created");
        let mut origins = std::collections::HashSet::new();
        let mut ids = 0;
        for (key, url) in crate::manual::public_origins() {
            if url.starts_with("http://") {
                assert!(site_icon_url(key).is_err());
                continue;
            }
            let address = site_icon_url(key).unwrap_or_else(|reason| panic!("{key} {reason}"));
            let parsed = http::clean_url(address).unwrap();
            assert!(parsed.query().is_none());
            if public(key).is_err()
                && !matches!(
                    parsed.host_str(),
                    Some("github.githubassets.com" | "extensions.blender.org")
                )
            {
                let source = http::clean_url(url).unwrap();
                if let Some((official, digest)) = directory::publisher(key) {
                    assert_eq!(address, official);
                    assert_eq!(digest.len(), 64);
                    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
                    assert!(directory_url(address).is_some());
                } else if let Some(official) = directory::artwork(source.domain().unwrap()) {
                    assert_eq!(address, official);
                    assert!(directory_url(address).is_some());
                } else {
                    assert_eq!(parsed.path(), "/favicon.ico");
                    assert_eq!(parsed.host_str(), source.host_str());
                }
            }
            assert_eq!(cached_site_icon(key, &cache).unwrap(), None);
            origins.insert(address);
            ids += 1;
        }
        assert!(ids > 250);
        assert!(site_icon_url(ARTISTECH.id).is_err());
        assert!(fetch_account_icon(ARTISTECH.id, &cache).is_err());
        for site in ["models-resource", "sounds-resource", "textures-resource"] {
            assert_eq!(site_icon_url(site).unwrap(), directory::RESOURCE);
            assert_eq!(public(site).unwrap().id, "models-resource");
        }
        for private in &PRIVATE {
            assert!(cached_site_icon(private.id, &cache).is_err());
            assert!(fetch_account_icon(private.id, &cache).is_err());
            assert!(directory_url(&private.url).is_none());
        }
        for supplied in [
            "https://example.org/",
            "../site",
            "127.0.0.1",
            "localhost",
            "git+ssh",
        ] {
            assert!(fetch_account_icon(supplied, &cache).is_err());
        }
        for raw in [
            "http://example.org",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://www.example.local/",
            "https://test.example.org/?d=tracking",
        ] {
            assert!(directory_url(raw).is_none(), "{raw}");
        }
        assert!(!cache.exists());
        eprintln!(
            "{ids} general account IDs with {} unique checked HTTPS endpoints, no network activity",
            origins.len()
        );
    }

    #[test]
    #[ignore = "checks only reviewed alternate icon paths for general accounts"]
    fn reviewed_account_artwork_renders() {
        let temp = temp();
        let mut seen = std::collections::HashSet::new();
        let mut selected = vec![];
        let subset = std::env::var("MW_ICON_TEST_IDS").ok();
        for (key, url) in crate::manual::public_origins() {
            if subset
                .as_ref()
                .is_some_and(|ids| !ids.split(',').any(|s| s == key))
            {
                continue;
            }
            let Ok(source) = http::clean_url(url) else {
                continue;
            };
            if directory::artwork(source.domain().unwrap_or_default()).is_none()
                && directory::publisher(key).is_none()
                && !matches!(key, "blender-materials" | "fmod" | "boom")
            {
                continue;
            }
            if seen.insert(site_icon_url(key).unwrap()) {
                selected.push(key);
            }
        }
        assert!(!selected.is_empty() && (subset.is_some() || selected.len() >= 50));
        let mut failures = vec![];
        let temp = &temp;
        for batch in selected.chunks(6) {
            std::thread::scope(|s| {
                let workers = batch
                    .iter()
                    .map(|&key| {
                        (
                            key,
                            s.spawn(move || {
                                let path = fetch_account_icon(key, temp.path())?;
                                let dims = image::image_dimensions(&path).unwrap();
                                let address =
                                    if path.starts_with(ARTISTECH.cache_dir(temp.path(), false)?) {
                                        ARTISTECH.url.as_ref()
                                    } else {
                                        site_icon_url(key)?
                                    };
                                assert_eq!(cached_site_icon(key, temp.path()).unwrap(), Some(path));
                                eprintln!("{key} {dims:?} {address}");
                                Ok::<(), String>(())
                            }),
                        )
                    })
                    .collect::<Vec<_>>();
                for (key, worker) in workers {
                    if let Err(error) = worker.join().unwrap() {
                        failures.push(format!("{key} {error}"));
                    }
                }
            });
        }
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    #[ignore = "checks one explicitly selected general directory icon"]
    fn one_general_icon_by_explicit_id() {
        let temp = temp();
        let id = "blender-studio";
        assert_eq!(
            site_icon_url(id).unwrap(),
            "https://studio.blender.org/favicon.ico"
        );
        assert!(site_icon(id, temp.path()).is_err());
        assert_eq!(cached_site_icon(id, temp.path()).unwrap(), None);
        let icon = fetch_account_icon(id, temp.path()).unwrap();
        assert_eq!(image::image_dimensions(&icon).unwrap(), (48, 48));
        assert_eq!(cached_site_icon(id, temp.path()).unwrap(), Some(icon));
        assert_eq!(
            fs::read_dir(temp.path().join("site-icons-v1"))
                .unwrap()
                .count(),
            1
        );
    }

    #[test]
    fn private_icons_require_explicit_consent_even_for_cache_hits() {
        let temp = temp();
        let cache = temp.path().join("new");
        for id in crate::sources() {
            assert!(site_icon_url(&id).is_ok());
        }
        for site in crate::manual_sources() {
            assert!(site_icon_url(&site.id).is_ok(), "{}", site.id);
        }
        for private in &PRIVATE {
            assert!(site_icon_url(private.id).is_err());
            assert!(site_icon(private.id, &cache).is_err());
            assert!(private_site_icon(private.id, &cache, false).is_err());
        }
        assert!(site_icon("https://unknown.invalid/favicon.ico", &cache).is_err());
        assert!(!cache.exists());
        let d = cache.join("private-site-icons-v1").join(PRIVATE[0].id);
        directory(&d).unwrap();
        let mut p = DynamicImage::new_rgba8(16, 16).into_rgba8();
        p.put_pixel(8, 8, image::Rgba([255; 4]));
        let mut bytes = Cursor::new(Vec::new());
        p.write_to(&mut bytes, ImageFormat::Png).unwrap();
        let path = d.join(PRIVATE[0].file_name(bytes.get_ref()));
        fs::write(&path, bytes.get_ref()).unwrap();
        assert!(private_site_icon(PRIVATE[0].id, &cache, false).is_err());
        assert_eq!(
            private_site_icon(PRIVATE[0].id, &cache, true).unwrap(),
            path
        );
        fs::write(&path, b"bad").unwrap();
        assert!(private_site_icon(PRIVATE[0].id, &cache, true).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"bad");
    }

    fn sample_cache(icon: &Icon, cache: &Path) -> (PathBuf, Vec<u8>) {
        let directory_path = icon.cache_dir(cache, false).unwrap();
        directory(&directory_path).unwrap();
        let mut bytes = Cursor::new(Vec::new());
        let mut png = image::RgbaImage::new(32, 32);
        png.put_pixel(16, 16, image::Rgba([255; 4]));
        png.write_to(&mut bytes, ImageFormat::Png).unwrap();
        let path = directory_path.join(icon.file_name(bytes.get_ref()));
        write_new(&path, bytes.get_ref()).unwrap();
        (path, bytes.into_inner())
    }

    #[test]
    fn reviewed_publisher_cache_only_fills_the_matching_missing_site() {
        let temp = temp();
        let cache = temp.path();
        let (secondary, _) = sample_cache(&ARTISTECH, cache);
        assert_eq!(
            cached_site_icon("ccmixter", cache).unwrap(),
            Some(secondary)
        );
        assert_eq!(cached_site_icon("openpixel", cache).unwrap(), None);
        assert!(cached_site_icon(ARTISTECH.id, cache).is_err());
        let prior = Icon::new("ccmixter", "https://ccmixter.org/favicon.ico");
        let (previous, _) = sample_cache(&prior, cache);
        assert_eq!(cached_site_icon("ccmixter", cache).unwrap(), Some(previous));
        let refreshed = cache.join("refreshed");
        sample_cache(&ARTISTECH, &refreshed);
        let (primary, _) = sample_cache(account("ccmixter").unwrap(), &refreshed);
        assert_eq!(
            cached_site_icon("ccmixter", &refreshed).unwrap(),
            Some(primary)
        );
    }

    #[test]
    fn shared_endpoint_preserves_the_previous_site_without_cross_account_reads() {
        let temp = temp();
        let cache = temp.path();
        let key = "blender-materials";
        let prior = Icon::new(key, "https://www.blender.org/favicon.ico");
        assert_eq!(account(key).unwrap().id, "blender");
        let (previous, _) = sample_cache(&prior, cache);
        assert_eq!(cached_site_icon(key, cache).unwrap(), Some(previous));
        assert_eq!(cached_site_icon("blender", cache).unwrap(), None);
    }

    #[test]
    fn verified_previous_origin_survives_endpoint_change_without_network() {
        let temp = temp();
        let cache = temp.path();
        let key = "buymeacoffee";
        let previous = Icon::new(key, "https://www.buymeacoffee.com/favicon.ico");
        let (path, bytes) = sample_cache(&previous, cache);
        assert_ne!(site_icon_url(key).unwrap(), previous.url.as_ref());
        assert_eq!(cached_site_icon(key, cache).unwrap(), Some(path.clone()));
        assert_eq!(fetch_account_icon(key, cache).unwrap(), path);
        assert_eq!(cached_site_icon("openpixel", cache).unwrap(), None);
        let other = path
            .with_file_name(Icon::new(key, "https://example.org/favicon.ico").file_name(&bytes));
        fs::rename(path, &other).unwrap();
        assert!(cached_site_icon(key, cache).is_err());
        assert!(fetch_account_icon(key, cache).is_err());
        assert_eq!(fs::read(other).unwrap(), bytes);
    }

    #[test]
    fn ico_subimage_must_match_the_directory() {
        let mut output = Cursor::new(Vec::new());
        let mut img = DynamicImage::new_rgba8(48, 48).into_rgba8();
        img.put_pixel(30, 30, image::Rgba([255; 4]));
        img.write_to(&mut output, ImageFormat::Png).unwrap();
        let png = output.into_inner();
        let mut ico = vec![0, 0, 1, 0, 1, 0, 48, 48, 0, 0, 1, 0, 32, 0];
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&22_u32.to_le_bytes());
        ico.extend_from_slice(&png);
        assert_eq!(ico_png(&ico), Some(png.as_slice()));
        assert_eq!(ico_png(&ico[..ico.len() - 1]), None);
        ico[6] = 16;
        assert_eq!(ico_png(&ico), None);
        ico[6] = 48;
        ico[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(ico_png(&ico), None);
    }

    #[test]
    fn rejects_invisible_nonimage_and_oversized_art() {
        let empty = DynamicImage::new_rgba8(16, 16);
        let mut bytes = Cursor::new(vec![]);
        empty.write_to(&mut bytes, ImageFormat::Png).unwrap();
        assert!(render(bytes.get_ref()).is_err());
        assert!(render(b"<html>not an icon</html>").is_err());
        assert!(render(&vec![0; RAW_LIMIT as usize + 1]).is_err());
    }

    #[test]
    #[ignore = "requires explicit opt-in to the three fixed private site favicon paths"]
    fn private_site_icon_paths_only() {
        if std::env::var("MW_PRIVATE_ICON_TEST_OPT_IN").as_deref() != Ok("yes") {
            return;
        }
        let temp = temp();
        for icon in &PRIVATE {
            let (bytes, dimensions) = icon.fetch().unwrap();
            let dir = temp.path().join("private-site-icons-v1").join(icon.id);
            directory(&dir).unwrap();
            write_new(&dir.join(icon.file_name(&bytes)), &bytes).unwrap();
            assert!(private_site_icon(icon.id, temp.path(), false).is_err());
            let path = private_site_icon(icon.id, temp.path(), true).unwrap();
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert!(site_icon(icon.id, temp.path()).is_err());
            eprintln!(
                "{} {} raw={dimensions:?} cached={:?} bytes={}",
                icon.id,
                icon.url,
                image::image_dimensions(&path).unwrap(),
                bytes.len()
            );
        }
    }

    #[test]
    #[ignore = "fetches fixed official public site icons only"]
    fn public_site_icons_render_and_persist() {
        let temp = temp();
        let mut failures = vec![];
        std::thread::scope(|s| {
            let workers = PUBLIC
                .iter()
                .map(|icon| {
                    (
                        icon,
                        s.spawn(|| {
                            let (png, raw) = icon.fetch()?;
                            let path = temp.path().join("site-icons-v1").join(icon.id);
                            directory(&path)?;
                            write_new(&path.join(icon.file_name(&png)), &png)?;
                            let cached = site_icon(icon.id, temp.path())?;
                            assert_eq!(fs::read(&cached).unwrap(), png);
                            let dims = image::image_dimensions(&cached).unwrap();
                            eprintln!(
                                "{} {} raw={:?} cached={dims:?} bytes={}",
                                icon.id,
                                icon.url,
                                raw,
                                png.len()
                            );
                            Ok::<(), String>(())
                        }),
                    )
                })
                .collect::<Vec<_>>();
            for (icon, t) in workers {
                if let Err(err) = t.join().unwrap() {
                    failures.push(format!("{} {err}", icon.id));
                }
            }
        });
        assert!(failures.is_empty(), "{failures:?}");
    }
}
