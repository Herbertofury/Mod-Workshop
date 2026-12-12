//! Asset-only project handoff. A reference pins library objects without
//! duplicating them. A package can be checked without opening any library.
use super::*;
use library::{ProjectAsset, ProjectManifest};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, path::Component};

mod files;
mod privacy;
mod recovery;
pub(crate) use files::scoped_input;
pub use files::{check, import_bundle};
pub(crate) use privacy::{for_agent, plain};
pub use recovery::{Recovery, recover};

const LIMIT: usize = 1024;
const INVALID: &str = "Expected a scoped Workshop asset project";
const DENIED: &str = "Project metadata or source links require review";
const UNAVAILABLE: &str = "A selected master, dependency or original is missing or changed";
const INCOMPLETE: &str = "Unresolved dependency or invalid technical metadata";
const DEST: &str = "Use a fresh project directory outside the library";
const STALE: &str = "The project manifest differs from the reviewed fingerprint";

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn selection(ids: &[String]) -> Result<BTreeSet<&String>> {
    if !(1..=LIMIT).contains(&ids.len()) || !ids.iter().all(|v| digest(v)) {
        return Err("Supply 1 to 1024 valid asset IDs".into());
    }
    Ok(ids.iter().collect())
}
fn project_name(project: &str) -> Result<()> {
    if project.trim() != project || !files::component(project) || !privacy::plain(project) {
        return Err("Use a project name without paths, links or control characters".into());
    }
    Ok(())
}
fn fingerprint(m: &ProjectManifest) -> Result<String> {
    Ok(hash(&serde_json::to_vec_pretty(m).map_err(msg)?))
}
fn expect(actual: &str, wanted: Option<&str>) -> Result<()> {
    if wanted.is_some_and(|digest| digest != actual) {
        return Err(STALE.into());
    }
    Ok(())
}
fn original(lib: &Library, id: &str) -> Result<Asset> {
    lib.get(id)
        .ok()
        .filter(|a| !a.source.mature)
        .ok_or_else(|| "Asset unavailable in this view".into())
}

#[derive(Debug, Serialize)]
pub struct ReviewItem {
    pub id: String,
    pub sha256: String,
    pub bytes: u64,
    pub dependencies: usize,
    pub required_dependencies: usize,
    pub missing_dependencies: usize,
    pub attribution: Option<bool>,
    pub issues: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Review {
    pub schema: u32,
    pub project: String,
    pub asset_count: usize,
    pub distinct_masters: usize,
    pub file_count: usize,
    pub payload_bytes: u64,
    pub reference_ready: bool,
    pub package_ready: bool,
    pub reference_sha256: Option<String>,
    pub package_sha256: Option<String>,
    pub credits_sha256: Option<String>,
    pub items: Vec<ReviewItem>,
}

/// Inspect every selected record, including any missing registered files or
/// unresolved external resources. A review neither writes files nor adds usage.
pub fn review(lib: &Library, project: &str, ids: &[String]) -> Result<Review> {
    project_name(project)?;
    let ids = selection(ids)?;
    let mut reference = ProjectManifest {
        schema: 1,
        mode: "reference".into(),
        project: project.into(),
        assets: vec![],
    };
    let mut assets = BTreeSet::new();
    let mut files = 0;
    let mut bytes = 0u64;
    let mut rows = vec![];
    let mut reference_ready = true;
    let mut package_ready = true;
    for id in ids {
        let a = original(lib, id)?;
        assets.insert(a.sha256.clone());
        let mut row = ReviewItem {
            id: id.clone(),
            sha256: a.sha256.clone(),
            bytes: a.bytes,
            dependencies: a.dependencies.len(),
            required_dependencies: 0,
            missing_dependencies: 0,
            attribution: a.source.rights.attribution,
            issues: vec![],
        };
        for size in std::iter::once(a.bytes).chain(a.dependencies.iter().map(|d| d.bytes)) {
            files += 1;
            bytes = bytes
                .checked_add(size)
                .ok_or("Project byte count overflow")?;
        }
        if files > files::MAX_FILES {
            return Err("Too many files in a project".into());
        }
        let requirements = files::requirements(&a.technical, &a.dependencies);
        row.required_dependencies = requirements.0;
        row.missing_dependencies = requirements.1;
        if row.missing_dependencies > 0 {
            row.issues.push("missing_dependencies");
        }
        if a.technical["unresolved_references"] == true {
            row.issues.push("unresolved_references");
        }
        if a.technical["inspection_error"].is_string() {
            row.issues.push("inspection_failed");
        }
        match lib.plan_reference(std::slice::from_ref(id), project) {
            Err(_) => row.issues.push("missing_or_changed_files"),
            Ok(mut m) => {
                let item = m.assets.pop().ok_or(INVALID)?;
                if !privacy::public(&item) || !files::valid_paths(&item) {
                    row.issues.push("metadata_needs_review");
                } else if row.issues.is_empty() {
                    let path = lib.path(&a).map_err(|_| UNAVAILABLE)?;
                    if files::dependencies(&path, &item, &a.technical).is_err() {
                        row.issues.push("dependency_review_required");
                    }
                }
                reference.assets.push(item);
            }
        }
        reference_ready &= row.issues.is_empty();
        if !a.source.export_allowed() {
            row.issues.push("redistribution_needs_review");
        }
        package_ready &= row.issues.is_empty();
        rows.push(row);
    }
    let reference_sha256 = reference_ready
        .then(|| fingerprint(&reference))
        .transpose()?;
    let credits_sha256 = reference_ready.then(|| hash(reference.credits().as_bytes()));
    let package_sha256 = if package_ready {
        reference.mode = "package".into();
        for row in &mut reference.assets {
            row.path = Some(format!("assets/{}/{}", row.id, row.filename));
        }
        Some(fingerprint(&reference)?)
    } else {
        None
    };
    Ok(Review {
        schema: 1,
        project: project.into(),
        asset_count: rows.len(),
        distinct_masters: assets.len(),
        file_count: files,
        payload_bytes: bytes,
        reference_ready,
        package_ready,
        reference_sha256,
        package_sha256,
        credits_sha256,
        items: rows,
    })
}

#[derive(Debug, Serialize)]
pub struct Credits {
    pub asset_count: usize,
    pub credits: String,
    pub credits_sha256: String,
}
/// Generate precisely the library's CREDITS.txt in memory for the selection.
pub fn credits(lib: &Library, ids: &[String]) -> Result<Credits> {
    selection(ids)?;
    let manifest = lib
        .plan_reference(ids, "Credits")
        .map_err(|_| UNAVAILABLE)?;
    validate(lib, &manifest)?;
    let credits = manifest.credits();
    Ok(Credits {
        asset_count: manifest.assets.len(),
        credits_sha256: hash(credits.as_bytes()),
        credits,
    })
}
fn validate(lib: &Library, m: &ProjectManifest) -> Result<()> {
    files::validate(m)?;
    for row in &m.assets {
        let item = original(lib, &row.id)?;
        let path = lib.path(&item).map_err(|_| UNAVAILABLE)?;
        files::dependencies(&path, row, &item.technical)?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Publication {
    pub manifest: PathBuf,
    pub manifest_sha256: String,
    pub credits_sha256: String,
    pub mode: String,
    pub asset_count: usize,
}
/// Keep the legacy writer's atomic publication and usage tracking. Enforce
/// dependency closure, public projection and an optional preflight fingerprint
/// against the exact manifest the writer is about to publish.
pub fn publish(
    lib: &Library,
    ids: &[String],
    directory: &Path,
    project: &str,
    reference: bool,
    expected: Option<&str>,
) -> Result<Publication> {
    selection(ids)?;
    project_name(project)?;
    let mut checked = None;
    let mut rejected = None;
    let written = lib.export_checked(ids, directory, project, reference, |m| {
        let preflight = (|| -> Result<_> {
            validate(lib, m)?;
            let digest = fingerprint(m)?;
            expect(&digest, expected)?;
            Ok((
                digest,
                hash(m.credits().as_bytes()),
                m.mode.clone(),
                m.assets.len(),
            ))
        })();
        match preflight {
            Ok(v) => {
                checked = Some(v);
                Ok(())
            }
            Err(e) => {
                rejected = Some(e);
                Err(io::Error::other("Project preflight failed"))
            }
        }
    });
    let manifest = written.map_err(|e| {
        rejected.unwrap_or_else(|| {
            match e.kind() {
                io::ErrorKind::AlreadyExists => DEST,
                io::ErrorKind::PermissionDenied => "Review redistribution or destination access",
                io::ErrorKind::Other if e.to_string().starts_with("project published") => {
                    "Project written. Review usage tracking before retrying"
                }
                _ => "Project creation failed. Check files, permissions and the destination",
            }
            .into()
        })
    })?;
    let (manifest_sha256, credits_sha256, mode, asset_count) = checked.ok_or(INVALID)?;
    Ok(Publication {
        manifest,
        manifest_sha256,
        credits_sha256,
        mode,
        asset_count,
    })
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub schema: u32,
    pub project: String,
    pub mode: String,
    pub manifest_sha256: String,
    pub credits_sha256: String,
    pub asset_ids: Vec<String>,
    pub assets: Vec<ProjectAsset>,
    pub files_checked: usize,
    pub payload_bytes: u64,
    pub matched_library: bool,
    pub matched_expected: bool,
}

#[derive(Debug, Serialize)]
pub struct UsageItem {
    pub project: String,
    pub mode: String,
    pub manifest_sha256: String,
}

#[derive(Debug, Serialize)]
pub struct Usage {
    pub id: String,
    pub recorded_count: usize,
    pub verified: Vec<UsageItem>,
    pub scoped: bool,
}

/// Names in a record may be personal annotations. Only return a name when
/// the caller supplied a project root and the exact project verifies there.
pub fn usage(lib: &Library, id: &str, root: Option<&Path>) -> Result<Usage> {
    let item = original(lib, id)?;
    let names = item.projects.iter().collect::<BTreeSet<_>>();
    let mut verified = vec![];
    if let Some(root) = root {
        let root = files::folder(root)?;
        for name in &names {
            if project_name(name).is_err() {
                continue;
            }
            if let Ok(check) = check(Some(lib), &root.join(name), None)
                && check.project == name.as_str()
                && check.asset_ids.iter().any(|v| v == id)
            {
                verified.push(UsageItem {
                    project: check.project,
                    mode: check.mode,
                    manifest_sha256: check.manifest_sha256,
                });
            }
        }
    }
    Ok(Usage {
        id: id.into(),
        recorded_count: names.len(),
        verified,
        scoped: root.is_some(),
    })
}

pub(crate) fn scoped(root: &Path, name: &str) -> Result<PathBuf> {
    project_name(name)?;
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err("Choose a simple project name".into());
    }
    Ok(files::folder(root)?.join(name))
}
