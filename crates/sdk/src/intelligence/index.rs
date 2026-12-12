use super::*;
use features::{Features, key};
use ollama::LocalModel;
use std::collections::{BTreeMap, HashMap};

/// A portable, explicit snapshot. No paths, captions, account data or raw files.
/// Hashed words and numeric vectors are derived metadata, not anonymization.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    version: u32,
    model: Option<Model>,
    dimensions: usize,
    entries: BTreeMap<String, Entry>,
    pub fingerprint: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    binding: String,
    terms: Vec<(u64, u16)>,
    embedding: Vec<i16>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub version: u32,
    pub model: Option<Model>,
    pub dimensions: usize,
    pub entries: usize,
    pub reused: usize,
    pub fingerprint: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub asset: Asset,
    pub score: f32,
    pub reasons: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Page {
    pub total: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub hits: Vec<Hit>,
}
/// An embedding query needs an explicit model, even when reading an index.
/// Local filters always use the library's normal rights and field semantics.
#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    pub offset: usize,
    pub limit: usize,
    pub filter: &'a str,
    pub model: Option<&'a str>,
}
impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: 24,
            filter: "",
            model: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Find<'a> {
    Query(&'a str),
    Similar(&'a str),
}

fn public_items(lib: &Library) -> Result<Vec<Asset>> {
    let mut out = lib.list().map_err(msg)?;
    out.retain(|a| !a.source.mature);
    Ok(out)
}

impl Index {
    fn sign(&self) -> Result<String> {
        digest(&(self.version, &self.model, self.dimensions, &self.entries))
    }
    pub fn validate(&self) -> Result<()> {
        if self.version != 1
            || self.dimensions > 8192
            || self.model.as_ref().is_some_and(|x| !x.valid())
            || self.model.is_none() && self.dimensions != 0
            || self.model.is_some() && !self.entries.is_empty() && self.dimensions == 0
            || self.entries.iter().any(|(id, e)| {
                !hash(id)
                    || !hash(&e.binding)
                    || e.terms.len() > 2048
                    || e.terms.windows(2).any(|w| w[0].0 >= w[1].0)
                    || e.terms.iter().any(|x| !(1..=10).contains(&x.1))
                    || e.embedding.len() != self.dimensions
                    || self.dimensions > 0 && e.embedding.iter().all(|n| *n == 0)
            })
            || self.sign()? != self.fingerprint
        {
            return Err("Invalid semantic index. Rebuild it from the library.".into());
        }
        Ok(())
    }
    pub fn build(
        lib: &Library,
        model: Option<&str>,
        reuse: Option<&Index>,
    ) -> Result<(Index, Report)> {
        if let Some(old) = reuse {
            old.validate()?
        }
        let backend = model.map(|s| LocalModel::new(s, "embedding")).transpose()?;
        let selected = backend.as_ref().map(|b| b.selected.clone());
        if reuse.is_some_and(|r| r.model != selected) {
            return Err(
                "Selected model or digest differs from the previous index. Build a fresh index."
                    .into(),
            );
        }
        let assets = public_items(lib)?;
        let mut entries = BTreeMap::new();
        let mut pending = Vec::new();
        let mut reused = 0;
        let mut dimensions = reuse.map_or(0, |r| r.dimensions);
        for a in &assets {
            let binding = binding(a)?;
            let entry = if let Some(entry) = reuse
                .and_then(|r| r.entries.get(&a.id))
                .filter(|e| e.binding == binding)
            {
                reused += 1;
                entry.clone()
            } else {
                if backend.is_some() {
                    pending.push(a)
                }
                Entry {
                    binding,
                    terms: Features::asset(a).terms(),
                    embedding: vec![],
                }
            };
            entries.insert(a.id.clone(), entry);
        }
        if let Some(backend) = backend {
            for chunk in pending.chunks(16) {
                let input: Vec<_> = chunk.iter().map(|a| features::model_text(a)).collect();
                let rows = backend.embed(&input)?;
                for (a, vector) in chunk.iter().zip(rows) {
                    if dimensions != 0 && vector.len() != dimensions {
                        return Err("Embedding dimensions changed. Build a fresh index.".into());
                    }
                    dimensions = vector.len();
                    entries.get_mut(&a.id).ok_or("Missing index row")?.embedding = vector;
                }
            }
            backend.check()?;
        }
        let mut index = Self {
            version: 1,
            model: selected,
            dimensions,
            entries,
            fingerprint: String::new(),
        };
        index.fingerprint = index.sign()?;
        let report = Report {
            version: 1,
            model: index.model.clone(),
            dimensions,
            entries: index.entries.len(),
            reused,
            fingerprint: index.fingerprint.clone(),
        };
        Ok((index, report))
    }
    /// Query a checked snapshot. Changed, added or missing rows require refresh.
    pub fn find(&self, lib: &Library, input: Find<'_>, options: Options<'_>) -> Result<Page> {
        self.validate()?;
        let assets = public_items(lib)?;
        if assets.len() != self.entries.len() {
            return Err(stale());
        }
        for a in &assets {
            let row = self.entries.get(&a.id).ok_or_else(stale)?;
            if row.binding != binding(a)? {
                return Err(stale());
            }
        }
        self.rank(assets, input, options)
    }
    fn rank(&self, assets: Vec<Asset>, input: Find<'_>, options: Options<'_>) -> Result<Page> {
        if options.limit == 0 {
            return Err("Choose a positive page size".into());
        }
        let mut exact = None;
        let mut source = None;
        let mut vector = vec![];
        let features = match input {
            Find::Query(q) => {
                let f = Features::query(q)?;
                if let Some(model) = &self.model {
                    if options.model != Some(model.name.as_str()) {
                        return Err(
                            "Specify the same local embedding model to query this index".into()
                        );
                    }
                    let text = features::model_query(q)?;
                    let local = LocalModel::new(&model.name, "embedding")?;
                    if &local.selected != model {
                        return Err("Model digest changed. Rebuild the embedding index.".into());
                    }
                    vector = local.embed(&[text])?.pop().ok_or("No query embedding")?;
                    local.check()?;
                    if !assets.is_empty() && vector.len() != self.dimensions {
                        return Err("Query embedding dimensions changed".into());
                    }
                } else if options.model.is_some() {
                    return Err("Build an embedding index before selecting a model".into());
                }
                f
            }
            Find::Similar(id) => {
                let a = assets
                    .iter()
                    .find(|a| a.id == id)
                    .ok_or("Asset unavailable in this view")?;
                exact = Some(a.sha256.clone());
                if !a.source.source_id.is_empty() {
                    source = Some((a.source.site.clone(), a.source.source_id.clone()))
                }
                vector = self.entries[id].embedding.clone();
                Features::asset(a)
            }
        };
        let mut query: BTreeMap<_, _> = features.terms().into_iter().collect();
        let labels: BTreeMap<_, _> = features
            .weights
            .keys()
            .map(|s| (key(s), s.as_str()))
            .collect();
        let mut frequency = HashMap::<u64, usize>::new();
        for row in self.entries.values() {
            for (key, _) in &row.terms {
                *frequency.entry(*key).or_default() += 1;
            }
        }
        // Expand shorthand from title/tag pairs that recur together in the local
        // corpus. Require support from distinct masters to avoid duplicate votes.
        if matches!(input, Find::Query(_)) && query.len() <= 8 {
            let candidates = assets.iter().map(|a| (&a.sha256, &self.entries[&a.id]));
            let mut pairs: HashMap<u64, usize> = HashMap::new();
            let mut seen = std::collections::HashSet::new();
            for (sha, e) in candidates {
                if !e
                    .terms
                    .iter()
                    .any(|(k, w)| *w >= 9 && query.contains_key(k))
                    || !seen.insert(sha)
                {
                    continue;
                }
                for (k, w) in &e.terms {
                    if *w >= 9 && !query.contains_key(k) {
                        *pairs.entry(*k).or_default() += 1;
                    }
                }
            }
            for (k, hits) in pairs {
                if hits >= 2 && hits * 2 >= seen.len() && hits * 2 >= frequency[&k] {
                    query.insert(k, 3);
                }
            }
        }
        let count = assets.len() as f32;
        let idf = |k: &u64| {
            1. + ((1. + count) / (1. + frequency.get(k).copied().unwrap_or_default() as f32)).ln()
        };
        let qnorm = query
            .iter()
            .map(|(k, w)| (*w as f32 * idf(k)).powi(2))
            .sum::<f32>();
        let mut hits = Vec::new();
        for a in assets {
            if matches!(input,Find::Similar(id) if a.id==id)
                || (!options.filter.is_empty() && !a.matches(options.filter))
            {
                continue;
            }
            let row = &self.entries[&a.id];
            let (mut norm, mut dot, mut overlap) = (0f32, 0f32, Vec::new());
            let mut related = false;
            for (k, w) in &row.terms {
                let v = *w as f32 * idf(k);
                norm += v * v;
                if let Some(q) = query.get(k) {
                    let weight = v * (*q as f32) * idf(k);
                    dot += weight;
                    if let Some(label) = labels.get(k) {
                        overlap.push((weight, *label))
                    } else {
                        related = true
                    }
                }
            }
            let mut score = if norm * qnorm > 0. {
                dot / (norm * qnorm).sqrt()
            } else {
                0.
            };
            let mut reasons = Vec::new();
            if !vector.is_empty() {
                let cosine = cosine(&vector, &row.embedding);
                if cosine > 0. {
                    reasons.push(format!("Local embedding cosine {cosine:.3}"))
                }
                score = 0.35 * score + 0.65 * cosine.max(0.);
            }
            if source
                .as_ref()
                .is_some_and(|(site, id)| a.source.site == *site && a.source.source_id == *id)
            {
                score = 0.8 + score * 0.18;
                reasons.push("Same provider listing".into());
            }
            score = score.clamp(0., 0.999);
            if exact.as_ref() == Some(&a.sha256) {
                score = 1.;
                reasons.push("Identical master SHA-256".into())
            }
            if score <= 0. {
                continue;
            }
            overlap.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
            for (_, label) in overlap.iter().take(4) {
                if let Some(key) = label.strip_prefix('~') {
                    reasons.push(format!("Related concept · {key}"))
                } else if features::valid_tag(label) {
                    reasons.push(format!("Matched term · {label}"))
                }
            }
            if related {
                reasons.push("Related term learned from local labels".into())
            }
            if reasons.is_empty() {
                reasons.push("Shared metadata".into())
            }
            hits.push(Hit {
                asset: a,
                score,
                reasons,
            });
        }
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then(a.asset.id.cmp(&b.asset.id))
        });
        let total = hits.len();
        let end = options.offset.saturating_add(options.limit).min(total);
        let hits = hits
            .into_iter()
            .skip(options.offset)
            .take(options.limit)
            .collect();
        Ok(Page {
            total,
            offset: options.offset,
            next_offset: (end < total).then_some(end),
            hits,
        })
    }
}
fn stale() -> String {
    "Semantic index is stale. Refresh with index --reuse and a new output path.".into()
}
fn cosine(a: &[i16], b: &[i16]) -> f32 {
    let (mut x, mut y, mut z) = (0f64, 0f64, 0f64);
    for (&u, &v) in a.iter().zip(b.iter()) {
        let (u, v) = (u as f64, v as f64);
        x += u * v;
        y += u * u;
        z += v * v;
    }
    if y * z == 0. {
        0.
    } else {
        (x / (y * z).sqrt()).clamp(-1., 1.) as f32
    }
}
/// Search once with local concept expansion. For repeated use build an Index.
pub fn find(lib: &Library, input: Find<'_>, options: Options<'_>) -> Result<Page> {
    if options.model.is_some() {
        return Err("Embedding queries require an explicit saved index".into());
    }
    let assets = public_items(lib)?;
    let entries = assets
        .iter()
        .map(|a| {
            (
                a.id.clone(),
                Entry {
                    binding: String::new(),
                    terms: Features::asset(a).terms(),
                    embedding: vec![],
                },
            )
        })
        .collect();
    let local = Index {
        version: 1,
        model: None,
        dimensions: 0,
        entries,
        fingerprint: String::new(),
    };
    local.rank(assets, input, options)
}
pub fn search(lib: &Library, query: &str, limit: usize) -> Result<Vec<Hit>> {
    Ok(find(
        lib,
        Find::Query(query),
        Options {
            limit,
            ..Default::default()
        },
    )?
    .hits)
}
pub fn similar(lib: &Library, id: &str, limit: usize) -> Result<Vec<Hit>> {
    Ok(find(
        lib,
        Find::Similar(id),
        Options {
            limit,
            ..Default::default()
        },
    )?
    .hits)
}
