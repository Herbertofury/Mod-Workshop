//! Validate only the asset project's known files. No crawling unrelated trees,
//! network lookups, opening editors, extracting archives or running scripts.
use super::*;
use library::Dependency;

pub(super) const MAX_FILES: usize = 16_384;
const MAX_META: u64 = 32 << 20;
const CONTENT: &str = "A project file is missing, changed, or outside its folder";
const EXTRA: &str = "The asset project contains an unexpected file, directory or link";

pub(super) fn component(s: &str) -> bool {
    let stem = s
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !s.is_empty()
        && s.encode_utf16().count() <= 255
        && !s.ends_with(['.', ' '])
        && !s.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !s.chars().any(char::is_control)
        && !s.starts_with('.')
        && !matches!(
            stem.as_str(),
            "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
        )
        && !["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p).is_some_and(|n| {
                matches!(
                    n,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
}
fn relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 2048
        && path.split('/').count() <= 64
        && path.split('/').all(component)
}
pub(super) fn metadata(path: &Path) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(path).map_err(|_| CONTENT)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(EXTRA.into());
        }
    }
    if m.file_type().is_symlink() {
        return Err(EXTRA.into());
    }
    Ok(m)
}
pub(super) fn folder(root: &Path) -> Result<PathBuf> {
    if root.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(INVALID.into());
    }
    let root = std::path::absolute(root).map_err(|_| INVALID)?;
    if root.parent().is_none() {
        return Err(INVALID.into());
    }
    for path in root.ancestors().filter(|p| p.parent().is_some()) {
        if !metadata(path)?.is_dir() {
            return Err(INVALID.into());
        }
    }
    Ok(root)
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let m = metadata(path)?;
    if !m.is_file() || m.len() > limit {
        return Err(CONTENT.into());
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    fs::File::open(path)
        .map_err(|_| CONTENT)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| CONTENT)?;
    if bytes.len() as u64 != m.len() {
        return Err(CONTENT.into());
    }
    Ok(bytes)
}
pub(super) fn verify_file(path: &Path, bytes: u64, digest: &str) -> Result<()> {
    let m = metadata(path)?;
    if !m.is_file() || m.len() != bytes {
        return Err(CONTENT.into());
    }
    let mut hasher = Sha256::new();
    let file = fs::File::open(path).map_err(|_| CONTENT)?;
    let count =
        io::copy(&mut file.take(bytes.saturating_add(1)), &mut hasher).map_err(|_| CONTENT)?;
    if bytes != count || format!("{:x}", hasher.finalize()) != digest {
        return Err(CONTENT.into());
    }
    Ok(())
}
pub(super) fn valid_paths(row: &ProjectAsset) -> bool {
    if !component(&row.filename) {
        return false;
    }
    let mut occupied = BTreeSet::from([row.filename.to_lowercase()]);
    for d in &row.dependencies {
        if !relative(&d.path) || !digest(&d.sha256) || !occupied.insert(d.path.to_lowercase()) {
            return false;
        }
    }
    occupied.iter().all(|p| {
        p.match_indices('/')
            .all(|(i, _)| !occupied.contains(&p[..i]))
    })
}
pub(super) fn validate(m: &ProjectManifest) -> Result<()> {
    project_name(&m.project)?;
    if m.schema != 1
        || !matches!(m.mode.as_str(), "package" | "reference")
        || !(1..=LIMIT).contains(&m.assets.len())
    {
        return Err(INVALID.into());
    }
    let mut ids = BTreeSet::new();
    let mut count = 0;
    for row in &m.assets {
        count += 1 + row.dependencies.len();
        if count > MAX_FILES
            || !digest(&row.id)
            || !ids.insert(&row.id)
            || !digest(&row.sha256)
            || !valid_paths(row)
            || row.path
                != (m.mode == "package").then(|| format!("assets/{}/{}", row.id, row.filename))
        {
            return Err(INVALID.into());
        }
        if !privacy::public(row) {
            return Err(DENIED.into());
        }
    }
    if serde_json::to_vec_pretty(m).map_err(msg)?.len() as u64 > MAX_META
        || m.credits().len() as u64 > MAX_META
    {
        return Err("Project metadata is too large".into());
    }
    Ok(())
}

pub(super) fn requirements(data: &Value, files: &[Dependency]) -> (usize, usize) {
    let declared = files
        .iter()
        .map(|d| d.path.as_str())
        .collect::<BTreeSet<_>>();
    let required = data["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<BTreeSet<_>>();
    (required.len(), required.difference(&declared).count())
}

// Wavefront textures are often one hop beyond the OBJ's direct mtllib.
// Only use registered MTL sidecars. Unsupported map options need review.
fn material_references(
    file: &Path,
    relative_name: &str,
    expected: &mut BTreeSet<String>,
) -> Result<()> {
    let bytes = read(file, 4 << 20)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| INCOMPLETE)?;
    for line in text.lines() {
        let line = line.trim().split('#').next().unwrap_or_default().trim();
        let (key, name) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let key = key.to_ascii_lowercase();
        if !key.starts_with("map_")
            && !matches!(key.as_str(), "bump" | "norm" | "disp" | "decal" | "refl")
        {
            continue;
        }
        let name = name.trim().trim_matches('"');
        let name = name.strip_prefix("./").unwrap_or(name);
        if name.starts_with('-') || !relative(name) {
            return Err(INCOMPLETE.into());
        }
        let target = relative_name
            .rsplit_once('/')
            .map(|(prefix, _)| format!("{prefix}/{name}"))
            .unwrap_or_else(|| name.into());
        if expected.len() >= MAX_FILES {
            return Err(INCOMPLETE.into());
        }
        expected.insert(target);
    }
    Ok(())
}

fn inspect_bundle(path: &Path, names: &BTreeSet<&str>, data: &Value) -> Result<()> {
    if data["inspection_error"].is_string() || data["unresolved_references"] == true {
        return Err(INCOMPLETE.into());
    }
    // Follow declared names only within the caller's explicit file selection.
    // Never resolve an unlisted name against the filesystem.
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut pending = data["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    if format == "fbx" {
        // The FBX reader covers geometry only. Limit explicit companions to
        // texture images. Do not infer a path from an embedded FBX property.
        for name in names {
            let ext = name
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "tif" | "tiff" | "webp" | "tga" | "bmp" | "exr"
            ) {
                return Err(INCOMPLETE.into());
            }
            pending.insert((*name).to_owned());
        }
    }
    let base = path.parent().ok_or(INCOMPLETE)?;
    let mut visited = BTreeSet::new();
    while let Some(name) = pending.pop_first() {
        if !names.contains(name.as_str()) || !relative(&name) {
            return Err(INCOMPLETE.into());
        }
        if !visited.insert(name.clone()) {
            continue;
        }
        let file = base.join(&name);
        let info = library::inspect_asset_file(&file).map_err(|_| INCOMPLETE)?;
        if info["inspection_error"].is_string() || info["unresolved_references"] == true {
            return Err(INCOMPLETE.into());
        }
        if name.to_ascii_lowercase().ends_with(".mtl") {
            folder(file.parent().ok_or(INCOMPLETE)?)?;
            material_references(&file, &name, &mut pending)?;
        }
        for reference in info["dependencies"].as_array().into_iter().flatten() {
            let child = reference.as_str().ok_or(INCOMPLETE)?;
            let target = match name.rsplit_once('/') {
                Some((prefix, _)) => format!("{prefix}/{child}"),
                None => child.to_owned(),
            };
            if !names.contains(target.as_str()) {
                return Err(INCOMPLETE.into());
            }
            pending.insert(target);
        }
    }
    if names.len() != visited.len() {
        return Err(INCOMPLETE.into());
    }
    Ok(())
}

pub(super) fn dependencies(path: &Path, row: &ProjectAsset, data: &Value) -> Result<()> {
    let names = row.dependencies.iter().map(|d| d.path.as_str()).collect();
    inspect_bundle(path, &names, data)
}

/// Resolve a single caller-selected file below an existing directory.
pub(crate) fn scoped_input(root: &Path, label: &str) -> Result<PathBuf> {
    let name = label.replace('\\', "/");
    if !relative(&name) {
        return Err("Use a relative file inside the import folder".into());
    }
    let file = folder(root)?.join(name);
    folder(file.parent().ok_or(CONTENT)?)?;
    if !metadata(&file)?.is_file() {
        return Err(CONTENT.into());
    }
    Ok(file)
}

/// Import an explicit group under the primary file's parent. Empty selections
/// retain single-file import behavior, including recoverable partial assets.
pub fn import_bundle(
    lib: &Library,
    main: &Path,
    source: Source,
    companions: &[String],
) -> Result<Asset> {
    if companions.is_empty() {
        return lib.import(main, source).map_err(msg);
    }
    if companions.len() >= MAX_FILES || main.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err("Check the primary file and companion count".into());
    }
    let main = std::path::absolute(main).map_err(|_| CONTENT)?;
    let base = main.parent().ok_or(CONTENT)?;
    let filename = main.file_name().and_then(|f| f.to_str()).ok_or(CONTENT)?;
    let main = scoped_input(base, filename)?;
    let normalized: Vec<_> = companions.iter().map(|s| s.replace('\\', "/")).collect();
    let mut unique = BTreeSet::from([filename.to_lowercase()]);
    for name in &normalized {
        if !relative(name) || !unique.insert(name.to_lowercase()) {
            return Err("Choose distinct companion files beside or below the primary file".into());
        }
    }
    let names = normalized.iter().map(String::as_str).collect();
    let data = library::inspect_asset_file(&main).map_err(|_| INCOMPLETE)?;
    inspect_bundle(&main, &names, &data)?;
    let files = normalized.iter().map(|n| base.join(n)).collect::<Vec<_>>();
    lib.import_bundle(&main, source, &files).map_err(msg)
}

// Compare entry names before opening anything beneath an exported directory.
// This ensures an unexpected subtree is rejected without entering it.
fn inventory(dir: &Path, m: &ProjectManifest) -> Result<()> {
    let mut dirs = BTreeSet::from([PathBuf::new()]);
    let mut files = BTreeSet::from([PathBuf::from("assets.json"), PathBuf::from("CREDITS.txt")]);
    for row in &m.assets {
        if let Some(rel) = &row.path {
            let main = PathBuf::from(rel);
            let base = main.parent().ok_or(INVALID)?;
            for dep in &row.dependencies {
                files.insert(base.join(&dep.path));
            }
            files.insert(main);
        }
    }
    for file in &files {
        for parent in file.ancestors().skip(1) {
            dirs.insert(parent.to_owned());
            if dirs.len() > MAX_FILES {
                return Err(INVALID.into());
            }
        }
    }
    let mut found = 0;
    for name in &dirs {
        let here = dir.join(name);
        if !metadata(&here)?.is_dir() {
            return Err(CONTENT.into());
        }
        for entry in fs::read_dir(&here).map_err(|_| CONTENT)? {
            let f = entry.map_err(|_| CONTENT)?;
            let item = name.join(f.file_name());
            let typ = metadata(&f.path())?;
            if !(typ.is_dir() && dirs.contains(&item) || typ.is_file() && files.contains(&item)) {
                return Err(EXTRA.into());
            }
            found += 1;
        }
    }
    if found + 1 != files.len() + dirs.len() {
        return Err(CONTENT.into());
    }
    Ok(())
}

/// Validate the exact asset folder and generated attribution. With a library,
/// compare the selected identities and current permission evidence. Without a
/// library, only packages can be checked and no rights assertion is made.
pub fn check(lib: Option<&Library>, path: &Path, expected: Option<&str>) -> Result<Check> {
    let dir = folder(path)?;
    let bytes = read(&dir.join("assets.json"), MAX_META)?;
    let manifest_sha256 = hash(&bytes);
    expect(&manifest_sha256, expected)?;
    let m: ProjectManifest = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    validate(&m)?;
    if serde_json::from_slice::<Value>(&bytes).map_err(|_| INVALID)?
        != serde_json::to_value(&m).map_err(msg)?
    {
        return Err(INVALID.into());
    }
    if lib.is_none() && m.mode == "reference" {
        return Err("A reference requires its current library".into());
    }
    inventory(&dir, &m)?;
    let text = read(&dir.join("CREDITS.txt"), MAX_META)?;
    if text != m.credits().as_bytes() {
        return Err("Project credits differ from the manifest".into());
    }
    let asset_ids = m.assets.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
    if let Some(lib) = lib {
        let expected = if m.mode == "reference" {
            lib.plan_reference(&asset_ids, &m.project)
        } else {
            lib.plan_export(&asset_ids, &m.project)
        }
        .map_err(|_| UNAVAILABLE)?;
        if expected != m {
            return Err("The project differs from the library".into());
        }
        super::validate(lib, &m)?;
    }
    let mut payload_bytes = 0u64;
    let mut files_checked = 0;
    for row in &m.assets {
        if let Some(rel) = &row.path {
            let main = dir.join(rel);
            verify_file(&main, row.bytes, &row.sha256)?;
            for dep in &row.dependencies {
                let file = main.parent().ok_or(INVALID)?.join(&dep.path);
                verify_file(&file, dep.bytes, &dep.sha256)?;
            }
            let data = library::inspect_asset_file(&main).map_err(|_| INCOMPLETE)?;
            dependencies(&main, row, &data)?;
            for size in std::iter::once(row.bytes).chain(row.dependencies.iter().map(|d| d.bytes)) {
                payload_bytes = payload_bytes.checked_add(size).ok_or(INVALID)?;
                files_checked += 1;
            }
        }
    }
    Ok(Check {
        schema: 1,
        project: m.project,
        mode: m.mode,
        manifest_sha256,
        credits_sha256: hash(&text),
        asset_ids,
        assets: m.assets,
        files_checked,
        payload_bytes,
        matched_library: lib.is_some(),
        matched_expected: expected.is_some(),
    })
}
