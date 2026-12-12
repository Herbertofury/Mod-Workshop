//! An expiring digest prevents two processes from submitting one review.
//! No profile name, URL, API response or account material is written here.
use super::{LOCAL, Plan, Result, TTL};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::Path,
};
const MAX: usize = 512;
const REPLAY: &str =
    "This review has already been submitted. Check GitHub before previewing a new action.";
const BUSY: &str =
    "Another approval is being recorded for this library. Check GitHub before reviewing again.";
const LIMIT: u64 = 64 * 1024;

/// The enclosing follows directory has already passed Store::open.
fn regular(path: &Path) -> Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(LOCAL.into()),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(LOCAL.into());
        }
    }
    if !meta.is_file() {
        return Err(LOCAL.into());
    }
    Ok(true)
}

pub(super) fn reserve(root: &Path, plan: &Plan, time: u64) -> Result<()> {
    let dir = root.join(".modworkshop/follows");
    let gate = dir.join("github-attempts-v1.lock");
    let file = dir.join("github-attempts-v1.json");
    regular(&gate)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .truncate(false)
        .create(true)
        .open(gate)
        .map_err(|_| LOCAL)?;
    lock.try_lock().map_err(|_| BUSY)?;
    let mut recent: BTreeMap<String, u64> = if regular(&file)? {
        let mut bytes = Vec::new();
        File::open(&file)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|_| LOCAL)?;
        if bytes.len() as u64 > LIMIT {
            return Err(LOCAL.into());
        }
        serde_json::from_slice(&bytes).map_err(|_| LOCAL)?
    } else {
        BTreeMap::new()
    };
    if recent.len() > MAX
        || recent.iter().any(|(id, expiry)| {
            id.len() != 64
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                || *expiry > time.saturating_add(TTL)
        })
    {
        return Err(LOCAL.into());
    }
    recent.retain(|_, expiry| *expiry > time);
    if recent.contains_key(&plan.fingerprint) {
        return Err(REPLAY.into());
    }
    if recent.len() >= MAX {
        return Err(BUSY.into());
    }
    recent.insert(plan.fingerprint.clone(), plan.expires_at);
    // Commit before dispatch. If the client terminates after this step the
    // previous review cannot accidentally trigger a second request.
    crate::save_json(&file, &recent).map_err(|_| LOCAL.into())
}
