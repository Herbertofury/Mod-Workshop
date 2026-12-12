//! Kitpile's no-key, read-only API. Only assets published by Kitpile with
//! explicit CC0 terms, an identified artist and a supported format qualify.
//! The filename and revision are confirmed on the first-party redirect.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, require_positive, strings},
    catalog::fetch_json,
    http,
    transfer::validate_path,
};
use reqwest::{StatusCode, Url, blocking::Response, header};
use serde_json::{Value, json};
use std::collections::HashSet;

const SOURCE: Source = Source::Kitpile;
const BASE: &str = "https://kitpile.com";
const API: &str = "https://kitpile.com/api/v1/assets";
const CREATOR: &str = "https://kitpile.com/en/u/kitpile";
const LICENSE: &str = "https://creativecommons.org/publicdomain/zero/1.0/";
const PER_PAGE: usize = 24;
const PAGE_BUDGET: usize = 12;
const FILE_LIMIT: u64 = 48 << 20;
pub(super) const INDEX: &str = "https://kitpile.com/api/v1/assets?license=cc0&page=1";

fn numeric(value: &str) -> bool {
    !value.starts_with('0')
        && value.parse::<u32>().is_ok()
        && value.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn number(slug: &str) -> Result<&str> {
    crate::check_id(slug)?;
    let (name, num) = slug
        .rsplit_once('-')
        .ok_or("Expected a Kitpile asset slug")?;
    if name.is_empty()
        || name.starts_with('-')
        || slug.contains("--")
        || !numeric(num)
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("Invalid Kitpile asset identity".into());
    }
    Ok(num)
}
fn prefix(s: &str) -> bool {
    s.len() == 12
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
pub(super) fn digest_matches(revision: Option<&str>, digest: &str) -> bool {
    revision.is_some_and(|r| prefix(r) && digest.len() == 64 && digest.starts_with(r))
}
fn route<'a>(url: &'a Url, path: &str) -> Option<&'a str> {
    if url.host_str() != Some("kitpile.com") || url.query().is_some() {
        return None;
    }
    url.path().strip_prefix(path)
}
pub(super) fn download_id(url: &Url) -> Option<&str> {
    route(url, "/download/").filter(|id| numeric(id))
}
pub(super) fn thumbnail(url: &Url) -> Option<(&str, &str)> {
    let (id, name) = route(url, "/files/img/")?.split_once('/')?;
    let rev = name.strip_suffix("_t.png")?;
    (numeric(id) && prefix(rev)).then_some((id, rev))
}
fn reviewed(row: &Value) -> bool {
    let category = row["category"]["slug"].as_str().unwrap_or_default();
    let slug = row["slug"].as_str().unwrap_or_default();
    let publisher = &row["uploader"];
    matches!(
        category,
        "items-2d"
            | "icons"
            | "tilesets"
            | "nature"
            | "props"
            | "buildings"
            | "characters-3d"
            | "vehicles"
            | "food"
    ) && !slug
        .split('-')
        .any(|word| matches!(word, "bomb" | "sword" | "weapon" | "axe" | "shield"))
        && row["license"]["id"] == "cc0"
        && row["license"]["name"] == "CC0 1.0"
        && row["license"]["url"] == LICENSE
        && publisher["username"] == "kitpile"
        && publisher["url"] == CREATOR
        && publisher["name"] == "Kitpile"
        && matches!(
            (
                row["author"]["name"].as_str(),
                row["author"]["url"].as_str()
            ),
            (Some("Quaternius"), Some("https://quaternius.com"))
                | (Some("Kay Lousberg"), Some("https://kaylousberg.com"))
                | (Some("Kitpile"), Some(CREATOR))
        )
        && matches!(
            (row["type"].as_str(), row["file"]["format"].as_str()),
            (Some("3d"), Some("glb")) | (Some("2d"), Some("png"))
        )
}

fn project(row: &Value) -> Result<RemoteAsset> {
    if !reviewed(row) {
        return Err("No approved Kitpile file for this listing".into());
    }
    let slug = require(row, "slug")?;
    let number = number(slug)?;
    let file = &row["file"];
    let filename = require(file, "name")?;
    let format = require(file, "format")?;
    let size = require_positive(file, "size_bytes")?;
    let download = require(row, "download_url")?;
    let title = require(&row["title"], "en")?;
    let page = require(&row["url"], "en")?;
    let credit = require(row, "attribution")?;
    let creator = require(&row["author"], "name")?;
    let preview = require(row, "thumbnail_url")?;
    let image = http::clean_url(preview)?;
    let (id, revision) = thumbnail(&image).ok_or("Invalid Kitpile preview")?;
    validate_path(filename)?;
    if number != id
        || row["id"].as_u64().map(|v| v.to_string()).as_deref() != Some(number)
        || download_id(&http::clean_url(download)?) != Some(number)
        || page != format!("{BASE}/en/assets/{slug}")
        || !credit.contains(creator)
        || !credit.contains("CC0")
        || !credit.contains(page)
        || filename.contains('/')
        || !filename.ends_with(&format!(".{format}"))
        || !filename
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        || size > FILE_LIMIT
        || !row["ai_generated"].is_boolean()
        || !row["downloads"].is_u64()
    {
        return Err("Kitpile file, provenance or revision changed".into());
    }
    let mut item = initial(
        SOURCE,
        slug,
        title,
        if format == "png" { "Sprite" } else { "Model" },
        LICENSE,
    )?;
    item.creator = creator.into();
    item.description = require(&row["description"], "en")?.into();
    item.published = Some(require(row, "published_at")?.into());
    item.preview_url = Some(preview.into());
    item.version = Some(revision.into());
    item.tags = strings(&row["tags"]);
    for v in [
        &row["style"]["name"]["en"],
        &row["category"]["name"]["en"],
        &row["theme"],
    ] {
        if let Some(term) = v.as_str().filter(|s| !s.is_empty()) {
            item.tags.push(term.into());
        }
    }
    let animations = strings(&row["animations"]);
    if !animations.is_empty() {
        item.tags.push("animated".into());
    }
    item.variants.push(Variant {
        id: format.into(),
        format: format.into(),
        filename: filename.into(),
        bytes: Some(size),
        url: download.into(),
        ..Default::default()
    });
    item.metadata = json!({
        "creator_url":row["author"]["url"],"publisher":"Kitpile","publisher_url":CREATOR,
        "original_url":page,"provider_id":number,"download_count":row["downloads"],
        "ai_generated":row["ai_generated"],"attribution":credit,"published_at":row["published_at"],
        "category":row["category"]["slug"],"style":row["style"]["slug"],"theme":row["theme"],
        "triangles":row["triangles"],"animations":animations,"animated":!animations.is_empty(),
        "clip_count":animations.len(),"original_filename":filename,
        "license_evidence":"CC0 1.0 offer and author credit in the Kitpile API",
        "delivery":{"sha256_prefix":revision,"bits":48,"evidence":"Observed prefix in the thumbnail and delivery paths. Kitpile supplies no full SHA-256. The library computes the complete hash locally."}
    });
    Ok(item)
}

fn request(url: &str) -> Result<Value> {
    fetch_json(SOURCE, &http::clean_url(url)?, None)?
        .map(|response| response.body)
        .ok_or_else(|| "Missing Kitpile response".into())
}
pub(super) fn details(id: &str) -> Result<RemoteAsset> {
    number(id)?;
    project(&request(&format!("{API}/{id}"))?)
}

/// Process the small CC0 collection locally, so a user query is never sent
/// and unsupported results cannot create gaps or false counts in paging.
pub(super) fn catalog(first: &Value) -> Result<Vec<RemoteAsset>> {
    let total = first["total"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n > 0 && n <= PER_PAGE * PAGE_BUDGET)
        .ok_or("Kitpile collection size needs review")?;
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for page in 1..=total.div_ceil(PER_PAGE) {
        let other;
        let data = if page == 1 {
            first
        } else {
            other = request(&format!("{API}?license=cc0&page={page}"))?;
            &other
        };
        let assets = data["assets"]
            .as_array()
            .ok_or("Missing Kitpile listings")?;
        if data["page"] != page
            || data["per_page"] != PER_PAGE
            || data["total"] != total
            || assets.len() != PER_PAGE.min(total - (page - 1) * PER_PAGE)
        {
            return Err("Kitpile collection changed during paging. Refresh this source".into());
        }
        for row in assets {
            if !seen.insert(require_positive(row, "id")?) {
                return Err("Kitpile repeated a listing. Refresh this source".into());
            }
            if reviewed(row) {
                rows.push(project(row)?);
            }
        }
    }
    if rows.is_empty() {
        return Err("No reviewed Kitpile listings available".into());
    }
    Ok(rows)
}

fn location(file: &Variant, revision: Option<&str>, relative: &str) -> Result<Url> {
    let original = http::clean_url(&file.url)?;
    let id = download_id(&original).ok_or("Unrecognized Kitpile file")?;
    let revision = revision
        .filter(|s| prefix(s))
        .ok_or("Missing Kitpile revision")?;
    if relative != format!("/files/dl/{id}/{revision}/{}", file.filename)
        || file.filename.contains('/')
        || validate_path(&file.filename).is_err()
    {
        return Err("Kitpile delivery does not match the selected file".into());
    }
    http::clean_url(&format!("{BASE}{relative}"))
}

pub(super) fn redirect(response: &Response, file: &Variant, revision: Option<&str>) -> Result<Url> {
    if response.status() != StatusCode::FOUND {
        return Err(http::status_error(SOURCE, response));
    }
    let relative = response
        .headers()
        .get(header::LOCATION)
        .and_then(|h| h.to_str().ok())
        .ok_or("Missing Kitpile redirect")?;
    location(file, revision, relative)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row() -> Value {
        json!({
            "slug":"test-tree-1","id":1,"category":{"slug":"nature"},"type":"2d","title":{"en":"Test Tree"},
            "file":{"name":"test-tree.png","format":"png","size_bytes":2436},
            "url":{"en":"https://kitpile.com/en/assets/test-tree-1"},"thumbnail_url":"https://kitpile.com/files/img/1/710bccb4e703_t.png",
            "download_url":"https://kitpile.com/download/1","author":{"name":"Kitpile","url":CREATOR},
            "uploader":{"username":"kitpile","name":"Kitpile","url":CREATOR},
            "description":{"en":"A sample tree."},"animations":[],"tags":["tree"],"ai_generated":true,
            "attribution":"Test Tree by Kitpile (CC0 1.0) — https://kitpile.com/en/assets/test-tree-1",
            "license":{"name":"CC0 1.0","id":"cc0","url":LICENSE},"downloads":0,"published_at":"2026-11-22"
        })
    }

    #[test]
    fn offers_require_publisher_author_and_exact_identity() {
        let mut page = json!({"page":1,"total":1,"per_page":24,"assets":[row()]});
        let accepted = catalog(&page).unwrap();
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].metadata["download_count"], 0);
        assert_eq!(accepted[0].metadata["ai_generated"], true);
        assert!(accepted[0].metadata["sha256"].is_null());
        for (path, value) in [
            ("/license/id", "cc-by-4.0"),
            ("/license/url", "https://example.org/license"),
            ("/uploader/name", "Guest"),
            ("/author/url", "https://example.org/"),
            ("/slug", "test-tree-2"),
            (
                "/thumbnail_url",
                "https://kitpile.com/files/img/2/710bccb4e703_t.png",
            ),
            ("/download_url", "https://kitpile.com/download/1?private=1"),
            ("/file/name", "../pic.png"),
        ] {
            let mut altered = row();
            *altered.pointer_mut(path).unwrap() = json!(value);
            assert!(project(&altered).is_err(), "{path}");
        }
        page["total"] = json!(PAGE_BUDGET * PER_PAGE + 1);
        assert!(catalog(&page).is_err());
        assert!(crate::identify_url("https://kitpile.com/en/assets/test-tree-0").is_err());
        assert!(crate::identify_url("https://kitpile.com/download/1").is_err());
        assert!(
            crate::identify_url("https://kitpile.com/en/assets/test-tree-1?key=secret").is_err()
        );
    }

    #[test]
    fn redirect_and_partial_digest_are_both_bound_to_reviewed_revision() {
        let item = project(&row()).unwrap();
        let file = &item.variants[0];
        let revision = item.version.as_deref();
        let exact = "/files/dl/1/710bccb4e703/test-tree.png";
        assert_eq!(
            location(file, revision, exact).unwrap().as_str(),
            format!("{BASE}{exact}")
        );
        for route in [
            format!("https://example.org{exact}"),
            format!("{exact}?auth=private"),
            exact.replace("/1/", "/2/"),
            exact.replace("710bccb4e703", "710bccb4e704"),
            exact.replace("test-tree", "other"),
        ] {
            assert!(location(file, revision, &route).is_err());
        }
        let digest = "710bccb4e703b33cd1a6b4de48e3980f42e093da81a177a13053d018fc731372";
        assert!(digest_matches(revision, digest));
        assert!(!digest_matches(None, digest));
        assert!(!digest_matches(Some("710bc"), digest));
        assert!(!digest_matches(Some("710bccb4e704"), digest));
        assert!(!digest_matches(revision, &digest[..12]));
    }
}
