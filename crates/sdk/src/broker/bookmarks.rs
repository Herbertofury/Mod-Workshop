//! Agent bookmarks use one dedicated local partition. A grant never selects
//! an account, follows a link or imports the user's own saved items.
use crate::{
    Result, directory,
    library::follows::{Entry, Kind, Store},
    online,
};
use sha2::{Digest, Sha256};
use std::path::Path;

const ACCOUNT: &str = "agent-public-links-v1";
const INVALID: &str = "Choose a supported public HTTPS item page without account or delivery data";
const STORAGE: &str = "The local agent bookmark partition needs review";

fn approved_segment(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let word = lower.trim_start_matches(['-', '_']);
    !word.is_empty()
        && !word.starts_with("sk-")
        && ![
            "ghp_",
            "gho_",
            "ghs_",
            "ghu_",
            "ghr_",
            "github_pat_",
            "hf_",
            "bearer",
            "cookie",
            "password",
            "secret",
            "signature",
            "token",
            "session",
            "auth",
            "login",
            "logout",
            "signin",
            "signup",
            "account",
            "credential",
            "oauth",
            "private",
            "apikey",
            "api-key",
            "api_key",
            "access-key",
            "download",
            "checkout",
            "payment",
            "billing",
        ]
        .iter()
        .any(|s| lower.contains(s))
        && !matches!(
            word,
            "profile"
                | "settings"
                | "user"
                | "users"
                | "me"
                | "admin"
                | "callback"
                | "reset"
                | "recovery"
                | "inbox"
                | "invites"
                | "purchases"
                | "notifications"
                | "keys"
                | "dashboard"
                | "connections"
                | "followers"
                | "following"
                | "stars"
        )
}

/// Build a canonical local favorite from the URL only. No network call.
pub fn entry(raw: &str) -> Result<Entry> {
    if raw.len() > 600
        || !raw.is_ascii()
        || raw.contains(['%', '?', '#', '@', '\\'])
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(INVALID.into());
    }
    let parsed = url::Url::parse(raw).map_err(|_| INVALID)?;
    if parsed.as_str() != raw
        || parsed.scheme() != "https"
        || parsed.port().is_some()
        || !parsed
            .domain()
            .is_some_and(|host| host.split('.').all(approved_segment))
        || parsed.path().contains("//")
        || !parsed
            .path()
            .trim_matches('/')
            .split('/')
            .all(approved_segment)
    {
        return Err(INVALID.into());
    }
    let url = raw.trim_end_matches('/');
    let source = if let Ok(listing) = online::manual_listing(url) {
        listing.provider.id
    } else {
        let (source, _) = online::identify_url(url).map_err(|_| INVALID)?;
        if !matches!(
            source.as_str(),
            "polyhaven" | "ambientcg" | "3dassets" | "kitbitz" | "kitpile"
        ) {
            return Err(INVALID.into());
        }
        source
    };
    let site = directory::route(&source).ok_or(INVALID)?;
    let name = url.rsplit('/').next().ok_or(INVALID)?;
    let expected = Entry {
        kind: Kind::Favorite,
        id: format!("{:x}", Sha256::digest(url.as_bytes())),
        title: format!("{} · {name}", site.name),
        url: url.into(),
        collections: vec![],
    };
    let normalized = expected.clone().canonical("local").map_err(|_| INVALID)?;
    if normalized != expected {
        return Err(INVALID.into());
    }
    Ok(normalized)
}

fn store(root: &Path) -> Result<Store> {
    Store::open(root, "local", ACCOUNT).map_err(|_| STORAGE.into())
}

/// Explicit human review view. No hidden fields or previous saved records.
pub fn list(root: &Path) -> Result<Vec<Entry>> {
    let records = store(root)?.list().map_err(|_| STORAGE)?;
    let mut entries = Vec::new();
    for r in records {
        if r.remote.is_some()
            || r.conflict
            || r.pending
            || entry(&r.entry.url).map_err(|_| STORAGE)? != r.entry
        {
            return Err(STORAGE.into());
        }
        if r.saved {
            entries.push(r.entry)
        }
    }
    Ok(entries)
}

pub(super) fn save(root: &Path, url: &str) -> Result<Entry> {
    let e = entry(url)?;
    list(root)?;
    store(root)?.save(e.clone()).map_err(|_| STORAGE)?;
    Ok(e)
}

pub(super) fn unsave(root: &Path, id: &str) -> Result<()> {
    if id.len() != 64
        || !id
            .bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
        || !list(root)?.iter().any(|e| e.id == id)
    {
        return Err("Choose an active agent bookmark ID".into());
    }
    store(root)?
        .unsave(Kind::Favorite, id)
        .map_err(|_| STORAGE)?;
    Ok(())
}
