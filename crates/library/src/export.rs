//! Explicit per-project scope. These schemas cannot carry the private library record.
use crate::{Asset, Dependency, Library, bad, disk::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};
use workshop_core::vault::Object;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectManifest {
    pub schema: u32,
    pub project: String,
    pub mode: String,
    pub assets: Vec<ProjectAsset>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectAsset {
    pub id: String,
    pub path: Option<String>,
    pub sha256: String,
    pub bytes: u64,
    pub filename: String,
    pub creator: String,
    pub source: String,
    pub url: String,
    pub source_id: String,
    pub version: String,
    pub license: String,
    pub license_url: String,
    pub credit: String,
    pub dependencies: Vec<Dependency>,
}

impl ProjectManifest {
    /// Exact UTF-8 text used for CREDITS.txt, in the order of the scoped manifest.
    pub fn credits(&self) -> String {
        let mut credits = String::new();
        for entry in &self.assets {
            for line in [
                &entry.filename,
                &entry.creator,
                &entry.credit,
                &entry.source,
                &entry.url,
                &entry.license,
                &entry.license_url,
            ] {
                if !line.is_empty() {
                    credits.push_str(line);
                    credits.push('\n');
                }
            }
            credits.push('\n');
        }
        credits
    }
}

fn entry(a: &Asset, deploy: bool) -> ProjectAsset {
    let s = &a.source;
    ProjectAsset {
        id: a.id.clone(),
        path: deploy.then(|| format!("assets/{}/{}", a.id, s.filename)),
        sha256: a.sha256.clone(),
        bytes: a.bytes,
        filename: s.filename.clone(),
        creator: s.creator.clone(),
        source: s.site.clone(),
        url: s.url.clone(),
        source_id: s.source_id.clone(),
        version: s.version.clone(),
        license: s.license.clone(),
        license_url: s.license_url.clone(),
        credit: s.rights.credit.clone(),
        dependencies: a.dependencies.clone(),
    }
}

pub(crate) fn handles_all_files(a: &Asset) -> bool {
    if a.technical["inspection_error"].is_string() || a.technical["unresolved_references"] == true {
        return false;
    }
    let declared: BTreeSet<_> = a.dependencies.iter().map(|d| d.path.as_str()).collect();
    let required: BTreeSet<_> = a.technical["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|dep| dep.as_str())
        .collect();
    required.is_subset(&declared)
}

impl Library {
    pub(crate) fn fresh_destination(&self, dest: &Path) -> io::Result<PathBuf> {
        let dest = clean_root(dest)?;
        if dest.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "choose a fresh destination folder",
            ));
        }
        if dest
            .file_name()
            .and_then(|s| s.to_str())
            .is_none_or(|s| !filename(s))
        {
            return Err(bad("invalid destination folder name"));
        }
        if dest.starts_with(&self.root) {
            return Err(bad("choose a project folder outside the library"));
        }
        ensure_dir(parent(&dest)?)?;
        let absolute = parent(&dest)?.canonicalize()?;
        if absolute.starts_with(self.root.canonicalize()?) {
            return Err(bad("destination is within the library"));
        }
        Ok(dest)
    }

    pub fn plan_export(&self, ids: &[String], project: &str) -> io::Result<ProjectManifest> {
        self.plan(ids, project, true)
    }

    /// Check a private project's pinned records without writing files or recording usage.
    pub fn plan_reference(&self, ids: &[String], project: &str) -> io::Result<ProjectManifest> {
        self.plan(ids, project, false)
    }

    fn plan(&self, ids: &[String], project: &str, deploy: bool) -> io::Result<ProjectManifest> {
        if ids.is_empty() {
            return Err(bad("select at least one asset"));
        }
        if project.trim().is_empty() || !safe_text(project) || project.contains(['/', '\\', ':']) {
            return Err(bad("provide a project name, not a path"));
        }
        let mut assets = vec![];
        for id in ids.iter().collect::<BTreeSet<_>>() {
            let a = self.verify(id)?;
            if deploy {
                if !a.source.export_allowed() {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        format!("{} needs source and redistribution review", a.id),
                    ));
                }
                if !handles_all_files(&a) {
                    return Err(bad(format!(
                        "{} has unresolved dependencies or invalid metadata",
                        a.id
                    )));
                }
            }
            assets.push(entry(&a, deploy));
        }
        Ok(ProjectManifest {
            schema: 1,
            project: project.trim().to_string(),
            mode: if deploy { "package" } else { "reference" }.into(),
            assets,
        })
    }

    /// Write only approved selected files and their explicit dependencies to a fresh project folder.
    pub fn export(&self, ids: &[String], dest: &Path, project: &str) -> io::Result<PathBuf> {
        self.export_checked(ids, dest, project, false, |_| Ok(()))
    }

    /// Private development link. The manifest stores IDs, source evidence and hashes, never local paths.
    pub fn reference(&self, ids: &[String], dest: &Path, project: &str) -> io::Result<PathBuf> {
        self.export_checked(ids, dest, project, true, |_| Ok(()))
    }

    /// Run an additional caller policy on the exact manifest to be published.
    /// The ordinary pin checks and package restrictions run first. If the policy
    /// declines, no destination, credits, or project usage records are created.
    pub fn export_checked(
        &self,
        ids: &[String],
        dest: &Path,
        project: &str,
        reference: bool,
        check: impl FnOnce(&ProjectManifest) -> io::Result<()>,
    ) -> io::Result<PathBuf> {
        let manifest = self.plan(ids, project, !reference)?;
        check(&manifest)?;
        self.write_project(manifest, dest, None)
    }

    /// Publish a validated project document in the same transaction as its selected assets.
    /// The caller owns the document schema and must remove any private authoring state.
    pub fn export_document(
        &self,
        ids: &[String],
        dest: &Path,
        project: &str,
        reference: bool,
        filename: &str,
        document: &serde_json::Value,
    ) -> io::Result<PathBuf> {
        if !matches!(filename, "scene.json" | "app.json") || !document.is_object() {
            return Err(bad("expected a scene.json or app.json project object"));
        }
        let manifest = self.plan(ids, project, !reference)?;
        self.write_project(manifest, dest, Some((filename, document)))
    }

    fn write_project(
        &self,
        manifest: ProjectManifest,
        dest: &Path,
        document: Option<(&str, &serde_json::Value)>,
    ) -> io::Result<PathBuf> {
        let dest = self.fresh_destination(dest)?;
        let tmp = tempfile::Builder::new()
            .prefix(".mw-export-")
            .tempdir_in(parent(&dest)?)?;
        for entry in &manifest.assets {
            if let Some(rel) = &entry.path {
                let a = self.get(&entry.id)?;
                let src = self.path(&a)?;
                let target = guarded_join(tmp.path(), rel)?;
                ensure_dir(parent(&target)?)?;
                restore_file(
                    &src,
                    &Object {
                        sha256: entry.sha256.clone(),
                        bytes: entry.bytes,
                    },
                    &target,
                )?;
                for dep in &entry.dependencies {
                    let file = guarded_join(parent(&src)?, &dep.path)?;
                    let out = guarded_join(parent(&target)?, &dep.path)?;
                    ensure_dir(parent(&out)?)?;
                    restore_file(
                        &file,
                        &Object {
                            sha256: dep.sha256.clone(),
                            bytes: dep.bytes,
                        },
                        &out,
                    )?;
                }
            }
        }
        save(
            &tmp.path().join("CREDITS.txt"),
            manifest.credits().as_bytes(),
        )?;
        if let Some((name, document)) = document {
            save(
                &tmp.path().join(name),
                &serde_json::to_vec_pretty(document)?,
            )?;
        }
        save(
            &tmp.path().join("assets.json"),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        if dest.try_exists()? {
            return Err(bad("destination appeared while packaging"));
        }
        fs::rename(tmp.path(), &dest)?;

        let track = || -> io::Result<()> {
            let mut lock = self.lock()?;
            for entry in &manifest.assets {
                let mut row = self.read_manifest(&entry.id)?;
                if !row.asset.projects.contains(&manifest.project) {
                    row.asset.projects.push(manifest.project.clone());
                    row.asset.revision += 1;
                    lock.commit(row, None)?;
                }
            }
            Ok(())
        };
        track().map_err(|e| {
            io::Error::other(format!(
                "project published to requested folder, usage tracking incomplete: {e}"
            ))
        })?;
        Ok(dest.join("assets.json"))
    }

    pub fn resolve(&self, manifest: &Path) -> io::Result<Vec<PathBuf>> {
        let data: ProjectManifest = serde_json::from_slice(&load(manifest, 64 << 20)?)?;
        if data.schema != 1 || !matches!(data.mode.as_str(), "reference" | "package") {
            return Err(bad("unsupported project asset manifest"));
        }
        data.assets
            .iter()
            .map(|item| {
                let asset = self.verify(&item.id)?;
                if entry(&asset, data.mode == "package") != *item {
                    return Err(bad("project and library receipts disagree"));
                }
                self.path(&asset)
            })
            .collect()
    }
}
