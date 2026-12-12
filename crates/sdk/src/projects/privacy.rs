//! Allow only provider pages and known license records into project metadata.
//! No network lookup is needed. The library's private record stays untouched.
use super::*;
use url::Url;

pub(crate) fn plain(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    text.len() <= 2048
        && !text
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        && !lower.contains('\\')
        && ![
            "//",
            ":/",
            "www.",
            "file:",
            "mailto:",
            "data:",
            "%3a",
            "%2f",
            "?",
            "bearer ",
            "session=",
            "signature=",
            "token=",
            "password=",
            "api_key=",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
        && !text.split_whitespace().any(|word| {
            word.starts_with('/')
                || word
                    .split_once('@')
                    .is_some_and(|(a, b)| !a.is_empty() && b.contains('.'))
        })
}

fn https(raw: &str) -> Option<Url> {
    if raw.len() > 2048 || raw.contains(['#', '\\', '@']) || raw.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.as_str() == raw
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.domain().is_some())
    .then_some(url)
}

fn listing(source: &str, raw: &str) -> bool {
    if raw.is_empty() {
        return true;
    }
    let Some(url) = https(raw) else { return false };
    if source == "blender"
        && url.domain() == Some("extensions.blender.org")
        && url.query().is_none()
        && let Some(name) = url
            .path()
            .trim_end_matches('/')
            .strip_prefix("/asset-libraries/")
    {
        return !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    }
    if url.domain() != Some("cdn.extensions.blender.org")
        && online::identify_url(raw)
            .is_ok_and(|(provider, _)| online::source_id(source).is_ok_and(|s| s == provider))
    {
        return true;
    }
    online::manual_listing(raw).is_ok_and(|entry| entry.provider.id == source)
        && broker::bookmarks::entry(raw).is_ok()
}

fn license(raw: &str, page: &str) -> bool {
    if raw.is_empty() || raw == page {
        return true;
    }
    let Some(url) = https(raw) else { return false };
    if url.query().is_some() {
        return false;
    }
    let path = url.path().trim_end_matches('/');
    match url.domain().unwrap_or_default() {
        "creativecommons.org" => matches!(
            path,
            "/publicdomain/zero/1.0"
                | "/licenses/by/4.0"
                | "/licenses/by-sa/4.0"
                | "/licenses/by-nc/4.0"
                | "/licenses/by-nc-sa/4.0"
        ),
        "polyhaven.com" | "docs.ambientcg.com" | "3dassets.dev" | "kitpile.com" => {
            matches!(path, "/license" | "/en/license")
        }
        "kitbitz.art" => path == "/docs/license",
        "hipdiscovery.github.io" => path == "/Free-Sound-Effects/licenses/kenney-interface.txt",
        "github.com" | "huggingface.co" => {
            let Some((repo, rest)) = raw.rsplit_once("/blob/") else {
                return false;
            };
            let Some((revision, proof)) = rest.split_once('/') else {
                return false;
            };
            let file = proof.rsplit('/').next().unwrap_or_default();
            let prefix = format!("{repo}/blob/{revision}/");
            let leaf = file.to_ascii_lowercase();
            page.starts_with(&prefix)
                && revision.len() == 40
                && revision.bytes().all(|v| v.is_ascii_hexdigit())
                && (!proof.contains('/')
                    || matches!(
                        proof,
                        "addons/kaykit_character_pack_adventures/LICENSE.txt"
                            | "addons/kaykit_character_pack_skeletons/LICENSE.txt"
                            | "addons/kaykit_dungeon_remastered/Assets/LICENSE.txt"
                    ))
                && matches!(
                    leaf.as_str(),
                    "license"
                        | "license.txt"
                        | "license.md"
                        | "licenses.md"
                        | "readme.md"
                        | "license%20file.txt"
                )
        }
        _ => false,
    }
}

fn credit(text: &str, page: &str, terms: &str) -> bool {
    if text.len() > 4096 || text.chars().any(char::is_control) {
        return false;
    }
    // Remove only exact approved links. Keep the surrounding words together
    // when checking for multi-word markers in the remaining attribution.
    let rest = text
        .split_whitespace()
        .filter(|label| *label != page && *label != terms)
        .collect::<Vec<_>>()
        .join(" ");
    plain(&rest)
}

pub(super) fn public(row: &ProjectAsset) -> bool {
    listing(&row.source, &row.url)
        && license(&row.license_url, &row.url)
        && credit(&row.credit, &row.url, &row.license_url)
        && [
            &row.filename,
            &row.creator,
            &row.source,
            &row.source_id,
            &row.version,
            &row.license,
        ]
        .iter()
        .all(|s| plain(s))
}

fn scrub_value(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.retain(|k, _| plain(k));
            for val in map.values_mut() {
                scrub_value(val)
            }
        }
        Value::Array(values) => values.iter_mut().for_each(scrub_value),
        Value::String(s) if !plain(s) => s.clear(),
        _ => {}
    }
}

/// Preserve the shape of existing agent results and the caller's selected local
/// path. Personal annotations, raw transfer data and private links stay local.
pub(crate) fn for_agent(mut item: Asset) -> Asset {
    item.fields.clear();
    item.notes.clear();
    item.projects.clear();
    item.collections.clear();
    item.tags.clear();
    item.favorite = false;
    item.rating = 0;
    item.link_id.clear();
    let s = &mut item.source;
    // Library-generated derivative titles incorporate the master's personal
    // display label. A handoff uses the derivative filename instead.
    if item.derivative.is_some() {
        s.title.clear();
    }
    if !listing(&s.site, &s.url) {
        s.url.clear();
    }
    if !license(&s.license_url, &s.url) {
        s.license_url.clear();
    }
    if !license(&s.rights.evidence_url, &s.url) {
        s.rights.evidence_url.clear();
    }
    if !credit(&s.rights.credit, &s.url, &s.license_url) {
        s.rights.credit.clear();
    }
    s.extra = Value::Null;
    s.description.clear();
    s.download_url.clear();
    s.preview_url.clear();
    s.creator_url.clear();
    s.tags.retain(|tag| plain(tag));
    for field in [
        &mut s.title,
        &mut s.creator,
        &mut s.source_id,
        &mut s.site,
        &mut s.license,
        &mut s.version,
        &mut s.evidence,
        &mut s.file_id,
        &mut s.offer_id,
        &mut s.variant,
        &mut s.publisher,
        &mut s.published,
        &mut s.updated,
        &mut s.game,
        &mut s.franchise,
        &mut s.rights.restrictions,
    ] {
        if !plain(field) {
            field.clear()
        }
    }
    item.name = if s.title.trim().is_empty() {
        Path::new(&s.filename)
            .file_stem()
            .and_then(|v| v.to_str())
            .unwrap_or("Asset")
            .to_owned()
    } else {
        s.title.clone()
    };
    if let Some(d) = &mut item.derivative {
        for label in [
            &mut d.recipe,
            &mut d.quality_changes,
            &mut d.target,
            &mut d.target_version,
        ] {
            if !plain(label) {
                label.clear()
            }
        }
    }
    scrub_value(&mut item.technical);
    item
}
