//! One selected receipt at a time. Never infer rights from an incoming manifest,
//! recreate missing receipts or overwrite files with different content.
use super::*;

const CONFLICT: &str = "An existing file differs or is inaccessible. Inspect it before recovery";
const MISMATCH: &str = "The selected package entry does not match the existing library receipt";

#[derive(Debug, Serialize)]
pub struct Recovery {
    pub id: String,
    pub project: String,
    pub manifest_sha256: String,
    pub action: &'static str,
    pub applied: bool,
    pub verified: bool,
    pub missing_files: usize,
    pub missing_bytes: u64,
    pub linked: bool,
    /// A recovered link must keep its target in place for further use.
    pub uses_package_for_link: bool,
}

fn matches_receipt(row: &ProjectAsset, a: &Asset) -> bool {
    let s = &a.source;
    row.id == a.id
        && row.sha256 == a.sha256
        && row.bytes == a.bytes
        && row.dependencies == a.dependencies
        && row.filename == s.filename
        && row.creator == s.creator
        && row.source == s.site
        && row.url == s.url
        && row.source_id == s.source_id
        && row.version == s.version
        && row.license == s.license
        && row.license_url == s.license_url
        && row.credit == s.rights.credit
}

fn missing(path: &Path, bytes: u64, hash: &str) -> Result<bool> {
    // Stop at the first absent ancestor. Never follow a link to do a check.
    let mut prefix = PathBuf::new();
    for component in path.components() {
        prefix.push(component);
        if matches!(component, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        match fs::symlink_metadata(&prefix) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(true),
            Err(_) => return Err(CONFLICT.into()),
            Ok(_) => {
                files::metadata(&prefix).map_err(|_| CONFLICT)?;
            }
        }
    }
    files::verify_file(path, bytes, hash).map_err(|_| CONFLICT)?;
    Ok(false)
}

/// Check a pinned portable package, then recover one missing original or its
/// registered companions. Existing records and a separately held manifest
/// fingerprint are mandatory. With apply=false, perform every check but write
/// nothing. Linked originals reconnect to the verified package copy in place.
pub fn recover(
    lib: &Library,
    directory: &Path,
    id: &str,
    expected: &str,
    apply: bool,
) -> Result<Recovery> {
    if !digest(id) || !digest(expected) {
        return Err("Supply an asset ID and its reviewed package fingerprint".into());
    }
    let item = original(lib, id)?;
    let directory = files::folder(directory)?;
    let report = check(None, &directory, Some(expected))?;
    let entry = report.assets.iter().find(|a| a.id == id).ok_or(MISMATCH)?;
    if !matches_receipt(entry, &item) {
        return Err(MISMATCH.into());
    }
    if let Some(derived) = &item.derivative {
        let master = lib
            .verify(&derived.original_id)
            .map_err(|_| "Recover the associated original first")?;
        if master.source.mature || master.sha256 != derived.original_sha256 {
            return Err(MISMATCH.into());
        }
    }
    let source = directory.join(entry.path.as_ref().ok_or(MISMATCH)?);
    let dest = lib.path(&item).map_err(|_| CONFLICT)?;
    let base = dest.parent().ok_or(CONFLICT)?;
    let mut missing_files = 0;
    let mut missing_bytes = 0u64;
    for (file, bytes, sha) in std::iter::once((dest.clone(), item.bytes, &item.sha256)).chain(
        item.dependencies
            .iter()
            .map(|d| (base.join(&d.path), d.bytes, &d.sha256)),
    ) {
        if missing(&file, bytes, sha)? {
            missing_files += 1;
            missing_bytes = missing_bytes.checked_add(bytes).ok_or(INVALID)?;
        }
    }
    let action = if missing_files == 0 {
        "unchanged"
    } else if item.linked {
        "relink"
    } else {
        "repair"
    };
    let applied = apply && missing_files != 0;
    if applied {
        if item.linked {
            lib.relink(id, &source).map_err(|_| CONFLICT)?;
        } else {
            lib.repair(id, &source).map_err(|_| CONFLICT)?;
        }
    }
    let verified = applied || missing_files == 0;
    if verified {
        lib.verify(id).map_err(|_| UNAVAILABLE)?;
    }
    Ok(Recovery {
        id: id.into(),
        project: report.project,
        manifest_sha256: report.manifest_sha256,
        action,
        applied,
        verified,
        missing_files,
        missing_bytes,
        linked: item.linked,
        uses_package_for_link: item.linked && (applied || dest == source),
    })
}
