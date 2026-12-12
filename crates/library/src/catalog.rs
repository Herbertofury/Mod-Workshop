//! Portable JSON manifests are authoritative. The append index is disposable.
use crate::{Asset, Edit, Library, bad, disk::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::MutexGuard,
};
use tempfile::NamedTempFile;

const MANIFEST_LIMIT: u64 = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct Personal {
    name: String,
    favorite: bool,
    rating: u8,
    notes: String,
    tags: Vec<String>,
    collections: Vec<String>,
    fields: BTreeMap<String, String>,
}
impl Personal {
    pub fn read(a: &Asset) -> Self {
        Self {
            name: a.name.clone(),
            favorite: a.favorite,
            rating: a.rating,
            notes: a.notes.clone(),
            tags: a.tags.clone(),
            collections: a.collections.clone(),
            fields: a.fields.clone(),
        }
    }
    pub fn apply(self, a: &mut Asset) {
        a.name = self.name;
        a.favorite = self.favorite;
        a.rating = self.rating;
        a.notes = self.notes;
        a.tags = self.tags;
        a.collections = self.collections;
        a.fields = self.fields;
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) struct Manifest {
    pub asset: Asset,
    pub undo: Vec<Personal>,
    pub redo: Vec<Personal>,
}
impl Manifest {
    pub fn new(asset: Asset) -> Self {
        Self {
            asset,
            undo: vec![],
            redo: vec![],
        }
    }
    fn validate(&self) -> io::Result<()> {
        self.asset.validate()
    }
    pub fn edit(&mut self, edit: Edit) -> io::Result<()> {
        let previous = Personal::read(&self.asset);
        edit.apply(&mut self.asset)?;
        if previous != Personal::read(&self.asset) {
            self.undo.push(previous);
            self.redo.clear();
        }
        self.asset.revision += 1;
        Ok(())
    }
    pub fn undo(&mut self, redo: bool) -> io::Result<()> {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let old = from
            .pop()
            .ok_or_else(|| bad("no metadata changes to replay"))?;
        to.push(Personal::read(&self.asset));
        old.apply(&mut self.asset);
        self.asset.revision += 1;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Sealed<T> {
    sha256: String,
    payload: T,
}

fn seal<T: Serialize>(payload: &T) -> io::Result<Vec<u8>> {
    let mut v = serde_json::to_value(payload)?;
    v.sort_all_objects();
    let sha256 = checksum(&serde_json::to_vec(&v)?);
    let bytes = serde_json::to_vec_pretty(&Sealed { sha256, payload: v })?;
    if bytes.len() as u64 > MANIFEST_LIMIT {
        return Err(bad("manifest exceeds 64 MiB safety budget"));
    }
    Ok(bytes)
}
fn unseal<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    let sealed: Sealed<serde_json::Value> = serde_json::from_slice(&load(path, MANIFEST_LIMIT)?)?;
    let mut value = sealed.payload;
    value.sort_all_objects();
    if checksum(&serde_json::to_vec(&value)?) != sealed.sha256 {
        return Err(bad("manifest checksum mismatch"));
    }
    Ok(serde_json::from_value(value)?)
}

#[derive(Serialize, Deserialize)]
struct Pending {
    // Journal has no caller-controlled absolute destination.
    next: Manifest,
    before: Option<String>,
    stage: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Head {
    bytes: u64,
    rows: usize,
    records: usize,
    tail: String,
}

#[derive(Debug, Default)]
pub(crate) struct Catalog {
    head: Option<Head>,
    pub items: BTreeMap<String, Asset>,
    paths: HashMap<String, String>,
    pub text: HashMap<String, String>,
}
fn object_key(a: &Asset) -> String {
    if a.dependencies.is_empty() {
        a.sha256.clone()
    } else {
        let data = serde_json::to_vec(&(&a.sha256, &a.source.filename, &a.dependencies))
            .expect("bundle contains only string and numeric fields");
        checksum(&data)
    }
}
impl Catalog {
    pub fn object_path(&self, a: &Asset) -> Option<&str> {
        self.paths.get(&object_key(a)).map(String::as_str)
    }
    fn add(&mut self, a: Asset) {
        if !a.linked {
            self.paths.insert(object_key(&a), a.path.clone());
        }
        self.text.insert(a.id.clone(), crate::search::document(&a));
        self.items.insert(a.id.clone(), a);
    }
    fn load_cache(path: &Path, head: Head) -> io::Result<Self> {
        let mut out = Self::default();
        let input = regular(path)?;
        if input.metadata()?.len() != head.bytes {
            return Err(bad("incomplete search index"));
        }
        let mut reader = BufReader::new(input);
        let mut line = Vec::new();
        let mut rows = 0;
        let mut tail = String::new();
        loop {
            line.clear();
            if (&mut reader)
                .take(MANIFEST_LIMIT + 66)
                .read_until(b'\n', &mut line)?
                == 0
            {
                break;
            }
            if line.len() < 67 || line[64] != b'\t' || line.last() != Some(&b'\n') {
                return Err(bad("malformed search index"));
            }
            let row = &line[65..line.len() - 1];
            tail = checksum(row);
            if line[..64] != *tail.as_bytes() {
                return Err(bad("damaged search index"));
            }
            let asset: Asset = serde_json::from_slice(row)?;
            asset.validate()?;
            out.add(asset);
            rows += 1;
        }
        if head.records != out.items.len() || head.rows != rows || head.tail != tail {
            return Err(bad("stale search index"));
        }
        out.head = Some(head);
        Ok(out)
    }
    fn append(&mut self, meta: &Path, asset: &Asset) -> io::Result<()> {
        let path = meta.join("index.jsonl");
        no_links(&path)?;
        let mut file = OpenOptions::new().append(true).open(&path)?;
        let tail = Self::write_row(&mut file, asset)?;
        let bytes = file.metadata()?.len();
        file.sync_all()?;
        self.add(asset.clone());
        let head = Head {
            bytes,
            rows: self.head.as_ref().map_or(1, |h| h.rows + 1),
            records: self.items.len(),
            tail,
        };
        save(&meta.join("index.head"), &serde_json::to_vec(&head)?)?;
        self.head = Some(head);
        Ok(())
    }
    fn write_row(out: &mut impl Write, a: &Asset) -> io::Result<String> {
        let bytes = serde_json::to_vec(a)?;
        let hash = checksum(&bytes);
        out.write_all(hash.as_bytes())?;
        out.write_all(b"\t")?;
        out.write_all(&bytes)?;
        out.write_all(b"\n")?;
        Ok(hash)
    }
    fn rebuild(&mut self, lib: &Library) -> io::Result<()> {
        let mut data = Self::default();
        let dir = lib.meta.join("records");
        no_links(&dir)?;
        for entry in fs::read_dir(dir)? {
            let p = entry?.path();
            if p.extension().is_none_or(|s| s != "json") {
                continue;
            }
            let key = p
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| bad("unrecognized manifest name"))?;
            let row = lib.read_manifest(key)?.asset;
            if data.items.contains_key(&row.id) {
                return Err(bad("duplicate asset ID"));
            }
            data.add(row);
        }
        let mut tmp = NamedTempFile::new_in(&lib.meta)?;
        let mut writer = BufWriter::new(&mut tmp);
        let mut tail = String::new();
        for asset in data.items.values() {
            tail = Self::write_row(&mut writer, asset)?;
        }
        writer.flush()?;
        drop(writer);
        tmp.as_file().sync_all()?;
        let head = Head {
            records: data.items.len(),
            rows: data.items.len(),
            bytes: tmp.as_file().metadata()?.len(),
            tail,
        };
        let index = lib.meta.join("index.jsonl");
        no_links(&index)?;
        tmp.persist(index).map_err(|e| e.error)?;
        save(&lib.meta.join("index.head"), &serde_json::to_vec(&head)?)?;
        data.head = Some(head);
        *self = data;
        Ok(())
    }
    fn refresh(&mut self, lib: &Library) -> io::Result<()> {
        let head = load(&lib.meta.join("index.head"), 2048)
            .and_then(|b| Ok(serde_json::from_slice::<Head>(&b)?));
        if let Ok(head) = head {
            let index = lib.meta.join("index.jsonl");
            if Some(&head) == self.head.as_ref()
                && fs::symlink_metadata(&index)
                    .is_ok_and(|m| !check_link(&m) && m.len() == head.bytes)
            {
                return Ok(());
            }
            if let Ok(db) = Self::load_cache(&index, head) {
                *self = db;
                return Ok(());
            }
        }
        self.rebuild(lib)
    }
}

pub(crate) struct Locked<'a> {
    pub lib: &'a Library,
    pub data: MutexGuard<'a, Catalog>,
    _file: File,
}

impl Library {
    pub(crate) fn record_path(&self, id: &str) -> io::Result<PathBuf> {
        if !hash_valid(id) {
            return Err(bad("expected a full lowercase SHA-256 asset ID"));
        }
        guarded_join(&self.meta, &format!("records/{id}.json"))
    }
    pub(crate) fn read_manifest(&self, id: &str) -> io::Result<Manifest> {
        let m: Manifest = unseal(&self.record_path(id)?)?;
        m.validate()?;
        if m.asset.id != id {
            return Err(bad("manifest filename and identity disagree"));
        }
        Ok(m)
    }
    pub(crate) fn lock(&self) -> io::Result<Locked<'_>> {
        self.lock_with(false)
    }
    fn lock_with(&self, force: bool) -> io::Result<Locked<'_>> {
        let mut data = self
            .cache
            .lock()
            .map_err(|_| io::Error::other("library lock poisoned, reopen the library"))?;
        let path = guarded_join(&self.meta, "library.lock")?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .truncate(false)
            .create(true)
            .open(path)?;
        file.lock()?;
        let pending = guarded_join(&self.meta, "pending.json")?;
        if pending.try_exists()? {
            let transaction: Pending = unseal(&pending)?;
            self.finish(&transaction)?;
            data.rebuild(self)?;
            fs::remove_file(pending)?;
        } else if force {
            data.rebuild(self)?;
        } else {
            data.refresh(self)?;
        }
        Ok(Locked {
            lib: self,
            data,
            _file: file,
        })
    }

    /// Reconstruct the disposable search and deduplication indexes using only portable JSON.
    pub fn rebuild(&self) -> io::Result<usize> {
        Ok(self.lock_with(true)?.data.items.len())
    }

    fn finish(&self, tx: &Pending) -> io::Result<()> {
        tx.next.validate()?;
        let a = &tx.next.asset;
        let record = self.record_path(&a.id)?;
        let bytes = seal(&tx.next)?;
        if record.try_exists()? {
            let prev = load(&record, MANIFEST_LIMIT)?;
            if prev == bytes {
                return Ok(());
            }
            if tx.before.as_deref() != Some(&checksum(&prev)) {
                return Err(bad("manifest was modified outside this transaction"));
            }
        } else if tx.before.is_some() {
            return Err(bad("manifest disappeared during edit"));
        }
        if let Some(stage) = &tx.stage {
            if !filename(stage) || !stage.starts_with("ingest-") || a.linked {
                return Err(bad("invalid import journal"));
            }
            let src = guarded_join(&self.meta, &format!("stage/{stage}"))?;
            let dest = guarded_join(&self.root, &a.path)?;
            let folder = parent(&dest)?;
            if !dest.try_exists()? {
                if !src.try_exists()? {
                    // Cancelled before publication. No visible file or receipt was committed.
                    return Ok(());
                }
                check_bundle(&guarded_join(&src, &a.source.filename)?, a)?;
                if folder.try_exists()? {
                    return Err(bad("managed folder already exists, refuse overwrite"));
                }
                ensure_dir(parent(folder)?)?;
                fs::rename(src, folder)?;
            }
            check_bundle(&dest, a)?;
        }
        save(&record, &bytes)
    }
}

impl Locked<'_> {
    pub fn commit(&mut self, next: Manifest, stage: Option<&Path>) -> io::Result<Asset> {
        next.validate()?;
        let path = self.lib.record_path(&next.asset.id)?;
        let before = if path.try_exists()? {
            let current = self.lib.read_manifest(&next.asset.id)?;
            if current.asset.revision.checked_add(1) != Some(next.asset.revision) {
                return Err(bad("stale manifest revision"));
            }
            Some(checksum(&load(&path, MANIFEST_LIMIT)?))
        } else {
            if next.asset.revision != 1 {
                return Err(bad("missing base manifest"));
            }
            None
        };
        let stage = stage
            .map(|p| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned)
                    .ok_or_else(|| bad("invalid staging path"))
            })
            .transpose()?;
        let pending = Pending {
            next,
            before,
            stage,
        };
        let file = self.lib.meta.join("pending.json");
        save(&file, &seal(&pending)?)?;
        self.lib.finish(&pending)?;
        let a = pending.next.asset;
        if !path.try_exists()? {
            return Err(bad("import staging file disappeared"));
        }
        if self
            .data
            .head
            .as_ref()
            .is_some_and(|h| h.rows >= h.records * 2 + 64)
        {
            self.data.rebuild(self.lib)?;
        } else {
            self.data.append(&self.lib.meta, &a)?;
        }
        fs::remove_file(file)?;
        Ok(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    /// Simulate hard stops before object publication, after rename and after record commit.
    #[test]
    fn each_journal_boundary_reopens_without_duplicate_or_lost_bytes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target")
            .join("mw-library-tests");
        fs::create_dir_all(&root).unwrap();
        let scratch = tempfile::tempdir_in(root).unwrap();
        let source = scratch.path().join("asset.txt");
        fs::write(&source, b"immutable content").unwrap();
        let baseline = Library::open(scratch.path().join("baseline")).unwrap();
        let original = baseline.import(&source, Source::default()).unwrap();
        let next = baseline.read_manifest(&original.id).unwrap();
        for phase in 0..=3 {
            let root = scratch.path().join(format!("interrupted-{phase}"));
            let lib = Library::open(&root).unwrap();
            let stage = "ingest-fixture";
            let staging = lib.meta.join("stage").join(stage);
            let marker = lib.meta.join("pending.json");
            save(
                &marker,
                &seal(&Pending {
                    next: next.clone(),
                    stage: Some(stage.into()),
                    before: None,
                })
                .unwrap(),
            )
            .unwrap();
            if phase >= 1 {
                fs::create_dir(&staging).unwrap();
                fs::copy(&source, staging.join(&original.source.filename)).unwrap();
            }
            if phase >= 2 {
                let path = lib.path(&original).unwrap();
                let folder = parent(&path).unwrap();
                ensure_dir(parent(folder).unwrap()).unwrap();
                fs::rename(&staging, folder).unwrap();
            }
            if phase >= 3 {
                save(
                    &lib.record_path(&original.id).unwrap(),
                    &seal(&next).unwrap(),
                )
                .unwrap();
            }
            drop(lib);
            let recovered = Library::open(&root).unwrap();
            assert!(!marker.exists());
            assert_eq!(recovered.list().unwrap().len(), usize::from(phase > 0));
            if phase > 0 {
                assert_eq!(recovered.verify(&original.id).unwrap(), original);
                assert_eq!(
                    recovered.import(&source, Source::default()).unwrap(),
                    original
                );
            }
            assert_eq!(fs::read(&source).unwrap(), b"immutable content");
        }
    }

    #[test]
    fn nested_float_metadata_round_trips_exactly() {
        let mut data = serde_json::json!({"coordinates":[0.0000000008850048497000026, -1.6e-38, 15411.75008, 0.9999999999999998, 0.12345678901234567]});
        data.sort_all_objects();
        let encoded = seal(&data).unwrap();
        let recovered: Sealed<serde_json::Value> = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(recovered.payload, data);
    }
}
