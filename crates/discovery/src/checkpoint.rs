//! Durable state for a single provider selection. Never stores a download URL,
//! redirect, credential, arbitrary destination, or HTTP header. The caller
//! supplies a private cache root and still reviews the live provider plan.
use super::{RemoteAsset, Result, Source, Variant, now, source_id, transfer::check_staging_dir};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Reservations include all files in each transfer. No automatic eviction.
pub const CHECKPOINT_CAP_BYTES: u64 = 4 << 30;
const JOBS: usize = 128;
const PIECE: usize = 4 << 20;
const MAX_PARTS: usize = 2048;
const FORMAT: &str = "ModWorkshop-checkpoint-v1";
const MAGIC: &[u8; 8] = b"MWPART1\0";
const HEADER: usize = MAGIC.len() + 8 + 32;
const MANIFEST: &str = "job.json";
const LEASE: &str = "job.lock";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TransferCheckpoint {
    pub key: String,
    pub source: String,
    pub id: String,
    pub variant: String,
    pub name: String,
    pub bytes: u64,
    pub total: u64,
    pub updated_at: u64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    plan: String,
    item: TransferCheckpoint,
}

fn hex_digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Stable within one library. A changed file, rights or version requires
/// fresh review and explicit discard of any older transfer of the same choice.
pub fn checkpoint_id(source: &str, id: &str, variant: &str) -> String {
    let source = source_id(source).unwrap_or(source);
    hex_digest(&serde_json::to_vec(&(FORMAT, source, id, variant)).expect("string tuple"))
}

impl Record {
    fn for_asset(asset: &RemoteAsset, file: &Variant) -> Result<Self> {
        let key = checkpoint_id(&asset.source, &asset.id, &file.id);
        let plan = hex_digest(
            &serde_json::to_vec(&(
                &key,
                &asset.version,
                &asset.url,
                &asset.creator,
                &asset.license,
                &asset.license_url,
                asset.transfer_digest(&file.id),
                file,
            ))
            .map_err(io_error)?,
        );
        let record = Self {
            format: FORMAT.into(),
            plan,
            item: TransferCheckpoint {
                key,
                source: asset.source.clone(),
                id: asset.id.clone(),
                variant: file.id.clone(),
                name: asset.name.clone(),
                bytes: 0,
                total: file.total_bytes().ok_or("Invalid checkpoint size")?,
                updated_at: now(),
            },
        };
        record.validate(&record.item.key)?;
        Ok(record)
    }

    fn validate(&self, key: &str) -> Result<()> {
        let item = &self.item;
        let source = Source::parse(&item.source)?;
        source.check_id(&item.id)?;
        if source.id() != item.source
            || self.format != FORMAT
            || !valid_digest(&self.plan)
            || key != item.key
            || key != checkpoint_id(&item.source, &item.id, &item.variant)
            || item.bytes != 0
            || item.total == 0
            || item.total > CHECKPOINT_CAP_BYTES
            || item.variant.is_empty()
            || item.variant.len() > 300
            || !item
                .variant
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" _-./+".contains(&b))
            || item.name.len() > 1024
            || item.name.chars().any(char::is_control)
        {
            return Err(
                "Invalid checkpoint identity or transfer exceeds the 4 GiB reservation limit"
                    .into(),
            );
        }
        Ok(())
    }

    fn read(dir: &Path, key: &str) -> Result<Self> {
        check_staging_dir(dir)?;
        let mut bytes = Vec::new();
        private_file(&dir.join(MANIFEST), false)?
            .take(8193)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() > 8192 {
            return Err("Oversized checkpoint manifest".into());
        }
        let record: Self =
            serde_json::from_slice(&bytes).map_err(|_| "Unrecognized transfer manifest")?;
        record.validate(key)?;
        Ok(record)
    }
}

fn io_error(e: impl std::fmt::Display) -> String {
    format!("Transfer checkpoint ({e})")
}

pub(super) fn private_file(path: &Path, write: bool) -> Result<File> {
    let meta = path.symlink_metadata().map_err(io_error)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err("Expected a regular checkpoint file".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err("Checkpoint file is a reparse point".into());
        }
    }
    let file = File::options()
        .read(true)
        .write(write)
        .open(path)
        .map_err(io_error)?;
    #[cfg(windows)]
    let links = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: file owns this handle for the duration of the call and
        // info is valid writable storage for the documented Win32 result.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io_error(std::io::Error::last_os_error()));
        }
        info.nNumberOfLinks
    };
    #[cfg(unix)]
    let links = {
        use std::os::unix::fs::MetadataExt;
        file.metadata().map_err(io_error)?.nlink()
    };
    #[cfg(not(any(windows, unix)))]
    let links = 0;
    if links != 1 {
        return Err("Cannot use a shared checkpoint file".into());
    }
    Ok(file)
}

fn lock_file(path: &Path, exclusive_job: bool) -> Result<File> {
    let lock = match File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => private_file(path, true)?,
        Err(e) => return Err(io_error(e)),
    };
    if lock.metadata().map_err(io_error)?.len() != 0 {
        return Err("Unrecognized checkpoint lock".into());
    }
    if exclusive_job {
        lock.try_lock()
            .map_err(|_| "This transfer is already active")?;
    } else {
        lock.lock().map_err(io_error)?;
    }
    Ok(lock)
}

fn root_lock(root: &Path, create: bool) -> Result<Option<File>> {
    if root.as_os_str().is_empty()
        || root
            .components()
            .any(|part| part == std::path::Component::ParentDir)
    {
        return Err("Missing transfer cache directory".into());
    }
    let root = std::path::absolute(root).map_err(io_error)?;
    let parent = root
        .parent()
        .ok_or("Choose a dedicated transfer cache folder")?;
    if !root.try_exists().map_err(io_error)? {
        if !create {
            return Ok(None);
        }
        check_staging_dir(parent)?;
        match fs::create_dir(&root) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(e) => return Err(io_error(e)),
        }
    }
    check_staging_dir(&root)?;
    lock_file(&root.join("mw-checkpoint-v1.lock"), false).map(Some)
}

pub(super) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing cache folder")?)
        .map_err(io_error)?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_data())
        .map_err(io_error)?;
    tmp.persist_noclobber(path).map_err(|e| io_error(e.error))?;
    Ok(())
}

#[derive(Debug)]
struct Part {
    path: PathBuf,
    start: u64,
    length: u64,
    hash: String,
    updated_at: u64,
}

impl Part {
    fn read(&self, key: &str, stamp: Option<&[u8; 32]>) -> Result<Vec<u8>> {
        let mut frame = Vec::with_capacity(self.length as usize + HEADER);
        private_file(&self.path, false)?
            .take((PIECE + HEADER + 1) as u64)
            .read_to_end(&mut frame)
            .map_err(io_error)?;
        let mut hash = Sha256::new();
        hash.update(key);
        hash.update(&frame);
        if frame.len() != HEADER + self.length as usize
            || &frame[..8] != MAGIC
            || frame[8..16] != self.start.to_le_bytes()
            || format!("{:x}", hash.finalize()) != self.hash
        {
            return Err("Damaged checkpoint. Saved data was left untouched".into());
        }
        if stamp.is_some_and(|expected| frame[16..HEADER] != *expected) {
            return Err(
                "Provider file changed since suspension. Review and discard the previous transfer"
                    .into(),
            );
        }
        Ok(frame)
    }
}

fn parts(dir: &Path, total: u64) -> Result<Vec<Part>> {
    let mut parts = vec![];
    for entry in fs::read_dir(dir).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let name = entry.file_name();
        let Some((offset, hash)) = name
            .to_str()
            .and_then(|s| s.strip_prefix("part-"))
            .and_then(|s| s.strip_suffix(".mwpart"))
            .and_then(|s| s.split_once('-'))
        else {
            continue;
        };
        if !valid_digest(hash)
            || offset.len() != 16
            || !offset.bytes().all(|b| b.is_ascii_hexdigit())
        {
            continue;
        }
        if parts.len() >= MAX_PARTS {
            return Err("Too many saved transfer segments".into());
        }
        let start = u64::from_str_radix(offset, 16).map_err(io_error)?;
        let meta = private_file(&entry.path(), false)?
            .metadata()
            .map_err(io_error)?;
        let length = meta
            .len()
            .checked_sub(HEADER as u64)
            .filter(|n| (1..=PIECE as u64).contains(n))
            .ok_or("Invalid transfer segment size")?;
        let updated_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .unwrap_or_default()
            .as_secs();
        parts.push(Part {
            path: entry.path(),
            start,
            length,
            hash: hash.to_owned(),
            updated_at,
        });
    }
    parts.sort_by_key(|p| p.start);
    let mut end = 0;
    for part in &parts {
        if part.start != end || end + part.length > total {
            return Err("Incomplete or overlapping saved transfer segments".into());
        }
        end += part.length;
    }
    Ok(parts)
}

fn records(root: &Path) -> Result<Vec<Record>> {
    let mut records = vec![];
    for entry in fs::read_dir(root).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let name = entry.file_name();
        let Some(key) = name
            .to_str()
            .and_then(|s| s.strip_prefix("mw-"))
            .filter(|s| valid_digest(s))
        else {
            continue;
        };
        check_staging_dir(&entry.path())?;
        if !entry.path().join(MANIFEST).try_exists().map_err(io_error)? {
            // A directory may contain unrelated files left after a discard.
            continue;
        }
        if records.len() >= JOBS {
            return Err("Transfer queue exceeds the checkpoint limit".into());
        }
        records.push(Record::read(&entry.path(), key)?);
    }
    Ok(records)
}

/// Inventory only. Actual bytes are rehashed, in order, against new provider
/// evidence and final file checksums before a resumed transfer can complete.
pub fn checkpoints(root: &Path) -> Result<Vec<TransferCheckpoint>> {
    let Some(_guard) = root_lock(root, false)? else {
        return Ok(vec![]);
    };
    let mut result = vec![];
    for record in records(root)? {
        let mut item = record.item;
        for part in parts(&root.join(format!("mw-{}", item.key)), item.total)? {
            item.bytes += part.length;
            item.updated_at = item.updated_at.max(part.updated_at);
        }
        result.push(item);
    }
    result.sort_by_key(|row| std::cmp::Reverse(row.updated_at));
    Ok(result)
}

pub(super) struct Session {
    dir: PathBuf,
    record: Record,
    lease: Option<File>,
    parts: Vec<Part>,
    saved: u64,
    stamp: Option<[u8; 32]>,
    pending: Vec<u8>,
}

impl Session {
    pub(super) fn open(root: &Path, asset: &RemoteAsset, file: &Variant) -> Result<Self> {
        let requested = Record::for_asset(asset, file)?;
        let _guard = root_lock(root, true)?;
        let dir = root.join(format!("mw-{}", requested.item.key));
        let record = if dir.try_exists().map_err(io_error)? {
            let old = Record::read(&dir, &requested.item.key)?;
            if old.plan != requested.plan || old.item.total != requested.item.total {
                return Err("Saved offer changed. Review the new files and explicitly discard the old checkpoint".into());
            }
            old
        } else {
            let current = records(root)?;
            let reserved = current.iter().map(|r| r.item.total).sum::<u64>();
            if current.len() >= JOBS || reserved + requested.item.total > CHECKPOINT_CAP_BYTES {
                return Err("Transfer cache is full (4 GiB or 128 jobs). Complete or discard a saved job first".into());
            }
            let bytes = serde_json::to_vec(&requested).map_err(io_error)?;
            fs::create_dir(&dir).map_err(io_error)?;
            if let Err(error) = write_new(&dir.join(MANIFEST), &bytes) {
                let _ = fs::remove_dir(&dir);
                return Err(error);
            }
            requested
        };
        let lease = Some(lock_file(&dir.join(LEASE), true)?);
        let parts = parts(&dir, record.item.total)?;
        let saved = parts.iter().map(|p| p.length).sum();
        Ok(Self {
            dir,
            record,
            lease,
            parts,
            saved,
            stamp: None,
            pending: vec![],
        })
    }

    pub(super) fn restore(
        &mut self,
        base: u64,
        length: u64,
        stamp: Option<[u8; 32]>,
        put: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<u64> {
        self.flush()?;
        self.stamp = None;
        if base > self.saved {
            return Ok(0);
        }
        self.stamp = stamp;
        if base == self.saved {
            return Ok(0);
        }
        let stamp = stamp.ok_or(
            "Provider can no longer verify this transfer. Discard the saved job to restart",
        )?;
        self.read_prefix(base, length, stamp, put)
    }

    pub(super) fn stamp(&self) -> Option<[u8; 32]> {
        self.stamp
    }

    /// Read only the contiguous segments for this bundle member. During
    /// final assembly the final segment can still be in memory.
    pub(super) fn read_prefix(
        &self,
        base: u64,
        length: u64,
        stamp: [u8; 32],
        mut put: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<u64> {
        let mut offset = base;
        for part in self
            .parts
            .iter()
            .filter(|p| p.start >= base && p.start < base + length)
        {
            if part.start != offset || part.start + part.length > base + length {
                return Err("Saved segment crosses a bundle member boundary".into());
            }
            let frame = part.read(&self.record.item.key, Some(&stamp))?;
            put(&frame[HEADER..])?;
            offset += part.length;
        }
        if offset != self.saved.min(base + length) {
            return Err("Saved transfer prefix is incomplete".into());
        }
        if offset < base + length && !self.pending.is_empty() {
            if offset != self.saved
                || self.stamp != Some(stamp)
                || offset + self.pending.len() as u64 != base + length
            {
                return Err("Invalid final transfer segment".into());
            }
            put(&self.pending)?;
            offset += self.pending.len() as u64;
        }
        Ok(offset - base)
    }

    pub(super) fn append(&mut self, start: u64, bytes: &[u8]) -> Result<()> {
        if self.stamp.is_none() {
            return Ok(());
        }
        let offset = self.saved + self.pending.len() as u64;
        if start > offset || start + bytes.len() as u64 > self.record.item.total {
            return Err("Invalid transfer write position".into());
        }
        // A server may ignore Range and return the full representation.
        // Keep the old prefix until a validated full restart has caught up.
        let mut rest = bytes.get((offset - start) as usize..).unwrap_or_default();
        while !rest.is_empty() {
            let n = rest.len().min(PIECE - self.pending.len());
            self.pending.extend_from_slice(&rest[..n]);
            rest = &rest[n..];
            if self.pending.len() == PIECE {
                self.flush()?;
            }
        }
        Ok(())
    }

    pub(super) fn flush(&mut self) -> Result<()> {
        if self.pending.is_empty() || self.lease.is_none() {
            return Ok(());
        }
        if self.parts.len() >= MAX_PARTS {
            return Err("Too many pauses for one saved transfer".into());
        }
        let stamp = self.stamp.ok_or("Missing provider validator")?;
        let mut frame = Vec::with_capacity(HEADER + self.pending.len());
        frame.extend_from_slice(MAGIC);
        frame.extend_from_slice(&self.saved.to_le_bytes());
        frame.extend_from_slice(&stamp);
        frame.extend_from_slice(&self.pending);
        let mut hash = Sha256::new();
        hash.update(&self.record.item.key);
        hash.update(&frame);
        let hash = format!("{:x}", hash.finalize());
        let path = self
            .dir
            .join(format!("part-{:016x}-{hash}.mwpart", self.saved));
        write_new(&path, &frame)?;
        let length = self.pending.len() as u64;
        self.parts.push(Part {
            path,
            start: self.saved,
            length,
            hash,
            updated_at: now(),
        });
        self.saved += length;
        self.pending.clear();
        Ok(())
    }

    pub(super) fn discard(&mut self) -> Result<()> {
        remove_owned(
            &self.dir,
            &self.record,
            self.lease.take().ok_or("Missing transfer lease")?,
        )
    }
}

fn remove_owned(dir: &Path, record: &Record, lease: File) -> Result<()> {
    if Record::read(dir, &record.item.key)? != *record {
        return Err("Transfer manifest changed while active".into());
    }
    // Check ownership and integrity first, then retire the tail first. Even
    // an interrupted discard leaves a valid contiguous prefix to inspect.
    let parts = parts(dir, record.item.total)?;
    for part in &parts {
        part.read(&record.item.key, None)?;
    }
    // Hold only the job lease while hashing potentially large segments.
    let _guard = root_lock(dir.parent().ok_or("Missing checkpoint root")?, false)?
        .ok_or("Missing checkpoint root")?;
    if Record::read(dir, &record.item.key)? != *record {
        return Err("Transfer manifest changed while active".into());
    }
    for part in parts.iter().rev() {
        fs::remove_file(&part.path).map_err(io_error)?;
    }
    drop(lease);
    if private_file(&dir.join(LEASE), false)?
        .metadata()
        .map_err(io_error)?
        .len()
        != 0
    {
        return Err("Changed transfer lock".into());
    }
    fs::remove_file(dir.join(LEASE)).map_err(io_error)?;
    fs::remove_file(dir.join(MANIFEST)).map_err(io_error)?;
    match fs::remove_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => Ok(()),
        Err(e) => Err(io_error(e)),
    }
}

/// Discard one recognized, inactive checkpoint. Never recursively removes a
/// directory or follows a path supplied by a checkpoint.
pub fn discard_checkpoint(root: &Path, key: &str) -> Result<bool> {
    if !valid_digest(key) {
        return Err("Invalid transfer checkpoint key".into());
    }
    let Some(_guard) = root_lock(root, false)? else {
        return Ok(false);
    };
    let dir = root.join(format!("mw-{key}"));
    if !dir.try_exists().map_err(io_error)? {
        return Ok(false);
    }
    let record = Record::read(&dir, key)?;
    let lease = lock_file(&dir.join(LEASE), true)?;
    drop(_guard);
    remove_owned(&dir, &record, lease)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(size: u64) -> (tempfile::TempDir, RemoteAsset, Variant) {
        let target = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target");
        let temp = tempfile::tempdir_in(target).unwrap();
        let item = RemoteAsset {
            source: "ambientcg".into(),
            id: "Wood099".into(),
            name: "Wood 099".into(),
            creator: "artist".into(),
            license: "CC0-1.0".into(),
            url: "https://ambientcg.com/a/Wood099".into(),
            ..Default::default()
        };
        let file = Variant {
            id: "1K-JPG".into(),
            bytes: Some(size),
            url: "https://ambientcg.com/get?file=test".into(),
            ..Default::default()
        };
        (temp, item, file)
    }

    fn start(root: &Path, item: &RemoteAsset, file: &Variant) -> Session {
        let mut job = Session::open(root, item, file).unwrap();
        assert_eq!(
            job.restore(0, file.bytes.unwrap(), Some([9; 32]), |_| unreachable!())
                .unwrap(),
            0
        );
        job
    }

    #[test]
    fn recovers_only_contiguous_matches_across_file_boundaries() {
        let (root, item, file) = case(12);
        let mut job = start(root.path(), &item, &file);
        job.append(0, b"12345").unwrap();
        job.flush().unwrap();
        job.restore(5, 7, Some([8; 32]), |_| unreachable!())
            .unwrap();
        job.append(5, b"6789").unwrap();
        job.flush().unwrap();
        assert_eq!(job.saved, 9);
        let text = fs::read_to_string(job.dir.join(MANIFEST)).unwrap();
        assert!(!text.contains("https://") && !text.contains("file=test"));
        let key = job.record.item.key.clone();
        assert_eq!(key, checkpoint_id("ambient-cg", "Wood099", "1K-JPG"));
        assert!(Session::open(root.path(), &item, &file).is_err());
        assert!(discard_checkpoint(root.path(), &key).is_err());
        drop(job);
        let mut changed = file.clone();
        changed.url.push('x');
        assert!(Session::open(root.path(), &item, &changed).is_err());
        let mut changed = item.clone();
        changed.creator = "another creator".into();
        assert!(Session::open(root.path(), &changed, &file).is_err());
        let mut job = Session::open(root.path(), &item, &file).unwrap();
        assert!(job.restore(0, 5, None, |_| unreachable!()).is_err());
        assert!(
            job.restore(0, 5, Some([0; 32]), |_| unreachable!())
                .is_err()
        );
        assert!(
            job.restore(0, 4, Some([9; 32]), |_| unreachable!())
                .is_err()
        );
        let mut result = vec![];
        for (base, len, validator, expected) in [(0, 5, 9, 5), (5, 7, 8, 4)] {
            assert_eq!(
                job.restore(base, len, Some([validator; 32]), |b| {
                    result.extend_from_slice(b);
                    Ok(())
                })
                .unwrap(),
                expected
            );
        }
        assert_eq!(result, b"123456789");
        // A safe full-body 200 restart must not duplicate the earlier bytes.
        job.append(5, b"6789abc").unwrap();
        job.flush().unwrap();
        assert_eq!(job.saved, 12);
        assert!(job.append(12, b"d").is_err());
        assert_eq!(checkpoints(root.path()).unwrap()[0].bytes, 12);
        job.discard().unwrap();
        assert!(checkpoints(root.path()).unwrap().is_empty());
        assert!(!discard_checkpoint(root.path(), &key).unwrap());
    }

    #[test]
    fn automatic_segments_survive_abrupt_handle_drop() {
        let (root, item, file) = case((PIECE * 2) as u64);
        let mut job = start(root.path(), &item, &file);
        let prefix = vec![5; PIECE + 5];
        job.append(0, &prefix).unwrap();
        drop(job);
        assert_eq!(checkpoints(root.path()).unwrap()[0].bytes, PIECE as u64);
        let mut job = Session::open(root.path(), &item, &file).unwrap();
        let restored = job
            .restore(0, file.total_bytes().unwrap(), Some([9; 32]), |bytes| {
                assert_eq!(bytes, &prefix[..PIECE]);
                Ok(())
            })
            .unwrap();
        assert_eq!(restored, PIECE as u64);
    }

    #[test]
    fn refuses_corruption_hardlinks_and_path_overlap() {
        let (root, item, file) = case(10);
        let mut job = start(root.path(), &item, &file);
        job.append(0, b"123").unwrap();
        job.flush().unwrap();
        let key = job.record.item.key.clone();
        let path = job.parts[0].path.clone();
        let marker = job.dir.join("unrelated");
        let shared = root.path().join("alias");
        fs::write(&marker, b"user material").unwrap();
        let good = fs::read(&path).unwrap();
        drop(job);
        fs::hard_link(&path, &shared).unwrap();
        assert!(Session::open(root.path(), &item, &file).is_err());
        assert!(discard_checkpoint(root.path(), &key).is_err());
        assert_eq!(fs::read(&shared).unwrap(), good);
        fs::remove_file(&shared).unwrap();
        let mut bad = good.clone();
        bad[HEADER] ^= 1;
        fs::write(&path, &bad).unwrap();
        let mut job = Session::open(root.path(), &item, &file).unwrap();
        assert!(
            job.restore(0, 10, Some([9; 32]), |_| unreachable!())
                .is_err()
        );
        drop(job);
        assert!(discard_checkpoint(root.path(), &key).is_err());
        assert_eq!(fs::read(&path).unwrap(), bad);
        assert!(discard_checkpoint(root.path(), "../user-file").is_err());
        fs::write(&path, &good).unwrap();
        assert!(discard_checkpoint(root.path(), &key).unwrap());
        assert_eq!(fs::read(&marker).unwrap(), b"user material");
        assert!(checkpoints(root.path()).unwrap().is_empty());
        assert!(Session::open(root.path(), &item, &file).is_err());
    }

    #[test]
    fn root_cap_counts_planned_bytes_and_never_evicts() {
        let (root, item, file) = case(CHECKPOINT_CAP_BYTES);
        let mut job = start(root.path(), &item, &file);
        job.append(0, b"first").unwrap();
        job.flush().unwrap();
        drop(job);
        let mut other = file.clone();
        other.id = "2K-JPG".into();
        other.bytes = Some(1);
        let error = Session::open(root.path(), &item, &other).err().unwrap();
        assert!(error.contains("4 GiB"));
        let saved = checkpoints(root.path()).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].bytes, 5);
        assert_eq!(saved[0].total, CHECKPOINT_CAP_BYTES);
        let subroot = root.path().join("other");
        let _job = start(&subroot, &item, &other);
        assert_eq!(checkpoints(&subroot).unwrap().len(), 1);
        assert!(discard_checkpoint(root.path(), &saved[0].key).unwrap());
        assert!(checkpoints(root.path()).unwrap().is_empty());
    }
}
