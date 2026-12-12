//! Shared library query language. Unrecognized prefixes stay ordinary text.
use crate::{Asset, Library, bad, disk::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SmartCollection {
    pub name: String,
    pub query: String,
}

pub(crate) fn document(a: &Asset) -> String {
    let mut doc =
        String::with_capacity(384 + a.name.len() + a.path.len() + a.source.description.len());
    let s = &a.source;
    for piece in [
        &a.name,
        &a.category,
        &a.format,
        &a.sha256,
        &a.id,
        &a.path,
        &a.notes,
        &s.title,
        &s.creator,
        &s.publisher,
        &s.url,
        &s.site,
        &s.source_id,
        &s.filename,
        &s.game,
        &s.franchise,
        &s.license,
        &s.description,
        &s.variant,
        &s.version,
        &s.rights.credit,
        &s.rights.restrictions,
    ]
    .into_iter()
    .chain(a.tags.iter())
    .chain(s.tags.iter())
    .chain(a.collections.iter())
    .chain(a.projects.iter())
    .chain(a.fields.keys())
    .chain(a.fields.values())
    .chain(a.dependencies.iter().map(|d| &d.path))
    {
        doc.push_str(piece);
        doc.push('\n');
    }
    fn append_json(doc: &mut String, value: &serde_json::Value) {
        match value {
            serde_json::Value::Null => doc.push_str("null"),
            serde_json::Value::Object(v) if v.is_empty() => doc.push_str("{}"),
            _ => doc.push_str(&value.to_string()),
        }
    }
    append_json(&mut doc, &a.technical);
    if !s.extra.is_null() {
        append_json(&mut doc, &s.extra)
    }
    if doc.is_ascii() {
        doc.make_ascii_lowercase();
        doc
    } else {
        doc.to_lowercase()
    }
}

#[derive(Default)]
struct Query(Vec<(bool, String)>);

impl Query {
    fn parse(query: &str) -> Self {
        let mut out = Self::default();
        let mut in_quote = false;
        let mut word = String::new();
        for c in query.to_lowercase().chars().chain([' ']) {
            if c == '"' {
                in_quote = !in_quote;
                continue;
            }
            if c.is_whitespace() && !in_quote {
                if !word.is_empty() {
                    let exclude = word.starts_with('-') && word.len() > 1;
                    if exclude {
                        word.remove(0);
                    }
                    out.0.push((exclude, std::mem::take(&mut word)));
                }
            } else {
                word.push(c);
            }
        }
        if !word.trim().is_empty() {
            out.0.push((false, word.trim().into()));
        }
        out
    }
    fn score(&self, a: &Asset, doc: &str) -> Option<i32> {
        if self.0.is_empty() {
            return Some(0);
        }
        let mut relevance = 0;
        let source = &a.source;
        let title = if a.name.is_ascii() {
            doc.get(..a.name.len())
                .map(std::borrow::Cow::Borrowed)
                .unwrap_or_else(|| std::borrow::Cow::Owned(a.name.to_lowercase()))
        } else {
            std::borrow::Cow::Owned(a.name.to_lowercase())
        };
        for (exclude, word) in &self.0 {
            let (field, v) = word.split_once(':').unwrap_or(("", word));
            let contains = |s: &str| s.to_lowercase().contains(v);
            let eq = |s: &str| s.to_lowercase() == v;
            let yes = |flag: bool| {
                matches!(
                    (v, flag),
                    ("true" | "yes" | "1", true) | ("false" | "no" | "0", false)
                )
            };
            let found = match field {
                "creator" | "author" => contains(&source.creator),
                "game" => contains(&source.game),
                "franchise" => contains(&source.franchise),
                "site" | "source" => contains(&source.site),
                "type" | "category" => contains(&a.category),
                "format" | "ext" => eq(&a.format),
                "license" => contains(&source.license),
                "commercial" => source.rights.commercial.is_some_and(yes),
                "redistributable" => source.rights.redistribution.is_some_and(yes),
                "free" => source.extra["free"].as_bool().is_some_and(yes),
                "favorite" | "favourite" => yes(a.favorite),
                "linked" => yes(a.linked),
                "mature" => yes(a.source.mature),
                "rating" => v.parse::<u8>() == Ok(a.rating),
                "tag" => a.tags.iter().chain(source.tags.iter()).any(|s| eq(s)),
                "collection" => a.collections.iter().any(|s| eq(s)),
                "project" => a.projects.iter().any(|s| eq(s)),
                "id" => a.id.starts_with(v),
                "sha256" => a.sha256.starts_with(v),
                "name" => contains(&a.name),
                "width" | "height" | "channels" | "meshes" | "triangles" | "vertices" | "bones"
                | "animations" => a.technical[field]
                    .as_u64()
                    .is_some_and(|num| number(v, num)),
                "size" | "bytes" => number(v, a.bytes),
                _ => doc.contains(word),
            };
            if found == *exclude {
                return None;
            }
            if !*exclude {
                relevance += if title == v {
                    16
                } else if title.starts_with(v) {
                    8
                } else if title.contains(v) {
                    4
                } else if a.tags.iter().chain(source.tags.iter()).any(|s| eq(s)) {
                    2
                } else {
                    1
                };
            }
        }
        Some(relevance)
    }
}

fn number(word: &str, n: u64) -> bool {
    for op in [">=", "<=", ">", "<", "=", ""] {
        if let Some(raw) = word.strip_prefix(op) {
            let Ok(value) = raw.parse::<u64>() else {
                return false;
            };
            return match op {
                ">=" => n >= value,
                "<=" => n <= value,
                ">" => n > value,
                "<" => n < value,
                _ => n == value,
            };
        }
    }
    false
}

pub(crate) fn matches(a: &Asset, q: &str) -> bool {
    q.trim().is_empty() || Query::parse(q).score(a, &document(a)).is_some()
}

impl Asset {
    /// Prepare once after import or a metadata update. Reuse across view filters.
    pub fn search_document(&self) -> String {
        document(self)
    }
}
impl Library {
    /// Compile a query once per interactive search. The input string must be the
    /// document for the same revision of the record, obtained with search_document.
    pub fn matcher(q: &str) -> impl Fn(&Asset, &str) -> Option<i32> + use<> {
        let query = Query::parse(q);
        move |a, doc| query.score(a, doc)
    }
    /// All results, sorted by relevance, import time, then stable ID.
    pub fn search(&self, query: &str) -> io::Result<Vec<Asset>> {
        self.search_page(query, 0, usize::MAX, |_| true)
            .map(|(items, _)| items)
    }
    /// Count every match and clone just the requested page. The predicate runs
    /// under the catalog read lock, so it must not call back into the library.
    pub fn search_page(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        filter: impl Fn(&Asset) -> bool,
    ) -> io::Result<(Vec<Asset>, usize)> {
        self.search_page_by(query, offset, limit, filter, |_| ())
    }
    /// Apply the selected ordering to the complete set of matching records
    /// before pagination. Equal values retain the standard relevance order.
    pub fn search_page_by<K: Ord>(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        filter: impl Fn(&Asset) -> bool,
        key: impl Fn(&Asset) -> K,
    ) -> io::Result<(Vec<Asset>, usize)> {
        let q = Query::parse(query);
        let db = self.lock()?;
        let mut rows: Vec<_> = db
            .data
            .items
            .values()
            .filter(|a| self.visible(a))
            .filter_map(|a| {
                let score = if q.0.is_empty() {
                    0
                } else {
                    q.score(a, &db.data.text[&a.id])?
                };
                filter(a).then(|| {
                    (
                        (
                            key(a),
                            std::cmp::Reverse(score),
                            std::cmp::Reverse(a.imported_at),
                            a.id.as_str(),
                        ),
                        a,
                    )
                })
            })
            .collect();
        let total = rows.len();
        if offset >= total || limit == 0 {
            return Ok((vec![], total));
        }
        let end = offset.saturating_add(limit).min(total);
        type Match<'a, K> = (
            (K, std::cmp::Reverse<i32>, std::cmp::Reverse<u64>, &'a str),
            &'a Asset,
        );
        let rank = |a: &Match<'_, K>, b: &Match<'_, K>| a.0.cmp(&b.0);
        if end < total {
            rows.select_nth_unstable_by(end, rank);
        }
        if offset > 0 {
            rows[..end].select_nth_unstable_by(offset, rank);
        }
        rows[offset..end].sort_unstable_by(rank);
        Ok((
            rows[offset..end].iter().map(|row| row.1.clone()).collect(),
            total,
        ))
    }
    pub fn list(&self) -> io::Result<Vec<Asset>> {
        self.search("")
    }
    pub fn collections(&self) -> io::Result<Vec<String>> {
        Ok(self
            .lock()?
            .data
            .items
            .values()
            .filter(|a| self.visible(a))
            .flat_map(|a| a.collections.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect())
    }
    pub fn duplicates(&self) -> io::Result<BTreeMap<String, Vec<String>>> {
        let mut result = BTreeMap::<String, Vec<String>>::new();
        for a in self.lock()?.data.items.values() {
            if !self.visible(a) {
                continue;
            }
            result
                .entry(a.sha256.clone())
                .or_default()
                .push(a.id.clone());
        }
        result.retain(|_, ids| ids.len() > 1);
        Ok(result)
    }
    /// Content equality, shared source identity and tag overlap, in that order.
    pub fn similar(&self, id: &str) -> io::Result<Vec<Asset>> {
        let db = self.lock()?;
        let asset = db
            .data
            .items
            .get(id)
            .filter(|a| self.visible(a))
            .ok_or_else(|| bad("asset not found"))?;
        let tags: BTreeSet<_> = asset
            .tags
            .iter()
            .chain(asset.source.tags.iter())
            .map(|s| s.to_lowercase())
            .collect();
        let mut matches: Vec<_> = db
            .data
            .items
            .values()
            .filter(|a| a.id != asset.id && self.visible(a))
            .filter_map(|a| {
                let exact = a.sha256 == asset.sha256;
                let same_listing = !asset.source.source_id.is_empty()
                    && a.source.site == asset.source.site
                    && a.source.source_id == asset.source.source_id;
                let shared = a
                    .tags
                    .iter()
                    .chain(a.source.tags.iter())
                    .map(|s| s.to_lowercase())
                    .collect::<BTreeSet<_>>()
                    .intersection(&tags)
                    .count();
                (exact || same_listing || shared > 0).then_some((
                    (exact, same_listing, shared, a.category == asset.category),
                    a,
                ))
            })
            .collect();
        matches.sort_by(|(sa, a), (sb, b)| sb.cmp(sa).then_with(|| a.id.cmp(&b.id)));
        Ok(matches.into_iter().map(|(_, a)| a.clone()).collect())
    }
    fn read_smart(&self) -> io::Result<Vec<SmartCollection>> {
        let path = guarded_join(&self.meta, "smart-collections.json")?;
        if !path.try_exists()? {
            return Ok(vec![]);
        }
        Ok(serde_json::from_slice(&load(&path, 8 * 1024 * 1024)?)?)
    }
    pub fn smart_collections(&self) -> io::Result<Vec<SmartCollection>> {
        let _guard = self.lock()?;
        self.read_smart()
    }
    pub fn save_search(&self, name: &str, query: &str) -> io::Result<()> {
        let _guard = self.lock()?;
        if !safe_text(name) || name.trim().is_empty() || query.trim().is_empty() {
            return Err(bad("enter a label and query"));
        }
        let mut items = self.read_smart()?;
        let name = name.trim();
        items.retain(|c| c.name.to_lowercase() != name.to_lowercase());
        items.push(SmartCollection {
            name: name.into(),
            query: query.trim().into(),
        });
        let bytes = serde_json::to_vec_pretty(&items)?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err(bad("saved searches exceed their safety budget"));
        }
        save(&self.meta.join("smart-collections.json"), &bytes)
    }
}
