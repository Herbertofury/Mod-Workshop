//! Mod Workshop application services shared by GPUI, mw, and the stdio broker.
use library::{Asset, Library, Source};
pub use mw_discovery as online;
pub use mw_library as library;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
pub mod broker;
pub mod hf;
pub mod intelligence;
pub mod preview;
pub mod projects;
pub mod provenance;
pub mod recipes;
pub type Result<T> = std::result::Result<T, String>;
pub fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub root: PathBuf,
    pub libraries: Vec<PathBuf>,
    pub workspace: Value,
}
pub fn config() -> PathBuf {
    directories::ProjectDirs::from("", "Mod Workshop", "Mod Workshop")
        .map(|d| d.config_local_dir().to_owned())
        .unwrap_or_else(|| PathBuf::from(".modworkshop"))
}
pub fn save_json(path: &Path, v: &impl Serialize) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| io::Error::other("No parent"))?;
    fs::create_dir_all(parent)?;
    let mut t = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer_pretty(&mut t, v)?;
    t.flush()?;
    t.as_file().sync_all()?;
    t.persist(path)?;
    Ok(())
}
impl Settings {
    pub fn load() -> io::Result<Self> {
        let mut v: Self = match fs::read(config().join("settings.json")) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        if v.root.as_os_str().is_empty() {
            v.root = directories::UserDirs::new()
                .and_then(|x| x.document_dir().map(PathBuf::from))
                .unwrap_or(std::env::current_dir()?)
                .join("Mod Workshop Assets")
        }
        Ok(v)
    }
    pub fn select(&mut self, root: PathBuf) -> io::Result<()> {
        let l = Library::open(&root)?;
        self.root = l.root().to_owned();
        if !self.libraries.contains(&self.root) {
            self.libraries.push(self.root.clone());
        }
        self.save()
    }
    pub fn save(&self) -> io::Result<()> {
        save_json(&config().join("settings.json"), self)
    }
}
/// Match portable evidence, including linked masters with an unknown price.
/// Unknown claims never satisfy a positive permission or price constraint.
pub fn local_filter(a: &Asset, f: &online::AssetFilter) -> bool {
    let contains = |value: &str, requested: &Option<String>| {
        requested
            .as_deref()
            .is_none_or(|q| value.to_lowercase().contains(&q.trim().to_lowercase()))
    };
    let norm = |value: &str| match value
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "cc0" | "cc0 1.0" | "cc0 1.0 universal" => "cc0-1.0".to_string(),
        "jpeg" => "jpg".into(),
        "tiff" => "tif".into(),
        other => other.to_string(),
    };
    contains(&a.source.creator, &f.creator)
        && (contains(&a.category, &f.kind)
            || contains(a.source.extra["kind"].as_str().unwrap_or_default(), &f.kind))
        && f.license
            .as_deref()
            .is_none_or(|q| norm(&a.source.license) == norm(q))
        && f.format.as_deref().is_none_or(|q| {
            norm(&a.format) == norm(q)
                || (a.format == "zip"
                    && a.source
                        .variant
                        .split(['-', '.', '_'])
                        .any(|v| norm(v) == norm(q)))
        })
        && f.commercial
            .is_none_or(|v| a.source.rights.commercial == Some(v))
        && f.free
            .is_none_or(|v| a.source.extra["free"].as_bool() == Some(v))
}
pub fn matching<'a>(
    items: &'a [Asset],
    source: &str,
    id: &str,
    variant: Option<&str>,
) -> Option<&'a Asset> {
    items.iter().find(|a| {
        a.derivative.is_none()
            && a.source.site == source
            && a.source.source_id == id
            && variant.is_none_or(|v| a.source.variant == v || a.source.extra["variant"]["id"] == v)
    })
}
/// Local, restartable transfers live outside the transient staging directory.
pub fn checkpoints_dir(root: &Path) -> PathBuf {
    root.join(".modworkshop").join("transfers")
}
pub fn checkpoints(root: &Path) -> Result<Vec<online::TransferCheckpoint>> {
    let lib = Library::open(root).map_err(msg)?;
    online::checkpoints(&checkpoints_dir(lib.root()))
}
/// Only acquire an exact, freshly resolved free variant. Never accept a caller-supplied transfer URL.
pub fn acquire(
    root: &Path,
    site: &str,
    id: &str,
    variant: &str,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Asset> {
    acquire_controlled(
        root,
        site,
        id,
        variant,
        &online::TransferControl::default(),
        progress,
    )
}

pub fn acquire_controlled(
    root: &Path,
    site: &str,
    id: &str,
    variant: &str,
    control: &online::TransferControl,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Asset> {
    if control.is_cancelled() {
        return Err("Download cancelled".into());
    }
    let lib = Library::open(root).map_err(msg)?;
    if let Some(found) = matching(&lib.list().map_err(msg)?, site, id, Some(variant)) {
        return lib.verify(&found.id).map_err(msg);
    }
    let info = online::details(site, id)?;
    if !info.free || info.license != "CC0-1.0" {
        return Err("Review required for this license or offer".into());
    }
    let selection = info
        .variants
        .iter()
        .find(|v| v.id == variant)
        .ok_or("Refresh available variants")?;
    let stage = tempfile::Builder::new()
        .prefix(".mw-transfer-")
        .tempdir_in(root)
        .map_err(msg)?;
    let r = if selection
        .total_bytes()
        .is_some_and(|n| n > 0 && n <= online::CHECKPOINT_CAP_BYTES)
    {
        online::download_checkpointed(
            &info,
            variant,
            stage.path(),
            &checkpoints_dir(lib.root()),
            control,
            progress,
        )?
    } else {
        online::download_controlled(&info, variant, stage.path(), control, progress)?
    };
    if control.is_cancelled() {
        return Err("Download cancelled".into());
    }
    if r.variant.id != variant
        || !r.asset.free
        || r.asset.license != info.license
        || r.asset.id != info.id
        || r.asset.source != info.source
    {
        return Err("Offer changed during transfer".into());
    }
    let a = r.asset;
    let src = Source {
        license_url: a.license_url.clone(),
        evidence: "provider".into(),
        file_id: r.variant.id.clone(),
        rights: library::Rights {
            commercial: Some(true),
            modification: Some(true),
            redistribution: Some(true),
            attribution: Some(false),
            evidence_url: a.license_url.clone(),
            observed_at: Some(a.observed_at),
            credit: format!("{} · {} · {} · {}", a.name, a.creator, a.source_name, a.url),
            ..Default::default()
        },
        variant: r.variant.id.clone(),
        published: a.published.clone().unwrap_or_default(),
        site: a.source,
        url: a.url,
        creator: a.creator,
        creator_url: a.metadata["creator_url"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        license: a.license,
        source_id: a.id,
        title: a.name,
        description: a.description,
        version: a.version.unwrap_or_default(),
        download_url: r.variant.url.clone(),
        preview_url: a.preview_url.unwrap_or_default(),
        filename: r.variant.filename.clone(),
        tags: a.tags,
        extra: json!({"variant":r.variant,"provider":a.source_name,"license_url":a.license_url,"kind":a.kind,"published":a.published,"observed_at":a.observed_at,"downloaded_at":r.downloaded_at,"source_sha256":r.sha256,"metadata":a.metadata,"origin":"public API","free":true}),
        ..Default::default()
    };
    let deps: Vec<_> = r.dependencies.into_iter().map(|d| d.path).collect();
    let asset = lib.import_bundle(&r.path, src, &deps).map_err(msg)?;
    if asset.sha256 != r.sha256 {
        return Err("Stored content mismatch".into());
    }
    lib.verify(&asset.id).map_err(msg)
}

pub mod account_sync;
pub mod accounts;
pub mod browser;
pub mod bundles;
pub mod command;
pub mod directory;
pub mod github_saves;
pub mod lab;
pub mod mesh;
pub mod ordering;
pub mod tools;
pub mod worker;
