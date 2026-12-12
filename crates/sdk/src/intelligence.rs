//! Local library search and reviewable suggestions. Run these blocking calls
//! on a host worker. None of the default paths contacts an inference service.
use crate::{
    Result,
    library::{Asset, Edit, Library},
    msg,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

mod features;
mod index;
mod ollama;
pub use index::{Find, Hit, Index, Options, Page, Report, find, search, similar};
pub use ollama::{Model, local_models};

const CAPTION: &str = "workshop.description";
fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn digest(v: &impl Serialize) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).map_err(msg)?)
    ))
}
fn binding(a: &Asset) -> Result<String> {
    let mut technical = a.technical.clone();
    technical.sort_all_objects();
    digest(&(
        &a.id,
        a.revision,
        &a.sha256,
        &a.name,
        &a.category,
        &a.format,
        &a.tags,
        &a.source.tags,
        &a.source.title,
        &a.source.description,
        &a.source.game,
        &a.source.franchise,
        &a.source.filename,
        technical,
    ))
}
fn verified(lib: &Library, id: &str) -> Result<Asset> {
    if lib
        .get(id)
        .map_err(|_| "Asset unavailable in this view")?
        .source
        .mature
    {
        return Err("Asset unavailable in this view".into());
    }
    let asset = lib
        .verify(id)
        .map_err(|_| "Verify or repair the asset and dependencies before analysis")?;
    if asset.source.mature {
        return Err("Asset unavailable in this view".into());
    }
    Ok(asset)
}

/// All review data is tied to the immutable object and current library revision.
/// Fingerprints detect stale or edited proposals. They do not grant authorization.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub schema: u32,
    pub id: String,
    pub revision: u64,
    pub sha256: String,
    pub tags: Vec<String>,
    pub description: String,
    pub evidence: Vec<String>,
    pub model: Option<Model>,
    pub fingerprint: String,
    input_sha256: String,
}
impl Proposal {
    fn sign(&self) -> Result<String> {
        digest(&(
            self.schema,
            &self.id,
            self.revision,
            &self.sha256,
            &self.tags,
            &self.description,
            &self.evidence,
            &self.model,
            &self.input_sha256,
        ))
    }
    pub fn validate(&self) -> Result<()> {
        if self.schema != 1
            || !hash(&self.id)
            || !hash(&self.sha256)
            || !hash(&self.input_sha256)
            || self.revision == 0
            || self.tags.len() > 128
            || !self.tags.iter().all(|s| features::valid_tag(s))
            || self.tags.windows(2).any(|w| w[0] >= w[1])
            || !features::valid_caption(&self.description)
            || self.model.as_ref().is_some_and(|m| !m.valid())
            || self.fingerprint != self.sign()?
        {
            return Err(
                "This proposal changed or is invalid. Generate and review it again.".into(),
            );
        }
        Ok(())
    }
}
/// Inspect the original, propose tags and a technical caption, and leave it untouched.
pub fn suggest(lib: &Library, id: &str) -> Result<Proposal> {
    propose(lib, id, None)
}
/// With an explicit model, send only short descriptive labels to an existing
/// local-only Ollama service. Model text stays a proposal until reviewed.
pub fn propose(lib: &Library, id: &str, model: Option<&str>) -> Result<Proposal> {
    let a = verified(lib, id)?;
    let mut tags = features::suggested(&a);
    for color in features::colors(&a, &lib.path(&a).map_err(msg)?)? {
        if !a.tags.iter().any(|t| t.eq_ignore_ascii_case(&color)) {
            tags.insert(color, "pixel sample".into());
        }
    }
    let (description, model) = if let Some(name) = model {
        let local = ollama::LocalModel::new(name, "completion")?;
        let (new, caption) = local.generate(&features::model_text(&a))?;
        for tag in new {
            let key = tag.trim().to_lowercase();
            if !a.tags.iter().any(|s| s.to_lowercase() == key) {
                tags.entry(key).or_insert("local model".into());
            }
        }
        (caption, Some(local.selected))
    } else {
        (features::caption(&a), None)
    };
    let mut evidence: Vec<_> = tags
        .iter()
        .map(|(tag, origin)| format!("{tag} · {origin}"))
        .collect();
    evidence.push(if model.is_some() {
        "Description · local model draft".into()
    } else {
        "Description · file metadata".into()
    });
    let mut result = Proposal {
        schema: 1,
        input_sha256: binding(&a)?,
        id: a.id,
        revision: a.revision,
        sha256: a.sha256,
        tags: tags.into_keys().collect(),
        description,
        model,
        evidence,
        fingerprint: String::new(),
    };
    result.fingerprint = result.sign()?;
    result.validate()?;
    Ok(result)
}
/// Accept only the explicitly selected subset, with a revision check under the
/// library's normal metadata write lock. Other fields and source evidence survive.
pub fn apply(lib: &Library, proposal: &Proposal, selected: &[String]) -> Result<Asset> {
    apply_review(lib, proposal, selected, false)
}
/// A description is optional and stored in its own personal field. This operation
/// refuses to replace an existing description. Undo uses Library::undo.
pub fn apply_review(
    lib: &Library,
    p: &Proposal,
    selected: &[String],
    description: bool,
) -> Result<Asset> {
    p.validate()?;
    if selected.is_empty() && !description {
        return Err("Select one or more reviewed tags or the description".into());
    }
    let current = verified(lib, &p.id)?;
    if current.revision != p.revision
        || current.sha256 != p.sha256
        || binding(&current)? != p.input_sha256
    {
        return Err("The asset changed. Generate and review new suggestions.".into());
    }
    if p.model.is_none() && &suggest(lib, &p.id)? != p {
        return Err("Local evidence changed. Review a fresh proposal.".into());
    }
    let mut seen: BTreeSet<_> = current.tags.iter().map(|s| s.to_lowercase()).collect();
    let mut tags = current.tags;
    for tag in selected {
        if !p.tags.contains(tag) || !seen.insert(tag.to_lowercase()) {
            return Err("Choose each suggested tag at most once, exactly as reviewed".into());
        }
        tags.push(tag.clone());
    }
    let fields = if description {
        let mut values = current.fields;
        if values.contains_key(CAPTION) {
            return Err("An existing personal description must be edited separately".into());
        }
        values.insert(CAPTION.into(), p.description.clone());
        Some(values)
    } else {
        None
    };
    lib.update(
        &p.id,
        Edit {
            expected_revision: Some(p.revision),
            tags: Some(tags),
            fields,
            ..Edit::default()
        },
    )
    .map_err(msg)
}
