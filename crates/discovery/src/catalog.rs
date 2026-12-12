//! Bounded public metadata only. Account state and file payloads are never
//! cached here. A provider failure never discards another provider's hits.
use crate::{ProviderPage, RemoteAsset, Result, SOURCES, SearchResult, Source, adapters, http};
use reqwest::{
    StatusCode, Url,
    header::{self, HeaderValue},
};
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(super) struct JsonResponse {
    pub body: Value,
    etag: Option<HeaderValue>,
    modified: Option<HeaderValue>,
}

pub(super) fn fetch_json(
    source: Source,
    url: &Url,
    existing: Option<&Cached>,
) -> Result<Option<JsonResponse>> {
    http::allowed(source)?;
    let content_type = match source {
        Source::HuggingFace | Source::OgaKenney | Source::OgaQuaternius => "text/plain",
        _ => "application/json",
    };
    let mut builder = http::client()?
        .get(url.clone())
        .header(header::ACCEPT, content_type);
    if let Some(old) = existing {
        if let Some(tag) = &old.etag {
            builder = builder.header(header::IF_NONE_MATCH, tag)
        }
        if let Some(date) = &old.modified {
            builder = builder.header(header::IF_MODIFIED_SINCE, date)
        }
    }
    if source == Source::FreesoundLoops {
        crate::loops::reserve()?;
    }
    let response = builder.send().map_err(http::request_error)?;
    if source == Source::FreesoundLoops {
        crate::loops::note_limits(response.headers());
    }
    if response.status() == StatusCode::NOT_MODIFIED
        && existing.is_some_and(|old| old.etag.is_some() || old.modified.is_some())
    {
        return Ok(None);
    }
    // MediaWiki can signal a busy replica with HTTP 200 and Retry-After.
    if response.status() != StatusCode::OK
        || source == Source::Commons && response.headers().contains_key(header::RETRY_AFTER)
    {
        return Err(http::status_error(source, &response));
    }
    if !response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|v| {
            v.split(';')
                .next()
                .is_some_and(|s| s.trim().eq_ignore_ascii_case(content_type))
        })
    {
        return Err("Expected source metadata. Check access in the browser".into());
    }
    let etag = response.headers().get(header::ETAG).cloned();
    let modified = response.headers().get(header::LAST_MODIFIED).cloned();
    let bytes = http::bounded_bytes(response, http::JSON_LIMIT)?;
    if source == Source::Blender {
        crate::blender::verify_catalog(url, &bytes)?;
    }
    // Process JSON Lines one record at a time after checking the complete
    // manifest digest. This avoids a second, expanded copy of every row.
    let body = if matches!(
        source,
        Source::HuggingFace | Source::OgaKenney | Source::OgaQuaternius
    ) {
        Value::String(String::from_utf8(bytes).map_err(|_| "Malformed text catalog")?)
    } else {
        serde_json::from_slice(&bytes).map_err(|_| "Malformed source metadata")?
    };
    Ok(Some(JsonResponse {
        body,
        etag,
        modified,
    }))
}

pub(super) struct Page {
    rows: Vec<RemoteAsset>,
    total: usize,
    index: Vec<SearchTerms>,
}
struct SearchTerms {
    name: String,
    keywords: String,
    description: String,
    popularity: u64,
}

fn normalize(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl SearchTerms {
    fn new(item: &RemoteAsset) -> Self {
        let mut fields = vec![
            item.id.as_str(),
            &item.kind,
            &item.creator,
            &item.source_name,
        ];
        fields.extend(item.tags.iter().map(String::as_str));
        fields.extend(item.variants.iter().map(|v| v.format.as_str()));
        for key in ["category", "categories", "collection", "clips", "members"] {
            match &item.metadata[key] {
                Value::String(s) => fields.push(s),
                Value::Array(values) => fields.extend(values.iter().filter_map(Value::as_str)),
                _ => {}
            }
        }
        Self {
            name: normalize(&item.name),
            keywords: normalize(&fields.join(" ")),
            description: normalize(&item.description),
            popularity: item.metadata["download_count"].as_u64().unwrap_or_default(),
        }
    }

    /// Short tags such as UI, 2D and FX must be complete words. Longer
    /// fragments remain discoverable (e.g. forest in rainforest) at lower rank.
    fn term_weight(haystack: &str, word: &str) -> u32 {
        if !haystack.contains(word) {
            return 0;
        }
        if haystack.split_ascii_whitespace().any(|s| s == word) {
            3
        } else if word.chars().count() < 3 {
            0
        } else if haystack
            .split_ascii_whitespace()
            .any(|s| s.starts_with(word))
        {
            2
        } else {
            1
        }
    }

    fn score(&self, query: &str, words: &[&str]) -> Option<u32> {
        if query.is_empty() {
            return Some(0);
        }
        let mut score = if self.name == query {
            100
        } else if self.name.starts_with(query) {
            50
        } else if self.name.contains(query) {
            20
        } else {
            0
        };
        for word in words {
            let weight = (Self::term_weight(&self.name, word) * 6)
                .max(Self::term_weight(&self.keywords, word) * 3)
                .max(Self::term_weight(&self.description, word));
            if weight == 0 {
                return None;
            }
            score += weight;
        }
        Some(score)
    }
}

impl Page {
    pub(super) fn new(source: Source, rows: Vec<RemoteAsset>, total: usize) -> Self {
        // Some providers publish a complete compact metadata catalog. Compute
        // the searchable strings once, without a per-item network fan-out.
        let index = if source.full_catalog() {
            rows.iter().map(SearchTerms::new).collect()
        } else {
            Vec::new()
        };
        Self { rows, total, index }
    }
    fn matching(
        catalogs: &[Arc<Page>],
        query: &str,
        offset: usize,
        limit: usize,
    ) -> (Vec<RemoteAsset>, usize) {
        use std::cmp::Reverse;
        let q = normalize(query);
        if !query.is_empty() && q.is_empty() {
            return (Vec::new(), 0);
        }
        let words: Vec<_> = q.split_whitespace().collect();
        let mut scores: Vec<_> = catalogs
            .iter()
            .enumerate()
            .flat_map(|(catalog, page)| {
                page.index
                    .iter()
                    .enumerate()
                    .map(move |(i, r)| (catalog, i, r))
            })
            .filter_map(|(catalog, i, r)| {
                let score = r.score(&q, &words)?;

                Some((Reverse((score, r.popularity)), i, catalog))
            })
            .collect();
        scores.sort_unstable();
        // A catalog can annotate identical files from several releases.
        // Group these after ranking so an exact pack search keeps its own
        // title, while all direct links still resolve to their original row.
        if catalogs.iter().any(|catalog| {
            catalog.rows.first().is_some_and(|item| {
                item.source == Source::OgaKenney.id() || item.source == Source::OgaQuaternius.id()
            })
        }) {
            let mut seen = HashSet::new();
            scores.retain(|&(_, i, catalog)| {
                let item = &catalogs[catalog].rows[i];
                item.metadata["sha256"]
                    .as_str()
                    .is_none_or(|sha| seen.insert(sha))
            });
        }
        let count = scores.len();
        let rows = scores
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(_, i, catalog)| catalogs[catalog].rows[i].clone())
            .collect();
        (rows, count)
    }
}

pub(super) struct Cached {
    fetched: Instant,
    page: Arc<Page>,
    etag: Option<HeaderValue>,
    modified: Option<HeaderValue>,
}
type Slot = Arc<Mutex<Option<Cached>>>;

#[derive(Default)]
struct Cache(VecDeque<(String, Slot)>);

// Keep a full multi-release search and several paginated results warm.
// The fixed limit also applies to in-flight requests and stale responses.
const CACHE_SLOTS: usize = 32;

impl Cache {
    fn slot(&mut self, key: &str) -> Result<Slot> {
        let slot = if let Some(i) = self.0.iter().position(|(k, _)| k == key) {
            self.0.remove(i).expect("index just checked").1
        } else {
            if self.0.len() >= CACHE_SLOTS {
                let cold = self
                    .0
                    .iter()
                    .position(|(_, slot)| Arc::strong_count(slot) == 1)
                    .ok_or("Search queue busy. Retry shortly")?;
                self.0.remove(cold);
            }
            Slot::default()
        };
        self.0.push_back((key.to_owned(), slot.clone()));
        Ok(slot)
    }
}

fn page(
    source: Source,
    query: &str,
    limit: usize,
    offset: usize,
    refresh: bool,
) -> Result<(Arc<Page>, Option<String>)> {
    static CATALOG: OnceLock<Mutex<Cache>> = OnceLock::new();
    let url = adapters::search_url(source, query, limit, offset)?;
    let key = if source == Source::Kitbitz {
        format!("{} {offset} {limit} {query}", url)
    } else {
        url.as_str().to_owned()
    };
    let requested = Instant::now();
    let slot = CATALOG
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .slot(&key)?;
    // Lock only the exact page key, never another provider or query.
    let mut old = slot.lock().unwrap_or_else(|e| e.into_inner());
    let ttl = if source.full_catalog() {
        Duration::from_secs(900)
    } else {
        Duration::from_secs(90)
    };
    if let Some(entry) = old.as_ref()
        && (entry.fetched >= requested || !refresh && entry.fetched.elapsed() < ttl)
    {
        return Ok((entry.page.clone(), None));
    }
    let response = if source == Source::Kitbitz {
        crate::kitbitz::search(query, limit, offset).map(|body| {
            Some(JsonResponse {
                body,
                etag: None,
                modified: None,
            })
        })
    } else {
        // The first page cannot validate Kitpile's following pages or
        // the independent structured rights statements on Commons.
        fetch_json(
            source,
            &url,
            old.as_ref()
                .filter(|_| !matches!(source, Source::Kitpile | Source::Commons)),
        )
    };
    let loaded = response.and_then(|response| {
        if let Some(response) = response {
            let page = adapters::parse_page(source, query, &response.body, offset, limit)?;
            *old = Some(Cached {
                fetched: Instant::now(),
                page: Arc::new(page),
                etag: response.etag,
                modified: response.modified,
            });
        } else if let Some(entry) = old.as_mut() {
            entry.fetched = Instant::now();
        }
        Ok(())
    });
    if let Some(entry) = old.as_ref() {
        Ok((entry.page.clone(), loaded.err()))
    } else {
        Err(loaded
            .err()
            .unwrap_or_else(|| "No response from source".into()))
    }
}

struct ProviderResult {
    rows: Vec<RemoteAsset>,
    page: ProviderPage,
    warning: Option<String>,
}

/// Providers publishing one catalog use a single conditional revalidation
/// for details. Never turn stale cache data into a fresh download plan.
pub(super) fn item(source: Source, id: &str, refresh: bool) -> Result<RemoteAsset> {
    if !source.full_catalog() {
        return Err("Expected a complete public catalog".into());
    }
    let key = if release_keys(source).is_empty() {
        ""
    } else {
        id.split_once("--").ok_or("Missing release ID")?.0
    };
    let (catalog, error) = page(source, key, 1, 0, refresh)?;
    if let Some(error) = error {
        return Err(error);
    }
    catalog
        .rows
        .iter()
        .find(|item| item.id == id)
        .cloned()
        .ok_or_else(|| "No matching public asset found".to_owned())
}

fn release_keys(source: Source) -> Vec<&'static str> {
    if source == Source::Blender {
        crate::blender::LIBRARIES
            .iter()
            .map(|lib| lib.key)
            .collect()
    } else if source == Source::HuggingFace {
        crate::huggingface::DATASETS.iter().map(|d| d.key).collect()
    } else {
        crate::github::packs(source).iter().map(|p| p.key).collect()
    }
}

/// Pack metadata stays partitioned by exact reviewed commit. A failed
/// release cannot erase results from the other independent repositories.
fn full_pages(source: Source, refresh: bool) -> Result<(Vec<Arc<Page>>, Option<String>)> {
    let packs = release_keys(source);
    if packs.is_empty() {
        let (catalog, warning) = page(source, "", 1, 0, refresh)?;
        return Ok((vec![catalog], warning));
    }
    std::thread::scope(|scope| {
        let workers = packs
            .into_iter()
            .map(|key| (key, scope.spawn(move || page(source, key, 1, 0, refresh))))
            .collect::<Vec<_>>();
        let mut warnings = Vec::new();
        let mut catalogs = Vec::new();
        for (pack, worker) in workers {
            match worker
                .join()
                .unwrap_or_else(|_| Err("Release worker interrupted".into()))
            {
                Ok((catalog, warning)) => {
                    catalogs.push(catalog);
                    if let Some(msg) = warning {
                        warnings.push(format!("{pack} · {msg}"))
                    }
                }
                Err(msg) => warnings.push(format!("{pack} · {msg}")),
            }
        }
        if catalogs.is_empty() {
            return Err(warnings.join(". "));
        }
        Ok((
            catalogs,
            (!warnings.is_empty()).then(|| warnings.join(". ")),
        ))
    })
}

fn provider(
    source: Source,
    query: &str,
    limit: usize,
    offset: usize,
    refresh: bool,
) -> Result<ProviderResult> {
    let (rows, total, warning) = if source.full_catalog() {
        let (catalogs, warning) = full_pages(source, refresh)?;
        let (rows, total) = Page::matching(&catalogs, query, offset, limit);
        (rows, total, warning)
    } else {
        let step = if matches!(source, Source::ThreeDAssets | Source::Kitbitz) {
            limit.min(100)
        } else {
            limit
        };
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        let mut known = None;
        let mut warning = None;
        let total = loop {
            let current = offset + rows.len();
            let skip = if source == Source::ThreeDAssets {
                current % step
            } else {
                0
            };
            let (segment, error) = page(source, query, step, current - skip, refresh)?;
            if error.is_some() {
                warning = error
            }
            if known.is_some_and(|n| n != segment.total) {
                return Err("Result count changed while paging. Refresh the search".into());
            }
            known = Some(segment.total);
            if current >= segment.total {
                break segment.total;
            }
            if segment.rows.len() <= skip {
                return Err("Source returned an incomplete page. Refresh the search".into());
            }
            for row in segment.rows.iter().skip(skip).take(limit - rows.len()) {
                if !seen.insert(row.id.clone()) {
                    return Err("Repeated listing across pages. Refresh the search".into());
                }
                rows.push(row.clone());
            }
            if rows.len() >= limit || offset + rows.len() >= segment.total {
                break segment.total;
            }
        };
        (rows, total, warning)
    };
    let end = offset + rows.len();
    let page = ProviderPage {
        source: source.id().to_owned(),
        returned: rows.len(),
        unchecked: 0,
        total,
        next_offset: (end < total).then_some(end),
        stale: warning.is_some(),
    };
    Ok(ProviderResult {
        rows,
        page,
        warning,
    })
}

fn combine(
    mut result: SearchResult,
    batches: Vec<(Source, Result<ProviderResult>)>,
) -> SearchResult {
    let mut iterators = Vec::new();
    let mut longest = 0;
    for (source, batch) in batches {
        match batch {
            Ok(batch) => {
                if let Some(reason) = batch.warning {
                    result.errors.push(format!(
                        "{} • Partial or last known results. {reason}",
                        source.name()
                    ))
                }
                result.providers.push(batch.page);
                longest = longest.max(batch.rows.len());
                iterators.push(batch.rows.into_iter());
            }
            Err(msg) => result.errors.push(format!("{} • {msg}", source.name())),
        }
    }
    for _ in 0..longest {
        for it in &mut iterators {
            if let Some(row) = it.next() {
                result.items.push(row)
            }
        }
    }
    result
}

fn run(
    query: &str,
    sources: &[String],
    limit: usize,
    offset: usize,
    refresh: bool,
) -> SearchResult {
    let mut result = SearchResult::default();
    let query = query.trim();
    if !(1..=500).contains(&limit) || offset.checked_add(limit).is_none() {
        result
            .errors
            .push("Request 1–500 results per source and use next_offset for further pages".into());
        return result;
    }
    if query.len() > 512 || query.chars().any(char::is_control) || query.contains("://") {
        result
            .errors
            .push("Enter search words, or use the listing-link action for URLs".into());
        return result;
    }
    let mut selected = Vec::new();
    if sources.is_empty() {
        selected.extend(SOURCES)
    } else {
        for name in sources {
            match Source::parse(name) {
                Ok(source) if !selected.contains(&source) => selected.push(source),
                Ok(_) => {}
                Err(e) => result.errors.push(e),
            }
        }
    }
    let batches = std::thread::scope(|scope| {
        let workers: Vec<_> = selected
            .into_iter()
            .map(|source| {
                let worker = std::thread::Builder::new()
                    .name(format!("mw-{}", source.id()))
                    .spawn_scoped(scope, move || {
                        provider(source, query, limit, offset, refresh)
                    });
                (source, worker)
            })
            .collect();
        workers
            .into_iter()
            .map(|(source, worker)| {
                let batch = match worker {
                    Ok(worker) => worker
                        .join()
                        .unwrap_or_else(|_| Err("Search worker interrupted".into())),
                    Err(_) => Err("Unable to start a search worker".into()),
                };
                (source, batch)
            })
            .collect()
    });
    combine(result, batches)
}

/// Search as many as 'limit' results **per provider**. Empty sources means all.
/// Inspect providers and errors to distinguish an empty page from partial results.
pub fn search(query: &str, sources: &[String], limit: usize) -> SearchResult {
    search_page(query, sources, limit, 0)
}

/// Page a federated query in provider order. Offsets are zero-based, per provider.
pub fn search_page(query: &str, sources: &[String], limit: usize, offset: usize) -> SearchResult {
    run(query, sources, limit, offset, false)
}

/// Manually revalidate even a fresh cached page. Never starts a background timer.
pub fn refresh_page(query: &str, sources: &[String], limit: usize, offset: usize) -> SearchResult {
    run(query, sources, limit, offset, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(name: &str, tags: &[&str], downloads: u64) -> RemoteAsset {
        RemoteAsset {
            name: name.into(),
            tags: tags.iter().map(|s| s.to_string()).collect(),
            metadata: json!({"download_count":downloads}),
            ..Default::default()
        }
    }

    #[test]
    fn rank_titles_and_short_tags_without_json_noise() {
        let rows = vec![
            row("Building", &[], 100),
            row("Rainforest stream", &[], 50),
            row("Canoe", &["forest", "UI"], 700),
            row("Forest", &[], 1),
            row("Forest_Cabin", &["wood"], 5),
        ];
        let catalogs = [Arc::new(Page::new(Source::PolyHaven, rows, 5))];
        let names = |query: &str, offset| {
            Page::matching(&catalogs, query, offset, 2)
                .0
                .into_iter()
                .map(|item| item.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("", 0), ["Canoe", "Building"]);
        assert_eq!(names("UI", 0), ["Canoe"]);
        assert_eq!(names("FOREST", 0), ["Forest", "Forest_Cabin"]);
        assert_eq!(names("forest", 2), ["Rainforest stream", "Canoe"]);
        assert_eq!(names("Forest cabin", 0), ["Forest_Cabin"]);
        assert_eq!(names("forest   wood", 0), ["Forest_Cabin"]);
        assert!(names("null", 0).is_empty());
        assert!(names("---", 0).is_empty());
    }

    #[test]
    fn busy_catalog_entries_are_never_evicted() {
        let mut cache = Cache::default();
        let keys = (0..CACHE_SLOTS)
            .map(|i| cache.slot(&i.to_string()).unwrap())
            .collect::<Vec<_>>();
        assert!(cache.slot("overflow").is_err());
        assert!(Arc::ptr_eq(&keys[2], &cache.slot("2").unwrap()));
        drop(keys);
        assert!(cache.slot("25").is_ok());
        assert_eq!(cache.0.len(), CACHE_SLOTS);
    }

    #[test]
    fn partial_results_keep_requested_source_order() {
        let batch = |source: Source| {
            let name = source.id();
            (
                source,
                Ok(ProviderResult {
                    rows: vec![row(name, &[], 0), row(name, &[], 1)],
                    page: ProviderPage {
                        source: name.into(),
                        returned: 2,
                        total: 2,
                        ..Default::default()
                    },
                    warning: None,
                }),
            )
        };
        let mut failed = batch(Source::AmbientCg);
        failed.1 = Err("offline".to_owned());
        let result = combine(
            SearchResult::default(),
            vec![batch(Source::PolyHaven), failed, batch(Source::Kitbitz)],
        );
        assert_eq!(
            result
                .items
                .iter()
                .map(|item| item.name.as_str())
                .collect::<Vec<_>>(),
            ["polyhaven", "kitbitz", "polyhaven", "kitbitz"]
        );
        assert_eq!(result.errors, ["ambientCG • offline"]);
        assert!(
            search_page("https://example.com", &[], 1, 0)
                .items
                .is_empty()
        );
        assert!(search_page("wood", &[], 2, usize::MAX).items.is_empty());
        assert!(search_page("wood", &[], 501, 0).items.is_empty());
    }
}
