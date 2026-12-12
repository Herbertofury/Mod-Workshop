use clap::{Args, Subcommand};
use mw_sdk::{
    Settings,
    intelligence::{self as ai, Find, Index, Proposal},
    library::Library,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Args)]
pub struct Options {
    /// Existing library folder. Defaults to the selected Workshop library.
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Args)]
struct Ranking {
    /// Optional checked snapshot from mw ai index.
    #[arg(long)]
    index: Option<PathBuf>,
    /// Apply the existing library filter, e.g. "commercial:true format:png".
    #[arg(long, default_value = "")]
    filter: String,
    #[arg(long, default_value_t = 0)]
    offset: usize,
    #[arg(long, default_value_t = 24)]
    limit: usize,
}
#[derive(Subcommand)]
enum Action {
    /// Check installed models on local-only Ollama. Never starts or pulls one.
    Models,
    /// Build a new local search snapshot. Only --model enables local embedding inference.
    Index {
        #[arg(long)]
        out: PathBuf,
        /// Reuse unchanged rows from a compatible earlier snapshot.
        #[arg(long)]
        reuse: Option<PathBuf>,
        /// Exact installed model name, including tag. Sends public labels to loopback Ollama.
        #[arg(long)]
        model: Option<String>,
    },
    /// Search by related concepts and local labels. No service unless --model is selected.
    Search {
        query: String,
        #[command(flatten)]
        ranking: Ranking,
        /// Confirm the exact local model to embed this query for a matching index.
        #[arg(long)]
        model: Option<String>,
    },
    /// Rank other public library items, prioritizing identical master bytes.
    Similar {
        id: String,
        #[command(flatten)]
        ranking: Ranking,
    },
    /// Generate a reviewable tag and description proposal, leaving the record unchanged.
    Suggest {
        id: String,
        /// Save a new review file. Required for a model-generated proposal.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Explicitly send short asset labels to a locally installed generation model.
        #[arg(long, requires = "out")]
        model: Option<String>,
    },
    /// Add only the reviewed choices to one asset. Rejected if the record changed.
    Apply {
        id: String,
        /// Copy the fingerprint from the exact reviewed proposal.
        #[arg(long)]
        fingerprint: String,
        /// Load a reviewed proposal. Without this option recheck local evidence.
        #[arg(long)]
        proposal: Option<PathBuf>,
        /// Select one suggested tag exactly. Repeat for more.
        #[arg(long = "tag")]
        tags: Vec<String>,
        /// Also add the description to an empty workshop.description personal field.
        #[arg(long)]
        description: bool,
    },
}
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn regular(path: &Path) -> Result<fs::Metadata> {
    let data = fs::symlink_metadata(path)?;
    if data.is_symlink() {
        return Err("Choose a path without links".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if data.file_attributes() & 0x400 != 0 {
            return Err("Choose a path without reparse points".into());
        }
    }
    Ok(data)
}
fn checked(path: &Path) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    #[cfg(windows)]
    if !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return Err("Choose a local drive for review files".into());
    }
    if path.components().any(|c| {
        matches!(c, std::path::Component::ParentDir)
            || c.as_os_str().to_str().is_some_and(|s| {
                s.trim_end_matches([' ', '.'])
                    .eq_ignore_ascii_case(".modworkshop")
            })
    }) || path
        .file_name()
        .and_then(|n| n.to_str())
        .is_none_or(|n| n.contains(':'))
    {
        return Err("Choose a normal local file path".into());
    }
    for parent in path.ancestors().skip(1) {
        if !regular(parent)?.is_dir() {
            return Err("Choose an existing output directory".into());
        }
    }
    Ok(path)
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let path = checked(path)?;
    let m = regular(&path)?;
    if !m.is_file() || m.len() > limit {
        return Err("Expected a bounded regular JSON file".into());
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != m.len() {
        return Err("File changed during review".into());
    }
    Ok(bytes)
}
fn destination(path: &Path) -> Result<PathBuf> {
    let path = checked(path)?;
    if path.try_exists()? {
        return Err("Output already exists. Select a new file.".into());
    }
    Ok(path)
}
fn save(path: &Path, value: &[u8], limit: u64) -> Result<()> {
    let path = destination(path)?;
    let parent = path.parent().ok_or("Select an output directory")?;
    if value.len() as u64 >= limit {
        return Err("Snapshot exceeds the supported size. Use unindexed search.".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(value)?;
    tmp.write_all(b"\n")?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}
const INDEX_BYTES: u64 = 256 * 1024 * 1024;
const PLAN_BYTES: u64 = 128 * 1024;
fn load(path: &Path) -> Result<Index> {
    Ok(serde_json::from_slice(&read(path, INDEX_BYTES)?)?)
}
fn ranked(lib: &Library, find: Find<'_>, r: &Ranking, model: Option<&str>) -> Result<Value> {
    let options = ai::Options {
        limit: r.limit,
        offset: r.offset,
        filter: &r.filter,
        model,
    };
    let result = if let Some(path) = &r.index {
        load(path)?.find(lib, find, options)?
    } else {
        ai::find(lib, find, options)?
    };
    Ok(serde_json::to_value(result)?)
}
pub fn run(options: Options) -> Result<()> {
    if matches!(options.action, Action::Models) {
        println!("{}", serde_json::to_string_pretty(&ai::local_models()?)?);
        return Ok(());
    }
    let root = match options.root {
        Some(r) => r,
        None => Settings::load()?.root,
    };
    if !root.join(".modworkshop/records").is_dir() {
        return Err("Choose an existing library with --root or import an asset first".into());
    }
    let lib = Library::open(root)?;
    let result = match options.action {
        Action::Models => unreachable!(),
        Action::Suggest { id, out, model } => {
            let out = out.as_deref().map(destination).transpose()?;
            let p = ai::propose(&lib, &id, model.as_deref())?;
            if let Some(path) = out {
                save(&path, &serde_json::to_vec_pretty(&p)?, PLAN_BYTES)?
            }
            json!(p)
        }
        Action::Apply {
            id,
            fingerprint,
            proposal,
            tags,
            description,
        } => {
            let p: Proposal = if let Some(path) = proposal {
                serde_json::from_slice(&read(&path, PLAN_BYTES)?)?
            } else {
                ai::suggest(&lib, &id)?
            };
            if p.id != id || p.fingerprint != fingerprint {
                return Err("Review file, asset ID and fingerprint must match".into());
            }
            let updated = ai::apply_review(&lib, &p, &tags, description)?;
            json!({"id":updated.id,"revision":updated.revision,"sha256":updated.sha256,
                   "accepted_tags":tags,"description_saved":description,"reviewed":p.fingerprint})
        }
        Action::Index { out, reuse, model } => {
            let out = destination(&out)?;
            let old = reuse.as_deref().map(load).transpose()?;
            let (index, summary) = Index::build(&lib, model.as_deref(), old.as_ref())?;
            save(&out, &serde_json::to_vec(&index)?, INDEX_BYTES)?;
            json!({"index":out,"report":summary})
        }
        Action::Search {
            query,
            ranking,
            model,
        } => ranked(&lib, Find::Query(&query), &ranking, model.as_deref())?,
        Action::Similar { id, ranking } => ranked(&lib, Find::Similar(&id), &ranking, None)?,
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
