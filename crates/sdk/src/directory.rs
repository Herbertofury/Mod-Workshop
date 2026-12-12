//! Reviewed public entry points, distinct from any authenticated service.
use crate::{Result, msg};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::OnceLock};
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub home: String,
    pub login: Option<String>,
    pub library: Option<String>,
    pub help: Option<String>,
    pub note: String,
    pub kind: String,
    pub evidence: String,
    pub private: bool,
}
#[derive(Deserialize)]
struct Directory {
    schema: u32,
    sites: Vec<Route>,
}
fn validate(raw: &str) -> Result<Vec<Route>> {
    let d: Directory = serde_json::from_str(raw).map_err(msg)?;
    if d.schema != 1 {
        return Err("Unknown account directory".into());
    }
    let mut ids = BTreeSet::new();
    for route in &d.sites {
        if !ids.insert(&route.id)
            || route.id.is_empty()
            || route.id.len() > 120
            || !route
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err("Invalid account directory ID".into());
        }
        if !matches!(
            route.kind.as_str(),
            "public" | "browser" | "official-client" | "review"
        ) {
            return Err(format!("Unrecognized account method for {}", route.id));
        }
        if route.private != crate::lab::Site::from_id(&route.id).is_ok() {
            return Err("Private account route must be kept separate".into());
        }
        for raw in [
            Some(&route.home),
            route.login.as_ref(),
            route.help.as_ref(),
            route.library.as_ref(),
            Some(&route.evidence),
        ]
        .into_iter()
        .flatten()
        {
            let url = url::Url::parse(raw).map_err(msg)?;
            if url.scheme() != "https"
                || url.domain().is_none()
                || url.password().is_some()
                || !url.username().is_empty()
                || url.query().is_some()
                || url.fragment().is_some()
                || url.port().is_some()
            {
                return Err(format!("Unverified account entry for {}", route.id));
            }
        }
    }
    Ok(d.sites)
}
pub fn all() -> Result<&'static [Route]> {
    static DATA: OnceLock<Result<Vec<Route>>> = OnceLock::new();
    DATA.get_or_init(|| validate(include_str!("../../../spec/account-routes.json")))
        .as_deref()
        .map_err(Clone::clone)
}
/// Aliases remain resolvable but appear only once in the account list.
pub fn public() -> Result<Vec<&'static Route>> {
    let mut seen = BTreeSet::new();
    Ok(all()?
        .iter()
        .filter(|r| !r.private && seen.insert((&r.home, &r.login)))
        .collect())
}
pub fn route(id: &str) -> Option<&'static Route> {
    all().ok()?.iter().find(|r| r.id == id && !r.private)
}
/// Resolve aliases before deduplicating the matching destinations.
pub fn search(query: &str) -> Result<Vec<&'static Route>> {
    let q = query.trim().to_lowercase();
    let mut seen = BTreeSet::new();
    Ok(all()?
        .iter()
        .filter(|r| {
            !r.private
                && (q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.id.contains(&q)
                    || r.note.to_lowercase().contains(&q))
                && seen.insert((&r.home, &r.login))
        })
        .collect())
}
/// Explicitly fetch public website icons or read just their verified local copies.
/// Never accept a caller-supplied URL, or expand one account to its whole catalog.
pub fn artwork(
    ids: &[String],
    fetch: bool,
) -> Result<std::collections::BTreeMap<String, std::path::PathBuf>> {
    use std::{collections::BTreeMap, sync::Mutex};
    if ids.len() > all()?.len() || ids.iter().any(|id| route(id).is_none()) {
        return Err("Select public site IDs from the account directory".into());
    }
    let queue = Mutex::new(ids.iter());
    let files = Mutex::new(BTreeMap::new());
    let cache = crate::config().join("artwork");
    std::thread::scope(|scope| {
        for _ in 0..ids.len().min(if fetch { 6 } else { 3 }) {
            scope.spawn(|| {
                let next = || queue.lock().ok().and_then(|mut q| q.next());
                while let Some(id) = next() {
                    let path = if fetch {
                        crate::online::fetch_account_icon(id, &cache).ok()
                    } else {
                        crate::online::cached_site_icon(id, &cache).ok().flatten()
                    };
                    if let Some(p) = path
                        && let Ok(mut result) = files.lock()
                    {
                        result.insert(id.clone(), p);
                    }
                }
            });
        }
    });
    files
        .into_inner()
        .map_err(|_| "Artwork refresh failed".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_adapters_covered_and_private_sites_isolated() {
        let sites = public().unwrap();
        assert!(artwork(&["https://example.org".into()], false).is_err());
        for s in crate::lab::SITES {
            assert!(artwork(&[s.id.to_owned()], false).is_err())
        }
        assert!(
            search("hugging-face")
                .unwrap()
                .iter()
                .any(|r| r.id == "hugging-face")
        );
        assert!(
            search("poly-haven")
                .unwrap()
                .iter()
                .any(|r| r.id == "poly-haven")
        );
        assert_eq!(sites.len(), search("").unwrap().len());
        assert!(sites.len() >= 18);
        assert!(sites.iter().all(|s| !s.private));
        for id in crate::online::sources()
            .into_iter()
            .chain(crate::online::manual_sources().into_iter().map(|p| p.id))
        {
            assert!(route(&id).is_some(), "missing: {id}");
        }
        for s in crate::lab::SITES {
            assert!(route(s.id).is_none());
            assert!(
                all()
                    .unwrap()
                    .iter()
                    .any(|r| r.id == s.id && r.login == Some(s.login()) && r.private)
            );
        }
        let raw = include_str!("../../../spec/account-routes.json");
        assert!(
            validate(&raw.replace("https://github.com/login", "https://a:b@example.org/")).is_err()
        );
    }
}
