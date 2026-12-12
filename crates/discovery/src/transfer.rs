//! Host binding of Athena's verified-transfer contract for explicit public
//! asset variants. Never expose a general URL fetch, login or browser session.
use crate::TransferControl;
use crate::checkpoint::Session;
use crate::{DownloadedFile, Receipt, RemoteAsset, Result, Source, Variant, details, http, now};
use md5::Md5;
use reqwest::{
    StatusCode, Url,
    blocking::Response,
    header::{self, HeaderValue},
};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

pub(super) fn preview_url(source: Source, raw: &str) -> Result<Url> {
    let url = http::clean_url(raw)?;
    let path = url.path();
    let valid = match source {
        Source::Godot => crate::github::godot_preview(&url),
        Source::KayKit => url.as_str() == crate::github::KAYKIT_BANNER,
        Source::Blender => crate::blender::valid_file(&url, true),
        Source::Commons => crate::commons::valid_url(&url),
        Source::FreesoundLoops => crate::loops::identify(&url).is_ok(),
        Source::HuggingFace => crate::huggingface::file_id(&url, true).is_ok(),
        Source::Kenney
        | Source::Superpowers
        | Source::GithubIcons
        | Source::OgaKenney
        | Source::OgaQuaternius => crate::github::valid_url(source, &url),
        Source::Kitbitz => crate::kitbitz::file_parts(&url).is_ok() && path.ends_with(".png"),
        Source::Kitpile => crate::kitpile::thumbnail(&url).is_some(),
        Source::FreeSoundEffects => crate::audio::valid_url(&url),
        Source::PolyHaven => {
            url.host_str() == Some("cdn.polyhaven.com")
                && path.starts_with("/asset_img/thumbs/")
                && path.ends_with(".png")
                && url.query_pairs().all(|(k, v)| match k.as_ref() {
                    "width" | "height" => {
                        v.parse::<u16>().is_ok_and(|size| size > 0 && size <= 1024)
                    }
                    "format" => matches!(v.as_ref(), "png" | "jpg" | "webp"),
                    "v" => v.len() <= 64 && v.bytes().all(|c| c.is_ascii_hexdigit()),
                    _ => false,
                })
        }
        Source::AmbientCg => {
            url.host_str() == Some("acg-media.struffelproductions.com")
                && path.starts_with("/file/ambientCG-Web/media/thumbnail/256-PNG/")
                && path.ends_with(".png")
                && url.query().is_none()
        }
        Source::ThreeDAssets => {
            url.host_str() == Some("cdn.3dassets.dev")
                && path.starts_with("/assets/")
                && path.ends_with("/thumb.webp")
                && url.query().is_none()
        }
    };
    if !valid {
        return Err("Unrecognized preview address".into());
    }
    Ok(url)
}

pub(super) fn file_url(source: Source, raw: &str) -> Result<Url> {
    let url = http::clean_url(raw)?;
    let path = url.path();
    let allowed = match source {
        Source::Blender => crate::blender::valid_file(&url, false),
        Source::Commons => crate::commons::valid_url(&url),
        Source::FreesoundLoops => crate::loops::identify(&url).is_ok(),
        Source::HuggingFace => crate::huggingface::file_id(&url, false).is_ok(),
        Source::Godot
        | Source::KayKit
        | Source::Kenney
        | Source::Superpowers
        | Source::GithubIcons
        | Source::OgaKenney
        | Source::OgaQuaternius => crate::github::valid_url(source, &url),
        Source::Kitbitz => crate::kitbitz::file_parts(&url).is_ok(),
        Source::Kitpile => crate::kitpile::download_id(&url).is_some(),
        Source::FreeSoundEffects => crate::audio::valid_url(&url),
        Source::PolyHaven => {
            url.host_str() == Some("dl.polyhaven.org")
                && path.starts_with("/file/ph-assets/")
                && url.query().is_none()
        }
        Source::AmbientCg => {
            url.host_str() == Some("ambientcg.com")
                && path == "/get"
                && url
                    .query()
                    .and_then(|q| q.strip_prefix("file="))
                    .is_some_and(|s| !s.contains('/') && validate_path(s).is_ok())
        }
        Source::ThreeDAssets => {
            url.host_str() == Some("cdn.3dassets.dev")
                && path.starts_with("/assets/")
                && path.ends_with("/model.glb")
                && url.query().is_none()
        }
    };
    if !allowed {
        return Err("The file host or path is outside this source's public catalog".into());
    }
    Ok(url)
}

fn ambient_redirect(raw: &str, filename: &str) -> Result<Url> {
    let url = http::clean_url(raw)?;
    if url.host_str() != Some("acg-download.struffelproductions.com")
        || url.query().is_some()
        || !url.path().starts_with("/file/ambientCG-Web/download/")
        || url.path_segments().and_then(|mut p| p.next_back()) != Some(filename)
    {
        return Err("Unexpected ambientCG delivery route. Refresh the asset".into());
    }
    Ok(url)
}

pub(super) fn validate_path(path: &str) -> Result<()> {
    if path.is_empty()
        || path.len() > 240
        || path.split('/').count() > 8
        || path.split('/').any(|s| {
            let stem = s
                .split('.')
                .next()
                .unwrap_or("")
                .trim_end()
                .to_ascii_uppercase();
            s.is_empty()
                || s.starts_with(['.', ' '])
                || s.ends_with(['.', ' '])
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" ._-()+@'".contains(&b))
                || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || (stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
    {
        return Err("Unsafe or unsupported source filename".into());
    }
    Ok(())
}

fn ensure_supported(file: &Variant) -> Result<()> {
    validate_path(&file.filename)?;
    if !file
        .filename
        .to_ascii_lowercase()
        .ends_with(&format!(".{}", file.format))
        || !matches!(
            file.format.as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "hdr"
                | "exr"
                | "zip"
                | "glb"
                | "gltf"
                | "blend"
                | "fbx"
                | "obj"
                | "usd"
                | "usdc"
                | "usda"
                | "mtlx"
                | "mtl"
                | "bin"
                | "sbsar"
                | "ogg"
                | "wav"
                | "svg"
        )
    {
        return Err(format!(
            "Unsupported file type for direct transfer. Review {} on the source site",
            file.filename
        ));
    }
    if !file.bytes.is_some_and(|n| n > 0) {
        return Err("Missing expected file size".into());
    }
    Ok(())
}

pub(super) fn check_staging_dir(dir: &Path) -> Result<()> {
    if dir.as_os_str().is_empty()
        || dir
            .components()
            .any(|part| part == std::path::Component::ParentDir)
    {
        return Err("Expected an explicit staging directory without parent traversal".into());
    }
    let absolute = std::path::absolute(dir).map_err(|e| e.to_string())?;
    for ancestor in absolute.ancestors() {
        let meta = ancestor
            .symlink_metadata()
            .map_err(|e| format!("Open an existing staging directory ({e})"))?;
        #[cfg(windows)]
        let reparse = {
            use std::os::windows::fs::MetadataExt;
            (meta.file_attributes() & 0x400) != 0
        };
        #[cfg(not(windows))]
        let reparse = false;
        if !meta.is_dir() || meta.file_type().is_symlink() || reparse {
            return Err("Staging directory must not traverse a symlink or reparse point".into());
        }
    }
    Ok(())
}

fn valid_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"\xff\xd8\xff")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

/// These providers use one small, public, checksum-identified file as
/// preview input. The catalog supplies all authority, even for playback.
pub(super) fn verified_clip(asset: &RemoteAsset, format: &str) -> Result<Vec<u8>> {
    let source = Source::parse(&asset.source)?;
    let actual = crate::catalog::item(source, &asset.id, false)?;
    let file = actual.variants.first().ok_or("Missing file")?;
    if file.format != format
        || actual.preview_url != asset.preview_url
        || actual.version != asset.version
    {
        return Err("Preview changed. Refresh the listing".into());
    }
    let url = file_url(source, &file.url)?;
    let expected = file
        .bytes
        .filter(|&n| n <= 4 << 20)
        .ok_or("File exceeds the preview budget")?;
    http::allowed(source)?;
    let response = http::client()?
        .get(url)
        .header(header::ACCEPT_ENCODING, "identity")
        .send()
        .map_err(http::request_error)?;
    if response.status() != StatusCode::OK {
        return Err(http::status_error(source, &response));
    }
    let bytes = http::bounded_bytes(response, expected)?;
    if bytes.len() as u64 != expected
        || actual.transfer_digest(&file.id) != &format!("{:x}", Sha256::digest(&bytes))
    {
        return Err("Preview failed its integrity check".into());
    }
    validate_signature(format, &bytes, expected)?;
    Ok(bytes)
}

/// Fetch just a lightweight public listing preview. The SDK bounds decode
/// and owns the derivative cache. These bytes are never acquisition input.
pub fn preview(asset: &RemoteAsset) -> Result<Vec<u8>> {
    let source = Source::parse(&asset.source)?;
    source.check_id(&asset.id)?;
    let url = preview_url(
        source,
        asset.preview_url.as_deref().ok_or("No preview available")?,
    )?;
    let mut preview_sha256 = None;
    let matches = match source {
        Source::Blender => {
            preview_sha256 = Some(crate::blender::preview_digest(&asset.id, &url)?);
            true
        }
        Source::HuggingFace => crate::huggingface::file_id(&url, true)? == asset.id,
        Source::Kitbitz => crate::kitbitz::file_matches(&asset.id, &url),
        Source::Kitpile => {
            let current = crate::catalog::item(source, &asset.id, false)?;
            current.preview_url == asset.preview_url && current.version == asset.version
        }
        Source::Kenney | Source::Superpowers | Source::OgaKenney
            if url.path().ends_with(".ogg") =>
        {
            return crate::waveform(&crate::audio_preview(asset)?);
        }
        Source::OgaKenney if !url.path().contains("/Previews/") => {
            return verified_clip(asset, "png");
        }
        Source::Godot | Source::KayKit | Source::OgaKenney => {
            let current = crate::catalog::item(source, &asset.id, false)?;
            if current.preview_url != asset.preview_url || current.version != asset.version {
                return Err("Model preview changed. Refresh the listing".into());
            }
            preview_sha256 = Some(
                current.metadata["thumbnail_sha256"]
                    .as_str()
                    .ok_or("Unverified model thumbnail")?
                    .to_owned(),
            );
            true
        }
        Source::Kenney | Source::Superpowers => return verified_clip(asset, "png"),
        Source::OgaQuaternius => {
            let source = verified_clip(asset, "blend")?;
            let image = mw_blend::thumbnail(&source)
                .map_err(|_| "No embedded Blender preview in this release")?;
            let mut png = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|_| "Failed to encode Blender preview")?;
            return Ok(png.into_inner());
        }
        Source::GithubIcons => return crate::svg_preview(&verified_clip(asset, "svg")?),
        Source::FreeSoundEffects => return crate::waveform(&crate::audio_preview(asset)?),
        Source::FreesoundLoops => return crate::loops::waveform(asset),
        Source::Commons => return crate::commons::waveform(asset),
        Source::PolyHaven | Source::AmbientCg => {
            url.path().ends_with(&format!("/{}.png", asset.id))
        }
        Source::ThreeDAssets => asset.metadata["provider_id"].as_str().is_some_and(|id| {
            id.bytes().all(|b| b.is_ascii_digit())
                && url.path().starts_with(&format!("/assets/{id}/"))
        }),
    };
    if !matches {
        return Err("Preview identity changed. Refresh the listing".into());
    }
    http::allowed(source)?;
    let request = |url: Url| {
        http::client()?
            .get(url)
            .header(header::ACCEPT, "image/png,image/webp,image/jpeg")
            .send()
            .map_err(http::request_error)
    };
    let mut response = request(url)?;
    let mut checksum = None;
    if source == Source::HuggingFace {
        let (cdn, sha) = crate::huggingface::redirect(&response, None)?;
        checksum = Some(sha);
        response = request(cdn)?;
    }
    if response.status() != StatusCode::OK {
        return Err(http::status_error(source, &response));
    }
    let bytes = http::bounded_bytes(
        response,
        if checksum.is_some() {
            512 * 1024
        } else {
            8 << 20
        },
    )?;
    if checksum.is_some_and(|sha| !sha.verifies(&bytes))
        || preview_sha256.is_some_and(|sha| sha != format!("{:x}", Sha256::digest(&bytes)))
    {
        return Err("Preview content checksum mismatch".into());
    }
    if !valid_image(&bytes) {
        return Err("Expected PNG, JPEG or WebP preview".into());
    }
    Ok(bytes)
}

fn etag_md5(etag: &str) -> Result<&str> {
    etag.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| "No checksum-shaped strong validator for this delivery file".into())
}

fn glb_evidence(size: u64, etag: &str, asset: &mut RemoteAsset) -> Result<()> {
    if !(20..=u64::from(u32::MAX)).contains(&size) || !size.is_multiple_of(4) {
        return Err("Invalid GLB byte length from provider".into());
    }
    let digest = etag_md5(etag)?;
    let file = asset.variants.first_mut().ok_or("Missing GLB selection")?;
    asset.metadata["delivery"] = serde_json::json!({
        "listed_bytes": file.bytes,
        "bytes":size,
        "size_differs":file.bytes!=Some(size),
        "validator":"CDN HEAD strong ETag, checked against downloaded MD5",
        "etag":etag,
    });
    file.bytes = Some(size);
    file.md5 = Some(digest.to_ascii_lowercase());
    Ok(())
}

pub(super) fn resolve_glb(asset: &mut RemoteAsset) -> Result<()> {
    let source = Source::ThreeDAssets;
    http::allowed(source)?;
    let file = asset.variants.first().ok_or("Missing GLB file")?;
    let url = file_url(source, &file.url)?;
    let response = http::client()?
        .head(url)
        .header(header::ACCEPT_ENCODING, "identity")
        .send()
        .map_err(http::request_error)?;
    if response.status() != StatusCode::OK {
        return Err(http::status_error(source, &response));
    }
    let headers = response.headers();
    if headers.contains_key(header::CONTENT_RANGE)
        || headers
            .get(header::CONTENT_ENCODING)
            .is_some_and(|v| v != "identity")
        || headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            != Some("model/gltf-binary")
    {
        return Err("Expected an unencoded GLB from the immutable CDN".into());
    }
    // reqwest's Response::content_length() for a HEAD is the length of
    // the empty body. This header instead describes the GET representation.
    let bytes = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
        .ok_or("The CDN did not advertise this GLB's size")?;
    let tag = headers
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .ok_or("The CDN did not supply a GLB validator")?;
    glb_evidence(bytes, tag, asset)
}

/// The artwork CDN returns the entity length and a strong validator for
/// a ranged HEAD, even for SVGs delivered via chunked transfer. No file
/// bytes are requested before the user makes their selection.
pub(super) fn resolve_artwork(file: &mut Variant) -> Result<()> {
    let source = Source::Kitbitz;
    http::allowed(source)?;
    let url = file_url(source, &file.url)?;
    let response = http::client()?
        .head(url)
        .header(header::RANGE, "bytes=0-0")
        .header(header::ACCEPT_ENCODING, "identity")
        .send()
        .map_err(http::request_error)?;
    let h = response.headers();
    let text = |key: header::HeaderName| h.get(key).and_then(|v| v.to_str().ok());
    let size = match response.status() {
        StatusCode::OK if !h.contains_key(header::CONTENT_RANGE) => text(header::CONTENT_LENGTH),
        StatusCode::PARTIAL_CONTENT if text(header::CONTENT_LENGTH) == Some("1") => {
            text(header::CONTENT_RANGE).and_then(|s| s.strip_prefix("bytes 0-0/"))
        }
        _ => return Err(http::status_error(source, &response)),
    }
    .and_then(|s| s.parse::<u64>().ok())
    .filter(|n| *n > 0 && *n <= crate::svg::LIMIT)
    .ok_or("Missing or excessive artwork length")?;
    let content_type = match file.format.as_str() {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        _ => return Err("Unknown artwork type".into()),
    };
    if text(header::CONTENT_TYPE).and_then(|v| v.split(';').next()) != Some(content_type)
        || text(header::CONTENT_ENCODING).is_some_and(|v| v != "identity")
    {
        return Err("Expected unencoded artwork".into());
    }
    let tag = text(header::ETAG).ok_or("Missing artwork checksum")?;
    file.md5 = Some(etag_md5(tag)?.to_ascii_lowercase());
    file.bytes = Some(size);
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Representation {
    etag: Option<HeaderValue>,
    b2_file: Option<String>,
    sha1: Option<String>,
    linked_hash: Option<crate::huggingface::LinkedHash>,
}
impl Representation {
    // Keep the provider's raw headers and ephemeral CDN addresses out of
    // durable state. A changed validator always requires a fresh review.
    fn stamp(&self) -> [u8; 32] {
        Sha256::digest(format!("{self:?}").as_bytes()).into()
    }
    fn from_headers(headers: &header::HeaderMap) -> Result<Self> {
        let etag = headers
            .get(header::ETAG)
            .filter(|tag| strong_tag(tag))
            .cloned();
        let b2_file = headers
            .get("x-bz-file-id")
            .filter(|v| !v.is_empty() && v.len() <= 256)
            .map(|v| format!("{:x}", Sha256::digest(v.as_bytes())));
        let sha1 = headers
            .get("x-bz-content-sha1")
            .filter(|v| *v != "none")
            .or_else(|| headers.get("x-bz-info-large-file-sha1"))
            .or_else(|| headers.get("x-bz-info-large_file_sha1"))
            .filter(|v| *v != "none")
            .map(|v| {
                v.to_str()
                    .ok()
                    .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .map(str::to_ascii_lowercase)
                    .ok_or("Invalid provider SHA-1 header")
            })
            .transpose()?;
        Ok(Self {
            etag,
            b2_file,
            sha1,
            linked_hash: None,
        })
    }

    fn sha1_verifier(&self, size: u64) -> Option<Sha1> {
        if matches!(
            self.linked_hash,
            Some(crate::huggingface::LinkedHash::GitBlob(_))
        ) {
            Some(crate::huggingface::git_digest(size))
        } else {
            self.sha1.as_ref().map(|_| Sha1::new())
        }
    }
    fn resumable(&self, source: Source, choice: &Variant) -> bool {
        // B2's versioned file ID and full-content checksum are supplied on
        // range responses too. No weak tags are sent as If-Range.
        self.b2_file.is_some() && self.sha1.is_some()
            || self.etag.is_some()
                && (choice.md5.is_some()
                    || self.sha1.is_some()
                    || self.linked_hash.is_some()
                    || matches!(
                        source,
                        Source::FreeSoundEffects
                            | Source::Kenney
                            | Source::GithubIcons
                            | Source::Godot
                            | Source::KayKit
                            | Source::Superpowers
                            | Source::Commons
                            | Source::OgaKenney
                            | Source::OgaQuaternius
                            | Source::Blender
                    ))
    }
}

fn validate_range(headers: &header::HeaderMap, start: u64, expected: u64) -> Result<u64> {
    if start == 0 || start >= expected {
        return Err("Invalid restart offset".into());
    }
    let range = format!("bytes {}-{}/{}", start, expected - 1, expected);
    if headers
        .get(header::CONTENT_RANGE)
        .and_then(|s| s.to_str().ok())
        != Some(&range)
    {
        return Err("Incomplete or inconsistent source byte range".into());
    }
    Ok(expected - start)
}

enum SourceStream {
    Http(Box<Response>),
    Member(std::io::Cursor<Vec<u8>>),
}
impl SourceStream {
    fn status(&self) -> StatusCode {
        match self {
            Self::Http(r) => r.status(),
            Self::Member(_) => StatusCode::OK,
        }
    }
}
impl Read for SourceStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Http(r) => r.read(buf),
            Self::Member(r) => r.read(buf),
        }
    }
}

fn file_response(
    source: Source,
    file: &Variant,
    revision: Option<&str>,
    resume: Option<(u64, &Representation)>,
) -> Result<(SourceStream, Representation)> {
    http::allowed(source)?;
    if source == Source::FreesoundLoops {
        if resume.is_some() {
            return Err("No partial offset within a compressed WAV member".into());
        }
        let bytes = crate::loops::file(file)?;
        return Ok((
            SourceStream::Member(std::io::Cursor::new(bytes)),
            Representation::from_headers(&header::HeaderMap::new())?,
        ));
    }
    let request = |url: Url| -> Result<Response> {
        let mut get = http::client()?
            .get(url)
            .header(header::ACCEPT_ENCODING, "identity");
        if let Some((start, evidence)) = resume {
            get = get.header(header::RANGE, format!("bytes={start}-"));
            if let Some(tag) = &evidence.etag {
                get = get.header(header::IF_RANGE, tag);
            }
        }
        get.send().map_err(http::request_error)
    };
    let mut response = request(file_url(source, &file.url)?)?;
    let expected = file.bytes.ok_or("Missing expected byte size")?;
    if source == Source::Kitpile {
        let url = crate::kitpile::redirect(&response, file, revision)?;
        response = request(url)?;
    }
    let mut checksum = None;
    if source == Source::HuggingFace {
        let (cdn, sha) = crate::huggingface::redirect(&response, Some(expected))?;
        checksum = Some(sha);
        response = request(cdn)?;
    }
    if source == Source::AmbientCg
        && matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308)
    {
        let location = response
            .headers()
            .get(header::LOCATION)
            .and_then(|s| s.to_str().ok())
            .ok_or("Missing ambientCG delivery route")?;
        response = request(ambient_redirect(location, &file.filename)?)?;
    }
    let status = response.status();
    if status != StatusCode::OK && (status != StatusCode::PARTIAL_CONTENT || resume.is_none()) {
        return Err(http::status_error(source, &response));
    }
    let headers = response.headers();
    if source == Source::Kitpile
        && (response.content_length() != Some(expected)
            || !matches!(
                headers
                    .get(header::CONTENT_TYPE)
                    .and_then(|s| s.to_str().ok()),
                Some("model/gltf-binary" | "application/octet-stream" | "image/png")
            ))
    {
        return Err("Kitpile file type or delivery length changed".into());
    }
    if matches!(source, Source::ThreeDAssets | Source::Kitbitz) {
        let expected = file.md5.as_ref().ok_or("Missing reviewed file validator")?;
        if !headers
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|etag| {
                // The SVG route weakens the HTTP tag on a full chunked GET.
                // The actual unencoded bytes must also match the HEAD MD5.
                let tag = if source == Source::Kitbitz && file.format == "svg" {
                    etag.strip_prefix("W/").unwrap_or(etag)
                } else {
                    etag
                };
                tag.eq_ignore_ascii_case(&format!("\"{expected}\""))
            })
        {
            return Err("File validator changed after review. Refresh the listing".into());
        }
    }
    if headers
        .get(header::CONTENT_ENCODING)
        .is_some_and(|v| v != "identity")
        || headers
            .get(header::CONTENT_TYPE)
            .and_then(|s| s.to_str().ok())
            .is_some_and(|t| t.to_ascii_lowercase().starts_with("text/html"))
    {
        return Err("Unexpected content or encoding from file server".into());
    }
    let mut evidence = Representation::from_headers(headers)?;
    if let Some(crate::huggingface::LinkedHash::GitBlob(sha)) = &checksum {
        if evidence.etag.as_ref().and_then(|s| s.to_str().ok()) != Some(&format!("\"{sha}\"")) {
            return Err("Hub Git blob changed during delivery".into());
        }
        evidence.sha1 = Some(sha.clone());
    }
    evidence.linked_hash = checksum;
    if let Some((_, old)) = resume
        && old != &evidence
    {
        return Err("Source changed since this transfer began. Refresh the listing".into());
    }
    let length = if status == StatusCode::PARTIAL_CONTENT {
        let (start, _) = resume.ok_or("Unexpected partial content")?;
        validate_range(headers, start, expected)?
    } else {
        if headers.contains_key(header::CONTENT_RANGE) {
            return Err("Full response contained a range".into());
        }
        expected
    };
    if response.content_length().is_some_and(|len| len != length) {
        return Err("Source file size changed. Refresh its listing".into());
    }
    Ok((SourceStream::Http(Box::new(response)), evidence))
}

struct Meter<'a, F> {
    progress: F,
    total: Option<u64>,
    base: u64,
    control: &'a TransferControl,
    session: Option<&'a mut Session>,
    deferred: Vec<Deferred>,
    started: Instant,
    paused: Duration,
}

/// Checkpointed bytes remain in the transfer folder until all network
/// reads and advertised content hashes pass. An abrupt exit during a large
/// transfer cannot leave a second partial file in disposable staging.
struct Deferred {
    base: u64,
    stamp: [u8; 32],
    file: DownloadedFile,
    format: String,
}

fn create_output(path: &Path) -> Result<File> {
    let parent = path.parent().ok_or("Missing target directory")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    File::options()
        .write(true)
        .read(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())
}

fn validate_output(mut output: File, format: &str, length: u64) -> Result<()> {
    let mut buffer = [0; 128];
    output.sync_all().map_err(|e| e.to_string())?;
    output.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let n = output.read(&mut buffer).map_err(|e| e.to_string())?;
    validate_signature(format, &buffer[..n], length)?;
    if format == "svg" {
        crate::svg::check(&mut output)?;
    }
    if format == "mtl" {
        output.rewind().map_err(|e| e.to_string())?;
        let mut body = String::new();
        output
            .take((16 << 10) + 1)
            .read_to_string(&mut body)
            .map_err(|_| "Invalid material library")?;
        check_material(&body)?;
    }
    Ok(())
}

fn check_material(body: &str) -> Result<()> {
    if body.len() > 16 << 10 {
        return Err("Material file exceeds this release's budget".into());
    }
    let mut count = 0;
    for line in body
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let mut fields = line.split_whitespace();
        match fields.next() {
            Some("newmtl") if fields.next().is_some() => {
                count += 1;
            }
            Some(field @ ("Ka" | "Kd" | "Ks" | "Ke" | "Ns" | "Ni" | "illum" | "d" | "Tr"))
                if count > 0 =>
            {
                let expected = if field.starts_with('K') { 3 } else { 1 };
                if fields.clone().count() != expected
                    || !fields.all(|s| s.parse::<f32>().is_ok_and(|n| n.is_finite()))
                {
                    return Err("Malformed numeric material value".into());
                }
            }
            Some("map_Kd")
                if count > 0
                    && body.starts_with("# Created by Kenney (www.kenney.nl)")
                    && fields.next() == Some("Textures/colormap.png")
                    && fields.next().is_none() => {}
            _ => return Err("Unexpected material instruction or external reference".into()),
        }
    }
    if count == 0 {
        return Err("No declared materials".into());
    }
    Ok(())
}

#[test]
fn checked_material_records_reject_external_texture_instructions() {
    let prefix = "# Created by Kenney (www.kenney.nl)\nnewmtl colormap\nKd 1 1 1\nmap_Kd ";
    assert!(check_material(&format!("{prefix}Textures/colormap.png")).is_ok());
    for rejected in [
        "../Textures/colormap.png",
        "https://example.org/x",
        "Textures/another.png",
        "Textures/colormap.png x",
    ] {
        assert!(check_material(&format!("{prefix}{rejected}")).is_err());
    }
    assert!(check_material("# Blender MTL File\nnewmtl water\nKd 0.1 0.2 0.3\nillum 2").is_ok());
    for unsafe_line in [
        "map_Kd ../x.png",
        "bump https://host/file",
        "newmtl",
        "illum NaN",
        "Kd 0.0",
    ] {
        assert!(check_material(&format!("newmtl water\n{unsafe_line}")).is_err());
    }
}

impl Deferred {
    fn finish(self, cache: &Session, mut check: impl FnMut() -> Result<()>) -> Result<()> {
        let mut output = create_output(&self.file.path)?;
        let mut sha = Sha256::new();
        let bytes = cache.read_prefix(self.base, self.file.bytes, self.stamp, |chunk| {
            check()?;
            output.write_all(chunk).map_err(|e| e.to_string())?;
            sha.update(chunk);
            Ok(())
        })?;
        if bytes != self.file.bytes || format!("{:x}", sha.finalize()) != self.file.sha256 {
            return Err("Transfer changed before final assembly".into());
        }
        validate_output(output, &self.format, self.file.bytes)
    }
}
impl<F: FnMut(u64, Option<u64>) -> bool> Meter<'_, F> {
    fn check(&self) -> Result<()> {
        if self.control.is_suspended() {
            return Err("Download suspended".into());
        }
        if self.control.is_cancelled() {
            return Err("Download cancelled".into());
        }
        self.control.budget(
            self.total.ok_or("Missing transfer size")?,
            self.started.elapsed().saturating_sub(self.paused),
        )
    }
    fn wait(&mut self) -> Result<()> {
        if self.control.is_paused() {
            let before = Instant::now();
            self.control.wait()?;
            self.paused += before.elapsed();
        }
        self.check()
    }
    fn report(&mut self, offset: u64) -> Result<()> {
        self.check()?;
        if !(self.progress)(self.base + offset, self.total) {
            self.control.cancel();
            return Err("Download cancelled".into());
        }
        self.check()
    }
}

fn validate_signature(format: &str, head: &[u8], length: u64) -> Result<()> {
    let correct = match format {
        "jpg" | "jpeg" => head.starts_with(b"\xff\xd8\xff"),
        "png" => head.starts_with(b"\x89PNG\r\n\x1a\n"),
        "webp" => head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP"),
        "hdr" => head.starts_with(b"#?RADIANCE") || head.starts_with(b"#?RGBE"),
        "exr" => head.starts_with(b"\x76\x2f\x31\x01"),
        "zip" | "sbsar" => head.starts_with(b"PK\x03\x04"),
        "ogg" => crate::audio::is_vorbis(head),
        "wav" => {
            head.starts_with(b"RIFF")
                && head.get(8..12) == Some(b"WAVE")
                && u32::from_le_bytes(head[4..8].try_into().expect("four bytes")) as u64 + 8
                    == length
        }
        "svg" => head.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'<'),
        "blend" => {
            head.starts_with(b"BLENDER")
                || head.starts_with(b"\x28\xb5\x2f\xfd")
                || head.starts_with(b"\x1f\x8b")
        }
        "glb" => {
            head.starts_with(b"glTF\x02\0\0\0")
                && head.get(8..12).is_some_and(|v| {
                    u32::from_le_bytes(v.try_into().expect("four bytes")) as u64 == length
                })
        }
        "gltf" => head.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'),
        "fbx" => head.starts_with(b"Kaydara FBX Binary") || head.starts_with(b"; FBX"),
        "usdc" | "usd" | "usda" => head.starts_with(b"PXR-USDC") || head.starts_with(b"#usda"),
        "obj" => {
            head.starts_with(b"#")
                || ["v ", "o ", "mtllib ", "g "]
                    .iter()
                    .any(|s| head.starts_with(s.as_bytes()))
        }
        "mtlx" => head.starts_with(b"<?xml") || head.starts_with(b"<materialx"),
        "mtl" => {
            (head.starts_with(b"# Blender MTL File")
                || head.starts_with(b"# Created by Kenney (www.kenney.nl)"))
                && length <= 16 << 10
        }
        "bin" => true, // Only allowed as a referenced file with expected provider hash.
        _ => false,
    };
    if !correct {
        return Err(format!(
            "Content does not match the advertised {format} file"
        ));
    }
    Ok(())
}

fn strong_tag(tag: &HeaderValue) -> bool {
    let bytes = tag.as_bytes();
    bytes.len() >= 2
        && bytes[0] == b'"'
        && bytes[bytes.len() - 1] == b'"'
        && bytes[1..bytes.len() - 1]
            .iter()
            .all(|b| (33..=126).contains(b) && *b != b'"')
}

struct FileHashes {
    sha: Sha256,
    md5: Option<Md5>,
    sha1: Option<Sha1>,
}
impl FileHashes {
    fn new(choice: &Variant, evidence: &Representation, length: u64) -> Self {
        Self {
            sha: Sha256::new(),
            md5: choice.md5.as_ref().map(|_| Md5::new()),
            sha1: evidence.sha1_verifier(length),
        }
    }
    fn update(&mut self, bytes: &[u8]) {
        self.sha.update(bytes);
        if let Some(h) = &mut self.md5 {
            h.update(bytes)
        }
        if let Some(h) = &mut self.sha1 {
            h.update(bytes)
        }
    }
}

fn fetch_one<F: FnMut(u64, Option<u64>) -> bool>(
    source: Source,
    choice: &Variant,
    revision: Option<&str>,
    staging: &Path,
    meter: &mut Meter<'_, F>,
) -> Result<DownloadedFile> {
    let path = staging.join(&choice.filename);
    let length = choice.bytes.ok_or("Missing file length")?;
    meter.report(0)?;
    meter.wait()?;
    let (mut response, mut evidence) = file_response(source, choice, revision, None)?;
    let mut retries = 0;
    let mut buffer = vec![0u8; 128 * 1024];
    let mut hashes = FileHashes::new(choice, &evidence, length);
    let mut received = 0u64;
    let mut buffered = None;
    if let Some(cache) = meter.session.as_deref_mut() {
        let stamp = evidence.resumable(source, choice).then(|| evidence.stamp());
        received = cache.restore(meter.base, length, stamp, |bytes| {
            meter.control.wait()?;
            hashes.update(bytes);
            Ok(())
        })?;
        buffered = cache.stamp();
    }
    let mut output = if buffered.is_some() {
        None
    } else {
        Some(create_output(&path)?)
    };
    let restored = received == length;
    let mut reopening = received != 0 && !restored;
    if restored {
        meter.control.resumed(received);
        meter.report(received)?;
    }
    while received < length {
        meter.check()?;
        let paused = meter.control.is_paused();
        let n = if paused || reopening {
            0
        } else {
            response.read(&mut buffer).unwrap_or_default()
        };
        if n == 0 {
            let reuse = received > 0 && evidence.resumable(source, choice);
            if !paused && !reopening {
                if !reuse || retries >= 2 {
                    return Err("Source stream interrupted. Retry this file".into());
                }
                retries += 1;
            }
            // Release the socket before waiting. A pause consumes no
            // bandwidth and doesn't count against the retry budget.
            drop(response);
            reopening = false;
            if let Some(cache) = meter.session.as_deref_mut() {
                cache.flush()?;
            }
            if let Some(out) = &output {
                out.sync_data().map_err(|e| e.to_string())?;
            }
            meter.wait()?;
            (response, evidence) = file_response(
                source,
                choice,
                revision,
                reuse.then_some((received, &evidence)),
            )?;
            if buffered.is_some_and(|stamp| stamp != evidence.stamp()) {
                return Err("File validator changed after pause".into());
            }
            if response.status() == StatusCode::PARTIAL_CONTENT {
                meter.control.resumed(received);
            } else {
                if let Some(out) = &mut output {
                    out.set_len(0)
                        .and_then(|_| out.rewind())
                        .map_err(|e| e.to_string())?;
                }
                received = 0;
                hashes = FileHashes::new(choice, &evidence, length);
                meter.control.resumed(0);
            }
            meter.report(received)?;
            continue;
        }
        let bytes = &buffer[..n];
        received = received
            .checked_add(n as u64)
            .filter(|&n| n <= length)
            .ok_or("Download exceeded its advertised size")?;
        if let Some(out) = &mut output {
            out.write_all(bytes).map_err(|e| e.to_string())?;
        }
        hashes.update(bytes);
        if let Some(cache) = meter.session.as_deref_mut() {
            cache.append(meter.base + received - n as u64, bytes)?;
        }
        meter.report(received)?;
    }
    if !restored
        && response
            .read(&mut buffer[..1])
            .map_err(|_| "Source stream terminated unexpectedly")?
            != 0
    {
        return Err("Download exceeded its advertised size".into());
    }
    let FileHashes { sha, md5, sha1 } = hashes;
    if let (Some(expected), Some(actual)) = (&choice.md5, md5)
        && format!("{:x}", actual.finalize()) != *expected
    {
        return Err("Source MD5 mismatch. File discarded".into());
    }
    if let (Some(expected), Some(actual)) = (&evidence.sha1, sha1)
        && format!("{:x}", actual.finalize()) != *expected
    {
        return Err("Provider SHA-1 mismatch. File discarded".into());
    }
    let sha256 = format!("{:x}", sha.finalize());
    if let Some(crate::huggingface::LinkedHash::Lfs(expected)) = evidence.linked_hash
        && expected != sha256
    {
        return Err("Provider SHA-256 mismatch. File discarded".into());
    }
    let file = DownloadedFile {
        path,
        bytes: received,
        sha256,
    };
    if let Some(output) = output {
        validate_output(output, &choice.format, received)?;
    } else {
        meter.deferred.push(Deferred {
            base: meter.base,
            stamp: buffered.ok_or("Missing validator")?,
            file: file.clone(),
            format: choice.format.clone(),
        });
    }
    meter.base += received;
    if Some(meter.base) != meter.total
        && let Some(cache) = meter.session.as_deref_mut()
    {
        cache.flush()?;
    }
    Ok(file)
}

fn select(asset: &RemoteAsset, requested: Option<&str>) -> Result<Variant> {
    if !asset.free || asset.license != "CC0-1.0" {
        return Err("This offer requires manual review".into());
    }
    let choice = match requested {
        Some(id) => asset
            .variants
            .iter()
            .find(|f| f.id == id)
            .ok_or("Variant missing. Refresh available files")?,
        None => asset
            .variants
            .first()
            .ok_or("No supported file available")?,
    };
    if choice.filename.contains('/') || matches!(choice.format.as_str(), "bin" | "mtl") {
        return Err("A dependency cannot be selected as the main file".into());
    }
    let mut seen = HashSet::new();
    for file in std::iter::once(choice).chain(&choice.includes) {
        ensure_supported(file)?;
        if !seen.insert(file.filename.to_ascii_lowercase()) {
            return Err("Duplicate names in selected bundle".into());
        }
    }
    if choice.total_bytes().is_none() {
        return Err("Invalid total transfer size".into());
    }
    Ok(choice.clone())
}

fn acquire(
    mut asset: RemoteAsset,
    variant: Variant,
    dir: &Path,
    control: &TransferControl,
    session: Option<&mut Session>,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Receipt> {
    let source = Source::parse(&asset.source)?;
    check_staging_dir(dir)?;
    let mut meter = Meter {
        progress,
        total: variant.total_bytes(),
        base: 0,
        started: Instant::now(),
        paused: Duration::ZERO,
        control,
        session,
        deferred: vec![],
    };
    meter.report(0)?;
    meter.wait()?;
    // A random, private job folder means no overwrite, no pre-existing
    // dependency paths, and rollback of only our own files on every error.
    let staging = tempfile::Builder::new()
        .prefix("asset-")
        .tempdir_in(dir)
        .map_err(|e| e.to_string())?;
    let main = fetch_one(
        source,
        &variant,
        asset.version.as_deref(),
        staging.path(),
        &mut meter,
    )?;
    if source == Source::Kitpile
        && !crate::kitpile::digest_matches(asset.version.as_deref(), &main.sha256)
    {
        return Err("File SHA-256 prefix differs from the Kitpile delivery revision".into());
    }
    if matches!(
        source,
        Source::FreeSoundEffects
            | Source::Kenney
            | Source::FreesoundLoops
            | Source::GithubIcons
            | Source::Godot
            | Source::KayKit
            | Source::Superpowers
            | Source::Commons
            | Source::Blender
            | Source::OgaKenney
            | Source::OgaQuaternius
    ) && asset.transfer_digest(&variant.id) != &main.sha256
    {
        return Err("Catalog SHA-256 mismatch. File discarded".into());
    }
    let mut dependencies = Vec::new();
    for file in &variant.includes {
        let downloaded = fetch_one(
            source,
            file,
            asset.version.as_deref(),
            staging.path(),
            &mut meter,
        )?;
        if matches!(source, Source::OgaKenney | Source::OgaQuaternius)
            && asset.metadata["dependency_sha256"][file.filename.as_str()] != downloaded.sha256
        {
            return Err("Companion SHA-256 mismatch. Bundle discarded".into());
        }
        dependencies.push(downloaded)
    }
    if matches!(source, Source::OgaQuaternius | Source::OgaKenney)
        && asset.metadata["variant_sha256"].is_object()
    {
        asset.metadata["sha256"] = main.sha256.clone().into();
        asset.metadata["original_filename"] = variant.filename.clone().into();
        asset.metadata["archive_member"] = asset.metadata["variant_members"][&variant.id].clone();
        asset.metadata["relative_path"] = asset.metadata["variant_paths"][&variant.id].clone();
        if let Some(member) = asset.metadata["variant_palette_members"][&variant.id]
            .as_str()
            .map(str::to_owned)
        {
            asset.metadata["dependency_members"]["Textures/colormap.png"] = member.into();
        }
    }
    meter.report(0)?;
    meter.wait()?;
    if let Some(cache) = meter.session.take() {
        for task in std::mem::take(&mut meter.deferred) {
            task.finish(cache, || meter.wait())?;
        }
        meter.wait()?;
        cache.discard()?;
    }
    let _folder = staging.keep();
    Ok(Receipt {
        asset,
        variant,
        path: main.path,
        sha256: main.sha256,
        bytes: main.bytes,
        dependencies,
        downloaded_at: now(),
    })
}

/// Resolve a public item and download a single selection with dependencies.
/// 'None' selects the highest-ranked primary source variant. For interactive
/// and agent use, present the plan first, then call 'download_checked'.
/// 'dir' must be an existing trusted staging directory, owned by the caller.
/// Returning false from the progress callback cancels and rolls back the job.
pub fn download(
    source: &str,
    id: &str,
    variant: Option<&str>,
    dir: &Path,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Receipt> {
    let asset = details(source, id)?;
    let variant = select(&asset, variant)?;
    acquire(
        asset,
        variant,
        dir,
        &TransferControl::default(),
        None,
        progress,
    )
}

/// Reject changes since selection before transferring any asset bytes. Even
/// when deserializing an untrusted plan, only newly resolved URLs are used.
pub fn download_checked(
    expected: &RemoteAsset,
    variant: &str,
    dir: &Path,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Receipt> {
    download_controlled(
        expected,
        variant,
        dir,
        &TransferControl::default(),
        progress,
    )
}

/// A checked transfer with a pause, resume, cancellation and budget handle.
pub fn download_controlled(
    expected: &RemoteAsset,
    variant: &str,
    dir: &Path,
    control: &TransferControl,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Receipt> {
    let (actual, selection) = checked_selection(expected, variant, control)?;
    acquire(actual, selection, dir, control, None, progress)
}

/// Persist a bounded, private transfer prefix between invocations. Use
/// a caller-owned per-library cache folder outside disposable staging.
/// Suspend on shutdown, then call again with a new control handle.
pub fn download_checkpointed(
    expected: &RemoteAsset,
    variant: &str,
    dir: &Path,
    checkpoint_dir: &Path,
    control: &TransferControl,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Receipt> {
    check_staging_dir(dir)?;
    let (actual, selection) = match checked_selection(expected, variant, control) {
        Ok(pair) => pair,
        Err(error) => {
            if control.is_cancelled() {
                let key = crate::checkpoint_id(&expected.source, &expected.id, variant);
                crate::discard_checkpoint(checkpoint_dir, &key)?;
            }
            return Err(error);
        }
    };
    let mut session = Session::open(checkpoint_dir, &actual, &selection)?;
    let result = acquire(
        actual,
        selection,
        dir,
        control,
        Some(&mut session),
        progress,
    );
    if result.is_err() {
        if control.is_cancelled() {
            session.discard()?;
        } else {
            session.flush()?;
        }
    }
    result
}

fn checked_selection(
    expected: &RemoteAsset,
    variant: &str,
    control: &TransferControl,
) -> Result<(RemoteAsset, Variant)> {
    control.wait()?;
    let choice = select(expected, Some(variant))?;
    control.budget(
        choice.total_bytes().ok_or("Invalid transfer size")?,
        Duration::ZERO,
    )?;
    let actual = details(&expected.source, &expected.id)?;
    let selection = select(&actual, Some(variant))?;
    if choice != selection
        || expected.version != actual.version
        || expected.creator != actual.creator
        || expected.license_url != actual.license_url
        || expected.transfer_digest(variant) != actual.transfer_digest(variant)
        || expected.metadata["dependency_sha256"] != actual.metadata["dependency_sha256"]
        || expected.url != actual.url
    {
        return Err("Offer changed. Review the updated source, rights and files".into());
    }
    Ok((actual, selection))
}
