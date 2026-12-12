//! Site-link artwork. Only fixed official static URLs are eligible. Private
//! routes require a separate affirmative opt-in before any disk or HTTP access.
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

static PUBLIC: [Icon; 21] = [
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
    Icon::new(
        "models-resource",
        "https://models.spriters-resource.com/favicon.ico",
    ),
    Icon::new(
        "sounds-resource",
        "https://sounds.spriters-resource.com/favicon.ico",
    ),
    Icon::new(
        "textures-resource",
        "https://textures.spriters-resource.com/favicon.ico",
    ),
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

fn public(id: &str) -> Result<&'static Icon> {
    let key = match crate::source_id(id).unwrap_or(id) {
        // Free Sound Effects provides no favicon. Identify its actual GitHub Pages host.
        "github" | "free-sound-effects" => "github-icons",
        "oga" => "oga-kenney",
        "freesound-loops" => "freesound",
        key => key,
    };
    PUBLIC
        .iter()
        .find(|i| i.id == key)
        .ok_or_else(|| "Unsupported public site icon".into())
}

fn directory_url(raw: &str) -> Option<String> {
    let mut url = http::clean_url(raw).ok()?;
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
            let group = match url.as_str() {
                "https://github.com/favicon.ico" => "github-icons",
                "https://extensions.blender.org/favicon.ico" => "blender",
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

/// Exact official icon endpoint for a public provider or directory ID.
/// No directory write, DNS lookup or HTTP request.
pub fn site_icon_url(id: &str) -> Result<&'static str> {
    Ok(account(id)?.url.as_ref())
}

/// Read an existing public cache entry only. Safe for an account list.
pub fn cached_site_icon(id: &str, cache: &Path) -> Result<Option<PathBuf>> {
    let icon = account(id)?;
    let dir = icon.cache_dir(cache, false)?;
    if !dir.try_exists().map_err(|e| e.to_string())? {
        return Ok(None);
    }
    check_staging_dir(&dir)?;
    icon.read(&dir)
}

/// Explicit, single-account operation. Never call this while populating
/// or scrolling the account list. Use cached_site_icon for passive reads.
pub fn fetch_account_icon(id: &str, cache: &Path) -> Result<PathBuf> {
    account(id)?.get(cache, false)
}

/// A bounded, decoded local PNG for source labels. Run on a worker thread.
/// The cache root must be caller-owned, with no symlinks or reparse points.
pub fn site_icon(id: &str, cache: &Path) -> Result<PathBuf> {
    public(id)?.get(cache, false)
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

fn render(bytes: &[u8]) -> Result<(Vec<u8>, (u32, u32))> {
    if bytes.len() as u64 > RAW_LIMIT {
        return Err("Oversized site icon".into());
    }
    let format = image::guess_format(bytes).map_err(|_| "Unsupported site artwork")?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Ico) {
        return Err("Expected a PNG or ICO site icon".into());
    }
    let original = image_from(bytes, format, 1024)?;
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
                "image/png,image/x-icon,image/vnd.microsoft.icon",
            )
            .header(header::ACCEPT_ENCODING, "identity")
            .send()
            .map_err(http::request_error)?;
        if response.status() != StatusCode::OK
            || !response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|s| s.to_str().ok())
                .and_then(|s| s.split(';').next())
                .is_some_and(|t| {
                    matches!(
                        t.trim(),
                        "image/png" | "image/x-icon" | "image/vnd.microsoft.icon" | "image/ico"
                    )
                })
        {
            return Err(format!(
                "Site icon unavailable (HTTP {})",
                response.status().as_u16()
            ));
        }
        render(&http::bounded_bytes(response, RAW_LIMIT)?)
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
                assert_eq!(parsed.path(), "/favicon.ico");
                assert_eq!(parsed.host_str(), http::clean_url(url).unwrap().host_str());
            }
            assert_eq!(cached_site_icon(key, &cache).unwrap(), None);
            origins.insert(address);
            ids += 1;
        }
        assert!(ids > 250);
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
                    if icon.id.ends_with("-resource") && err == "Site icon unavailable (HTTP 403)" {
                        eprintln!(
                            "{} {} unavailable (HTTP 403). No fallback request.",
                            icon.id, icon.url
                        );
                        continue;
                    }
                    failures.push(format!("{} {err}", icon.id));
                }
            }
        });
        assert!(failures.is_empty(), "{failures:?}");
    }
}
