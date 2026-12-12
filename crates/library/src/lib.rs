//! Portable asset manifests, immutable file identity, and personal collections for Mod Workshop.
#![forbid(unsafe_code)]

mod archive;
mod catalog;
#[path = "fs.rs"]
mod disk;
mod documents;
mod export;
pub mod follows;
mod geometry;
mod inspect;
mod model;
mod search;

use catalog::{Catalog, Manifest};
use disk::*;
pub use export::{ProjectAsset, ProjectManifest};
pub use geometry::Vertex;
pub use model::*;
pub use search::SmartCollection;
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use workshop_core::vault::{Object, Vault};

fn bad(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn checked_format(name: &str) -> io::Result<String> {
    let format = model::extension(name);
    if archive::active_content(&format) {
        return Err(bad("active content requires separate review before import"));
    }
    Ok(format)
}

/// Read the same bounded technical facts as ingestion without accessing a library.
/// Caller must separately check package scope and digests. A parse failure may be
/// represented by inspection_error. Check unresolved_references before release.
pub fn inspect_asset_file(path: &Path) -> io::Result<serde_json::Value> {
    let path = clean_root(path)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| filename(s))
        .ok_or_else(|| bad("unsafe asset filename"))?;
    inspect::inspect(&path, &checked_format(name)?)
}

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Synchronous SDK. Dispatch reads/ingest on the host's worker pool, never the UI thread.
/// The handle is cloneable and shares its warm index. No background service is required.
#[derive(Debug, Clone)]
pub struct Library {
    root: PathBuf,
    meta: PathBuf,
    cache: Arc<Mutex<Catalog>>,
    include_mature: bool,
}

impl Library {
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = clean_root(root.as_ref())?;
        if root.parent().is_none() {
            return Err(bad("choose a dedicated folder, not a drive root"));
        }
        let meta = root.join(".modworkshop");
        for name in ["records", "links", "stage", "previews"] {
            ensure_dir(&meta.join(name))?;
        }
        let lib = Self {
            root,
            meta,
            cache: Default::default(),
            include_mature: false,
        };
        // An image preview or single-record lookup must not load a large catalog. Recover
        // interrupted writes immediately and otherwise build the index on first query.
        if guarded_join(&lib.meta, "pending.json")?.try_exists()? {
            drop(lib.lock()?);
        }
        Ok(lib)
    }
    /// Requested visibility is local to this handle. New handles remain general-audience.
    pub fn with_mature(mut self, enabled: bool) -> Self {
        self.include_mature = enabled;
        self
    }
    fn visible(&self, asset: &Asset) -> bool {
        !asset.source.mature || self.include_mature
    }
    fn visible_manifest(&self, id: &str) -> io::Result<Manifest> {
        let row = self.read_manifest(id)?;
        if self.visible(&row.asset) {
            Ok(row)
        } else {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "asset unavailable in this view",
            ))
        }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn get(&self, id: &str) -> io::Result<Asset> {
        // Portable records are always replaced atomically. A single-record reader sees
        // either the previous or next complete revision, never a partial write.
        Ok(self.visible_manifest(id)?.asset)
    }
    /// Resolve an asset through its portable managed path or locally approved link binding.
    pub fn path(&self, a: &Asset) -> io::Result<PathBuf> {
        if !self.visible(a) {
            return Err(bad("asset unavailable in this view"));
        }
        a.validate()?;
        if !a.linked {
            return guarded_join(&self.root, &a.path);
        }
        let binding = guarded_join(&self.meta, &format!("links/{}.json", a.link_id))?;
        let path: PathBuf = serde_json::from_slice(&load(&binding, 128 * 1024)?)?;
        if !path.is_absolute() {
            return Err(bad("invalid linked file path"));
        }
        clean_root(&path)
    }
    pub fn verify(&self, id: &str) -> io::Result<Asset> {
        let asset = self.get(id)?;
        check_bundle(&self.path(&asset)?, &asset)?;
        if let Some(d) = &asset.derivative {
            let master = self.get(&d.original_id)?;
            if master.derivative.is_some() || d.original_sha256 != master.sha256 {
                return Err(bad("unexpected derivative lineage"));
            }
            check_bundle(&self.path(&master)?, &master)?;
        }
        Ok(asset)
    }
    pub fn update(&self, id: &str, edit: Edit) -> io::Result<Asset> {
        let mut lock = self.lock()?;
        let mut row = self.visible_manifest(id)?;
        row.edit(edit)?;
        lock.commit(row, None)
    }
    pub fn undo(&self, id: &str) -> io::Result<Asset> {
        self.undo_redo(id, false)
    }
    pub fn redo(&self, id: &str) -> io::Result<Asset> {
        self.undo_redo(id, true)
    }
    fn undo_redo(&self, id: &str, redo: bool) -> io::Result<Asset> {
        let mut lock = self.lock()?;
        let mut row = self.visible_manifest(id)?;
        row.undo(redo)?;
        lock.commit(row, None)
    }

    /// Restore exact main-file bytes to a fresh path. Use export for a project bundle.
    pub fn restore(&self, id: &str, dest: &Path) -> io::Result<()> {
        let a = self.get(id)?;
        restore_file(&self.path(&a)?, &a.object(), &clean_root(dest)?)
    }

    pub fn import(&self, path: &Path, source: Source) -> io::Result<Asset> {
        self.import_bundle(path, source, &[])
    }
    pub fn import_bundle(
        &self,
        path: &Path,
        source: Source,
        dependencies: &[PathBuf],
    ) -> io::Result<Asset> {
        self.import_with_progress(path, source, dependencies, |_| true)
    }
    pub fn import_with_progress(
        &self,
        path: &Path,
        source: Source,
        dependencies: &[PathBuf],
        progress: impl FnMut(u64) -> bool,
    ) -> io::Result<Asset> {
        self.ingest(path, source, dependencies, false, None, progress)
    }
    pub fn link(&self, path: &Path, source: Source) -> io::Result<Asset> {
        self.ingest(path, source, &[], true, None, |_| true)
    }
    /// Catalog an existing legacy vault object in place. No copy and no writes into that vault.
    pub fn link_vault(&self, root: &Path, id: &str) -> io::Result<Asset> {
        let root = clean_root(root)?;
        for sub in ["objects", "originals", "variants"] {
            let p = guarded_join(&root, sub)?;
            if !p.is_dir() {
                return Err(bad("expected an existing workshop-core vault"));
            }
        }
        let vault = Vault::open(&root)?;
        let orig = vault.original(id)?;
        let path = guarded_join(&root, &format!("objects/{}", orig.object.sha256))?;
        vault.verify_original(id)?;
        let source = Source {
            source_id: id.into(),
            site: "Workshop vault".into(),
            filename: orig.name,
            license: orig.rights,
            url: if orig.origin.starts_with("https://") || orig.origin.starts_with("http://") {
                orig.origin.clone()
            } else {
                String::new()
            },
            extra: serde_json::json!({"source_sha256":orig.object.sha256,"vault_origin":orig.origin}),
            ..Default::default()
        };
        self.link(&path, source)
    }

    pub fn attach_derivative(&self, path: &Path, record: Derivative) -> io::Result<Asset> {
        let master = self.verify(&record.original_id)?;
        if master.derivative.is_some()
            || master.sha256 != record.original_sha256
            || [
                &record.target,
                &record.target_version,
                &record.recipe,
                &record.quality_changes,
            ]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(bad(
                "a verified master, target, version, recipe and quality changes are required",
            ));
        }
        if master.source.rights.modification == Some(false) {
            return Err(bad("this asset does not permit modification"));
        }
        let mut source = master.source;
        source.filename.clear();
        source.title = format!("{} · {}", master.name, record.target);
        source.download_url.clear();
        source.preview_url.clear();
        source.extra = serde_json::Value::Null;
        self.ingest(path, source, &[], false, Some(record), |_| true)
    }

    fn ingest(
        &self,
        path: &Path,
        source: Source,
        dependencies: &[PathBuf],
        linked: bool,
        derivative: Option<Derivative>,
        mut progress: impl FnMut(u64) -> bool,
    ) -> io::Result<Asset> {
        let path = clean_root(path)?;
        if path.starts_with(&self.meta) {
            return Err(bad("do not catalog private library state"));
        }
        let source = source.normalize(&path)?;
        if source.mature && !self.include_mature {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "enable the private mature view explicitly before import",
            ));
        }
        let format = checked_format(&source.filename)?;
        let staged = if linked {
            None
        } else {
            let stage = guarded_join(&self.meta, "stage")?;
            Some(
                tempfile::Builder::new()
                    .prefix("ingest-")
                    .tempdir_in(stage)?,
            )
        };
        let mut copied = 0;
        let mut copy = |input: &Path, name: &str| -> io::Result<Object> {
            let file = regular(input)?;
            let info = file.metadata()?;
            let result = if let Some(dir) = &staged {
                let target = guarded_join(dir.path(), name)?;
                ensure_dir(parent(&target)?)?;
                let mut out = fs::File::create_new(target)?;
                let object = stream(&file, &mut out, |n| progress(copied + n))?;
                out.sync_all()?;
                object
            } else {
                stream(&file, io::sink(), |n| progress(copied + n))?
            };
            let after = file.metadata()?;
            if result.bytes != info.len()
                || info.len() != after.len()
                || info.modified().ok() != after.modified().ok()
            {
                return Err(bad(
                    "input changed during import, retry once the file is stable",
                ));
            }
            copied += result.bytes;
            Ok(result)
        };
        let object = copy(&path, &source.filename)?;
        if let Some(expected) = source.extra["source_sha256"].as_str()
            && !expected.eq_ignore_ascii_case(&object.sha256)
        {
            return Err(bad("source receipt and imported SHA-256 differ"));
        }
        let mut names = HashSet::from([source.filename.to_lowercase()]);
        let mut deps = Vec::new();
        for file in dependencies {
            let file = clean_root(file)?;
            let child = file
                .strip_prefix(parent(&path)?)
                .map_err(|_| bad("related files must be within the selected source directory"))?;
            let name = as_string(child)?.replace('\\', "/");
            if !relative(&name)
                || !names.insert(name.to_lowercase())
                || archive::active_content(&model::extension(&name))
                || archive::archive_format(&model::extension(&name))
            {
                return Err(bad("unsafe, duplicate, or active dependency"));
            }
            let dep = copy(&file, &name)?;
            deps.push(Dependency {
                path: name,
                sha256: dep.sha256,
                bytes: dep.bytes,
            });
        }
        deps.sort_by(|a, b| a.path.cmp(&b.path));
        let inspected = staged
            .as_ref()
            .map(|d| d.path().join(&source.filename))
            .unwrap_or_else(|| path.clone());
        let technical = inspect::inspect(&inspected, &format)?;
        if !progress(copied) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "import cancelled",
            ));
        }
        let display = if source.title.trim().is_empty() {
            Path::new(&source.filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&source.filename)
                .to_owned()
        } else {
            source.title.clone()
        };
        let category = category(&format).to_owned();
        let link_id = if linked {
            checksum(&serde_json::to_vec(&(&path, &object.sha256))?)
        } else {
            String::new()
        };
        let mut asset = Asset {
            schema: 1,
            id: String::new(),
            name: display,
            category,
            format,
            sha256: object.sha256,
            bytes: object.bytes,
            imported_at: timestamp(),
            favorite: false,
            linked,
            rating: 0,
            tags: vec![],
            collections: vec![],
            projects: vec![],
            notes: String::new(),
            path: source.filename.clone(),
            source,
            technical,
            revision: 1,
            fields: Default::default(),
            link_id,
            derivative,
            dependencies: deps,
        };
        asset.id = asset.identity()?;
        if asset.source.evidence == "provider" && !export::handles_all_files(&asset) {
            return Err(bad(
                "provider asset is malformed or references files missing from the selected bundle",
            ));
        }
        let mut lock = self.lock()?;
        if lock.data.items.contains_key(&asset.id) {
            let old = self.read_manifest(&asset.id)?.asset;
            check_bundle(&self.path(&old)?, &old)?;
            return Ok(old);
        }
        let mut publish = None;
        if linked {
            let binding = guarded_join(&self.meta, &format!("links/{}.json", asset.link_id))?;
            if !binding.try_exists()? {
                save(&binding, &serde_json::to_vec_pretty(&path)?)?;
            }
            check_bundle(&self.path(&asset)?, &asset)?;
        } else if let Some(prior) = lock.data.object_path(&asset) {
            asset.path = prior.into();
            check_bundle(&self.path(&asset)?, &asset)?;
        } else {
            let stem = Path::new(&asset.source.filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Asset")
                .chars()
                .take(52)
                .collect::<String>();
            let key = if asset.dependencies.is_empty() {
                &asset.sha256
            } else {
                &asset.id
            };
            asset.path = format!(
                "{}/{} [{}]/{}",
                asset.category,
                stem,
                &key[..16],
                asset.source.filename
            );
            let dest = guarded_join(&self.root, &asset.path)?;
            if parent(&dest)?.try_exists()? {
                return Err(bad(
                    "managed destination already exists, verify or rebuild the library before retrying",
                ));
            }
            publish = staged.as_ref().map(|d| d.path());
        }
        lock.commit(Manifest::new(asset), publish)
    }

    /// Reconnect a linked asset to a moved file only when its bytes are identical.
    pub fn relink(&self, id: &str, replacement: &Path) -> io::Result<Asset> {
        let _guard = self.lock()?;
        let asset = self.visible_manifest(id)?.asset;
        if !asset.linked {
            return Err(bad("use repair for a managed file"));
        }
        let replacement = clean_root(replacement)?;
        check_bundle(&replacement, &asset)?;
        let binding = guarded_join(&self.meta, &format!("links/{}.json", asset.link_id))?;
        save(&binding, &serde_json::to_vec_pretty(&replacement)?)?;
        Ok(asset)
    }
    /// Repair missing managed bytes without replacing another file.
    pub fn repair(&self, id: &str, source: &Path) -> io::Result<Asset> {
        let _guard = self.lock()?;
        let a = self.visible_manifest(id)?.asset;
        if a.linked {
            return Err(bad("use relink for a linked file"));
        }
        let dest = self.path(&a)?;
        let source = clean_root(source)?;
        check_bundle(&source, &a)?;
        let mut files = vec![(source.clone(), dest.clone(), a.object())];
        for dep in &a.dependencies {
            files.push((
                guarded_join(parent(&source)?, &dep.path)?,
                guarded_join(parent(&dest)?, &dep.path)?,
                Object {
                    bytes: dep.bytes,
                    sha256: dep.sha256.clone(),
                },
            ));
        }
        for (_, target, expected) in &files {
            if target.try_exists()? {
                check_file(target, expected)?;
            }
        }
        for (input, target, expected) in files {
            if !target.try_exists()? {
                ensure_dir(parent(&target)?)?;
                restore_file(&input, &expected, &target)?;
            }
        }
        check_bundle(&dest, &a)?;
        Ok(a)
    }

    /// Link supported files recursively. Hidden entries, symlinks, reparse points and managed
    /// metadata are never followed. The caller selects the exact source folder.
    pub fn index(&self, folder: &Path) -> io::Result<IndexReport> {
        let folder = clean_root(folder)?;
        if !folder.is_dir() || folder.parent().is_none() || folder.starts_with(&self.meta) {
            return Err(bad("choose a dedicated asset folder to index"));
        }
        let managed: HashSet<_> = self
            .list()?
            .iter()
            .filter(|a| !a.linked)
            .filter_map(|a| self.root.join(&a.path).parent().map(Path::to_path_buf))
            .collect();
        let mut report = IndexReport::default();
        let mut stack = vec![folder];
        while let Some(dir) = stack.pop() {
            if managed.contains(&dir) {
                report.skipped += 1;
                continue;
            }
            if let Err(e) = no_links(&dir) {
                report.errors.push(e.to_string());
                continue;
            }
            let entries = match fs::read_dir(&dir) {
                Ok(it) => it,
                Err(e) => {
                    report.errors.push(e.to_string());
                    continue;
                }
            };
            for entry in entries {
                let result = (|| -> io::Result<()> {
                    let entry = entry?;
                    let path = entry.path();
                    let m = fs::symlink_metadata(&path)?;
                    let name = entry.file_name();
                    let label = name.to_string_lossy();
                    if check_link(&m)
                        || label.starts_with('.')
                        || matches!(
                            label.as_ref(),
                            "node_modules" | "$RECYCLE.BIN" | "System Volume Information"
                        )
                    {
                        report.skipped += 1;
                    } else if m.is_dir() {
                        stack.push(path);
                    } else if m.is_file() && category(&model::extension(&label)) != "Unsorted" {
                        self.link(&path, Source::default())
                            .map_err(|e| bad(format!("{}: {e}", path.display())))?;
                        report.indexed += 1;
                    } else {
                        report.skipped += 1;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    report.errors.push(e.to_string());
                }
            }
        }
        Ok(report)
    }
}
