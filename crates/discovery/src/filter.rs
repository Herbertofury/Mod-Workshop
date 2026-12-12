//! Filters only inspect the page the caller requested. No hidden per-file
//! queries, provider-wide license assumptions or additional quota usage.
use crate::{RemoteAsset, SearchResult, Source, Variant};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssetFilter {
    pub creator: Option<String>,
    pub license: Option<String>,
    pub commercial: Option<bool>,
    pub format: Option<String>,
    pub kind: Option<String>,
    pub free: Option<bool>,
}

fn text(raw: &Option<String>) -> Option<&str> {
    raw.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn license(raw: &str) -> String {
    let value = raw.trim().to_lowercase();
    match value.as_str() {
        "cc0" | "cc0 1.0" | "cc0-1.0" | "cc0 1.0 universal" => "cc0-1.0".into(),
        _ => value,
    }
}

fn extension(raw: &str) -> String {
    let ext = raw.trim().trim_start_matches('.').to_ascii_lowercase();
    match ext.as_str() {
        "jpeg" => "jpg".into(),
        "tiff" => "tif".into(),
        _ => ext,
    }
}

impl Variant {
    /// Match the downloadable file itself, plus explicitly named archive
    /// payloads (such as ambientCG's 1K-JPG). Dependencies alone do not match.
    pub fn matches_format(&self, format: &str) -> bool {
        let wanted = extension(format);
        !wanted.is_empty()
            && (extension(&self.format) == wanted
                || self.id.eq_ignore_ascii_case(format.trim())
                || self.format.eq_ignore_ascii_case("zip")
                    && self
                        .id
                        .split(['-', '.', '_'])
                        .any(|part| extension(part) == wanted))
    }
}

impl RemoteAsset {
    fn supports_format(&self, format: &str) -> Option<bool> {
        if !self.variants.is_empty() {
            return Some(self.variants.iter().any(|v| v.matches_format(format)));
        }
        // Kitbitz returns per-file booleans before resolving delivery URLs.
        if self.source == Source::Kitbitz.id() {
            let formats = self.metadata["formats"].as_object()?;
            let ext = extension(format);
            return Some(formats.iter().any(|(key, value)| {
                value.as_bool() == Some(true)
                    && (key.eq_ignore_ascii_case(&ext)
                        || ext == "png" && matches!(key.as_str(), "png1x" | "png2x" | "png3x"))
            }));
        }
        None
    }

    /// Returns None if the provider did not report enough evidence. A
    /// definitive mismatch always wins over unknown fields. Commercial use
    /// refers to the recorded copyright license only.
    pub fn matches_filter(&self, filter: &AssetFilter) -> Option<bool> {
        if filter.free.is_some_and(|free| free != self.free) {
            return Some(false);
        }
        let mut matched = Some(true);
        for (value, requested) in [
            (self.creator.as_str(), text(&filter.creator)),
            (self.kind.as_str(), text(&filter.kind)),
        ] {
            if let Some(needle) = requested {
                if value.trim().is_empty() {
                    matched = None;
                } else if !value.to_lowercase().contains(&needle.to_lowercase()) {
                    return Some(false);
                }
            }
        }
        if let Some(wanted) = text(&filter.license) {
            if self.license.trim().is_empty() {
                matched = None;
            } else if license(&self.license) != license(wanted) {
                return Some(false);
            }
        }
        if let Some(wanted) = filter.commercial {
            if license(&self.license) != "cc0-1.0"
                || self.license_url.is_empty()
                || !self.metadata["license_evidence"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
            {
                matched = None;
            } else if !wanted {
                return Some(false);
            }
        }
        if let Some(format) = text(&filter.format) {
            match self.supports_format(format) {
                Some(false) => return Some(false),
                None => matched = None,
                Some(true) => {}
            }
        }
        matched
    }
}

impl SearchResult {
    /// Apply a filter to a fetched page, including a manually refreshed page.
    /// Keep provider totals and cursors relative to the upstream query.
    pub fn apply_filter(&mut self, filter: &AssetFilter) {
        for page in &mut self.providers {
            page.returned = 0;
        }
        self.items.retain(|asset| {
            let result = asset.matches_filter(filter);
            if let Some(page) = self.providers.iter_mut().find(|p| p.source == asset.source) {
                match result {
                    Some(true) => page.returned += 1,
                    None => page.unchecked += 1,
                    Some(false) => {}
                }
            }
            result == Some(true)
        });
    }
}

/// Search exactly the requested page and keep only positive matches.
/// See each provider's unchecked count for records missing required fields.
pub fn search_filtered_page(
    query: &str,
    sources: &[String],
    limit: usize,
    offset: usize,
    filter: &AssetFilter,
) -> SearchResult {
    let mut result = crate::search_page(query, sources, limit, offset);
    result.apply_filter(filter);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProviderPage;
    use serde_json::json;

    #[test]
    fn license_and_personal_credit_require_evidence() {
        let mut item = RemoteAsset {
            source: "polyhaven".into(),
            creator: "André, Second Artist".into(),
            kind: "3D Model".into(),
            license: "CC0-1.0".into(),
            license_url: "https://polyhaven.com/license".into(),
            free: true,
            ..Default::default()
        };
        let filter = AssetFilter {
            creator: Some(" ANDRÉ ".into()),
            kind: Some("model".into()),
            license: Some("CC0".into()),
            commercial: Some(true),
            free: Some(true),
            ..Default::default()
        };
        assert_eq!(item.matches_filter(&filter), None);
        item.metadata = json!({"license_evidence":"provider asset policy"});
        assert_eq!(item.matches_filter(&filter), Some(true));
        item.creator.clear();
        assert_eq!(item.matches_filter(&filter), None);
        item.license = "CC0-like".into();
        assert_eq!(item.matches_filter(&filter), Some(false));
        item.free = false;
        assert_eq!(item.matches_filter(&filter), Some(false));
        assert_eq!(item.matches_filter(&AssetFilter::default()), Some(true));
    }

    #[test]
    fn page_filter_preserves_cursor_and_reports_missing_fields() {
        let first = RemoteAsset {
            source: "kitbitz".into(),
            metadata: json!({"formats":{"svg":true,"png1x":true,"png2x":false}}),
            ..Default::default()
        };
        let mut empty = first.clone();
        empty.metadata = serde_json::Value::Null;
        let mut negative = first.clone();
        negative.metadata = json!({"formats":{"svg":true, "png1x":false}});
        let mut page = SearchResult {
            providers: vec![ProviderPage {
                source: "kitbitz".into(),
                returned: 3,
                total: 10,
                next_offset: Some(3),
                ..Default::default()
            }],
            items: vec![first.clone(), empty, negative],
            ..Default::default()
        };
        page.apply_filter(&AssetFilter {
            format: Some(".PNG".into()),
            ..Default::default()
        });
        assert_eq!(page.items, [first]);
        let stats = &page.providers[0];
        assert_eq!((stats.total, stats.returned, stats.unchecked), (10, 1, 1));
        assert_eq!(stats.next_offset, Some(3));
        let zip = Variant {
            format: "zip".into(),
            id: "1K-JPG".into(),
            ..Default::default()
        };
        assert!(zip.matches_format(".jpeg"));
        assert!(zip.matches_format("zip"));
        assert!(!zip.matches_format("png"));
    }
}
