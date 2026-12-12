//! Offline reconciliation for saved items, named collections and followed creators.
//! Only an explicit user decision accepts remote removal. No provider is contacted here.
use crate::{
    bad,
    disk::{self, checksum, safe_text},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};
use url::{Host, Url};

const SCHEMA: &str = "mw-follows/1";
const MAX_BYTES: u64 = 32 << 20;
const MAX_RECORDS: usize = 100_000;
const MAX_COLLECTIONS: usize = 256;

#[derive(
    Default, Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Favorite,
    Collection,
    Creator,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub kind: Kind,
    /// Stable provider identifier. For GitHub a full owner/repository pair is accepted.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub entry: Entry,
    pub saved: bool,
    /// None means the provider state has never been observed.
    pub remote: Option<bool>,
    pub pending: bool,
    pub conflict: bool,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Delta {
    Save(Entry),
    Remove { kind: Kind, id: String },
}
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    KeepLocal,
    AcceptRemote,
    PreserveBoth,
}
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub conflicts: usize,
    pub pending: usize,
    pub total: usize,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub local: Record,
    pub incoming: Entry,
    pub incoming_saved: bool,
    pub from_import: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    record: Record,
    /// Last external positive evidence. This also makes duplicate deliveries idempotent.
    observed: Option<Entry>,
    imported: Option<Record>,
    #[serde(default)]
    preserved: Vec<Entry>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Portable {
    schema: String,
    provider: String,
    partition: String,
    records: Vec<Row>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    data: Portable,
    sha256: String,
}
type Key = (Kind, String);
type Rows = BTreeMap<Key, Row>;

#[derive(Deserialize)]
struct Registry {
    schema_version: u32,
    providers: Vec<Provider>,
}
#[derive(Deserialize)]
struct Provider {
    id: String,
    url: String,
    #[serde(default)]
    audience: String,
}
struct PublicDirectory {
    general: BTreeMap<String, String>,
    excluded: BTreeSet<String>,
}
fn registry() -> io::Result<&'static PublicDirectory> {
    static CATALOG: OnceLock<Option<PublicDirectory>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            let sources: Registry =
                serde_json::from_str(include_str!("../../../spec/asset-source-registry.json"))
                    .ok()?;
            if sources.schema_version != 1 {
                return None;
            }
            let mut general = BTreeMap::new();
            let mut excluded = BTreeSet::new();
            for row in sources.providers {
                let url = Url::parse(&row.url).ok()?;
                let host = url
                    .domain()?
                    .trim_start_matches("www.")
                    .to_ascii_lowercase();
                if matches!(row.audience.as_str(), "" | "general") {
                    general.insert(row.id, host);
                } else {
                    excluded.insert(host);
                }
            }
            Some(PublicDirectory { general, excluded })
        })
        .as_ref()
        .ok_or_else(|| bad("public provider directory unavailable"))
}
fn provider_id(input: &str) -> io::Result<String> {
    let value = input.trim().to_ascii_lowercase();
    let value = match value.as_str() {
        "local" => return Ok(value),
        "github.com" => "github",
        "huggingface.co" | "huggingface" | "hf" => "hugging-face",
        "polyhaven" => "poly-haven",
        "opengameart" => "oga",
        "nexusmods" => "nexus",
        "itch.io" => "itch",
        other => other,
    };
    let catalog = registry()?;
    if catalog.general.contains_key(value) {
        return Ok(value.to_owned());
    }
    if let Some((id, _)) = catalog
        .general
        .iter()
        .find(|(_, host)| host.as_str() == value)
    {
        return Ok(id.clone());
    }
    Err(bad("select a general-audience provider or local saves"))
}
fn domain_matches(host: &str, suffix: &str) -> bool {
    host == suffix
        || host
            .strip_suffix(suffix)
            .is_some_and(|prefix| prefix.ends_with('.'))
}
fn sensitive(text: &str) -> bool {
    let value = text.to_ascii_lowercase();
    // A public repository slug can contain a suffix such as "name-hf_demo".
    if value
        .split(|c: char| c.is_whitespace() || "/:?&=()\"'".contains(c))
        .any(|part| part.starts_with("hf_"))
    {
        return true;
    }
    [
        "ghp_",
        "github_pat_",
        "gho_",
        "ghs_",
        "ghu_",
        "ghr_",
        "bearer ",
        "authorization:",
        "access_token=",
        "sessionid=",
        "x-amz-signature",
        "api_key=",
        "password=",
    ]
    .iter()
    .any(|prefix| value.contains(prefix))
}
fn text(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && safe_text(s) && !sensitive(s)
}
fn clean_url(s: &str, provider: &str) -> io::Result<String> {
    if !text(s, 4096) || s.contains('\\') || s.chars().any(char::is_whitespace) {
        return Err(bad("invalid public URL"));
    }
    let mut url = Url::parse(s).map_err(|_| bad("invalid public URL"))?;
    let Some(Host::Domain(host)) = url.host() else {
        return Err(bad("expected a public website domain"));
    };
    let host = host.trim_end_matches('.').trim_start_matches("www.");
    let directory = registry()?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || !host.contains('.')
        || host
            .split('.')
            .any(|v| v.is_empty() || v.starts_with('-') || v.ends_with('-'))
        || [
            "local",
            "internal",
            "localhost",
            "home",
            "lan",
            "invalid",
            "onion",
        ]
        .iter()
        .any(|s| domain_matches(host, s))
        || directory.excluded.iter().any(|s| domain_matches(host, s))
    {
        return Err(bad(
            "only credential-free public website links are supported",
        ));
    }
    if provider != "local" {
        let known = directory
            .general
            .get(provider)
            .ok_or_else(|| bad("unknown public provider"))?;
        let alias = matches!(
            (provider, host),
            ("blenderkit", "blenderkit.com")
                | ("blender", "blender.org")
                | ("free-sound-effects", "kenney.nl")
                | ("free-sound-effects", "github.com")
                | ("freepik", "freepik.com")
                | ("iconfinder", "iconfinder.com")
        );
        if !alias && !domain_matches(host, known) {
            return Err(bad("public URL does not match the selected provider"));
        }
    }
    let path = url.path().to_ascii_lowercase();
    if path.contains("%2f")
        || path.contains("%5c")
        || path.contains("%00")
        || path.contains("//")
        || path.split('/').any(|part| {
            matches!(
                part,
                "login"
                    | "logout"
                    | "signin"
                    | "settings"
                    | "oauth"
                    | "authorize"
                    | "account"
                    | "sessions"
                    | "checkout"
                    | "download"
                    | "downloads"
                    | "private"
            )
        })
    {
        return Err(bad("select a public item, collection or creator page"));
    }
    // Retain listing identifiers such as ambientCG's ?id=<asset> or Steam's workshop ID.
    // Tracking, signed request parameters and all fragments are omitted.
    let mut fields = Vec::<(String, String)>::new();
    for (name, value) in url.query_pairs() {
        if matches!(
            name.as_ref(),
            "id" | "asset"
                | "asset_id"
                | "item"
                | "item_id"
                | "model"
                | "v"
                | "collection"
                | "author"
                | "creator"
                | "user"
                | "username"
        ) && value.len() <= 256
            && value
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
            && !sensitive(&value)
        {
            fields.push((name.into_owned(), value.into_owned()));
        }
    }
    fields.sort();
    fields.dedup();
    url.set_query(None);
    url.set_fragment(None);
    if !fields.is_empty() {
        url.query_pairs_mut().extend_pairs(fields);
    }
    Ok(url.into())
}

fn identity(s: &str, provider: &str) -> io::Result<String> {
    let s = s.trim();
    if s.to_ascii_lowercase().starts_with("http://")
        || s.to_ascii_lowercase().starts_with("https://")
    {
        return clean_url(s, provider);
    }
    if !text(s, 1024)
        || s.contains(['\\', '?', '#', '@', '=', '%'])
        || s.contains("://")
        || s.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err(bad("use a stable public provider identifier"));
    }
    Ok(s.to_owned())
}

fn key(kind: Kind, id: &str, provider: &str) -> Key {
    (
        kind,
        if provider == "github" {
            id.to_ascii_lowercase()
        } else {
            id.to_owned()
        },
    )
}
fn merge_labels(target: &mut Entry, other: &Entry) -> io::Result<()> {
    merge_observed_labels(target, other, None)
}
/// A prior provider label missing locally was explicitly removed here. A refresh of unrelated
/// fields must preserve that choice. Keep the incoming row intact for source review.
fn merge_observed_labels(
    target: &mut Entry,
    other: &Entry,
    previous: Option<&Entry>,
) -> io::Result<()> {
    for label in &other.collections {
        if !previous.is_some_and(|e| {
            e.collections
                .iter()
                .any(|old| old.eq_ignore_ascii_case(label))
        }) && !target
            .collections
            .iter()
            .any(|t| t.eq_ignore_ascii_case(label))
        {
            target.collections.push(label.clone());
        }
    }
    if target.collections.len() > MAX_COLLECTIONS {
        return Err(bad("too many saved collections on one entry"));
    }
    Ok(())
}
impl Entry {
    /// Validate and clean a provider projection without reading or writing any account data.
    pub fn canonical(mut self, provider: &str) -> io::Result<Self> {
        self.normalize(&provider_id(provider)?)?;
        Ok(self)
    }
    fn normalize(&mut self, provider: &str) -> io::Result<Key> {
        self.id = identity(&self.id, provider)?;
        self.title = self.title.trim().to_owned();
        if self.title.is_empty() {
            self.title = self.id.clone()
        }
        if !text(&self.title, 4096) {
            return Err(bad("invalid saved title"));
        }
        if !self.url.is_empty() {
            self.url = clean_url(self.url.trim(), provider)?;
        }
        if self.collections.len() > MAX_COLLECTIONS {
            return Err(bad("too many collections"));
        }
        let mut labels = BTreeSet::new();
        for label in &mut self.collections {
            *label = label.trim().to_owned();
            if !text(label, 256) {
                return Err(bad("invalid collection label"));
            }
        }
        self.collections
            .retain(|s| labels.insert(s.to_ascii_lowercase()));
        Ok(key(self.kind, &self.id, provider))
    }
}

impl Row {
    fn new(entry: Entry, remote: bool, pending: bool) -> Self {
        let observed = remote.then(|| entry.clone());
        Self {
            record: Record {
                entry,
                saved: true,
                remote: remote.then_some(true),
                pending,
                conflict: false,
                revision: 1,
            },
            observed,
            imported: None,
            preserved: Vec::new(),
        }
    }
    fn bump(&mut self) -> io::Result<()> {
        self.record.revision = self
            .record
            .revision
            .checked_add(1)
            .ok_or_else(|| bad("saved revision overflow"))?;
        Ok(())
    }
    fn review(&self) -> Option<Review> {
        if !self.record.conflict {
            return None;
        }
        let (incoming, incoming_saved, from_import) = if let Some(c) = &self.imported {
            (c.entry.clone(), c.saved, true)
        } else {
            (
                self.observed
                    .clone()
                    .unwrap_or_else(|| self.record.entry.clone()),
                self.record.remote.unwrap_or(false),
                false,
            )
        };
        Some(Review {
            local: self.record.clone(),
            incoming,
            incoming_saved,
            from_import,
        })
    }
    fn keep(&mut self, entry: Entry) -> io::Result<()> {
        if self.record.entry == entry || self.preserved.contains(&entry) {
            return Ok(());
        }
        if self.preserved.len() >= 32 {
            return Err(bad("too many retained alternatives for this entry"));
        }
        self.preserved.push(entry);
        Ok(())
    }
}

/// A file-backed account partition. Only a domain-separated hash of the account label is stored.
/// No handle can enumerate other accounts. The local files use the operating system's permissions.
#[derive(Clone)]
pub struct Store {
    folder: PathBuf,
    provider: String,
    partition: String,
}
impl Store {
    pub fn open(library_root: &Path, provider: &str, account: &str) -> io::Result<Self> {
        let provider = provider_id(provider)?;
        if account.trim().is_empty() || !text(account, 512) {
            return Err(bad("supply an opaque account label"));
        }
        let root = disk::clean_root(library_root)?;
        if root.parent().is_none() {
            return Err(bad("choose a dedicated library folder"));
        }
        let partition = checksum(format!("mw-follows/1\0{provider}\0{account}").as_bytes());
        let folder = disk::guarded_join(&root, ".modworkshop/follows")?;
        disk::ensure_dir(&folder)?;
        Ok(Self {
            folder,
            provider,
            partition,
        })
    }
    fn lock(&self) -> io::Result<File> {
        let path = disk::guarded_join(&self.folder, &format!("{}.lock", self.partition))?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        file.lock()?;
        Ok(file)
    }
    fn path(&self) -> io::Result<PathBuf> {
        disk::guarded_join(&self.folder, &format!("{}.json", self.partition))
    }
    fn encode(&self, rows: &Rows) -> io::Result<Vec<u8>> {
        if rows.len() > MAX_RECORDS {
            return Err(bad("saved account is too large"));
        }
        let data = Portable {
            schema: SCHEMA.to_owned(),
            provider: self.provider.clone(),
            partition: self.partition.clone(),
            records: rows.values().cloned().collect(),
        };
        let sha256 = checksum(&serde_json::to_vec(&data)?);
        let bytes = serde_json::to_vec(&Sealed { data, sha256 })?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(bad("saved account exceeds the metadata budget"));
        }
        Ok(bytes)
    }
    fn read(&self, source: &Path) -> io::Result<Rows> {
        let raw = disk::load(source, MAX_BYTES)?;
        let bundle: Sealed =
            serde_json::from_slice(&raw).map_err(|_| bad("invalid saved records JSON"))?;
        let data = bundle.data;
        if data.schema != SCHEMA
            || data.provider != self.provider
            || data.partition != self.partition
            || data.records.len() > MAX_RECORDS
            || checksum(&serde_json::to_vec(&data)?) != bundle.sha256
        {
            return Err(bad(
                "saved data belongs to another partition or failed validation",
            ));
        }
        let mut rows = Rows::new();
        for mut row in data.records {
            let original = row.clone();
            let id = row.record.entry.normalize(&self.provider)?;
            for e in row
                .observed
                .iter_mut()
                .chain(row.imported.iter_mut().map(|r| &mut r.entry))
                .chain(&mut row.preserved)
            {
                if e.normalize(&self.provider)? != id {
                    return Err(bad("inconsistent saved entry identity"));
                }
            }
            if row.record.revision == 0
                || row != original
                || row.preserved.len() > 32
                || row.record.remote == Some(true) && row.observed.is_none()
                || row.imported.is_some() && !row.record.conflict
                || rows.insert(id, row).is_some()
            {
                return Err(bad("noncanonical or duplicate saved record"));
            }
        }
        Ok(rows)
    }
    fn current(&self) -> io::Result<Rows> {
        let path = self.path()?;
        if path.try_exists()? {
            self.read(&path)
        } else {
            Ok(Rows::new())
        }
    }
    fn change<T>(&self, op: impl FnOnce(&mut Rows) -> io::Result<T>) -> io::Result<T> {
        let _guard = self.lock()?;
        let mut rows = self.current()?;
        let output = op(&mut rows)?;
        disk::save(&self.path()?, &self.encode(&rows)?)?;
        Ok(output)
    }
    /// Includes tombstones so a later remote refresh cannot silently re-add a local removal.
    pub fn list(&self) -> io::Result<Vec<Record>> {
        let _guard = self.lock()?;
        Ok(self
            .current()?
            .into_values()
            .map(|row| row.record)
            .collect())
    }
    pub fn review(&self) -> io::Result<Vec<Review>> {
        let _guard = self.lock()?;
        Ok(self.current()?.values().filter_map(Row::review).collect())
    }
    pub fn alternatives(&self, kind: Kind, id: &str) -> io::Result<Vec<Entry>> {
        let _guard = self.lock()?;
        let k = key(kind, &identity(id, &self.provider)?, &self.provider);
        self.current()?
            .remove(&k)
            .map(|r| r.preserved)
            .ok_or_else(|| bad("unknown saved item"))
    }
    pub fn save(&self, entry: Entry) -> io::Result<Record> {
        self.save_with(entry, false)
    }
    /// Save or restore an item without replacing existing collection labels or a custom title.
    /// Read, merge and commit while holding one partition lock across all application instances.
    pub fn save_merged(&self, entry: Entry) -> io::Result<Record> {
        self.save_with(entry, true)
    }
    fn save_with(&self, mut entry: Entry, merge: bool) -> io::Result<Record> {
        let k = entry.normalize(&self.provider)?;
        self.change(|rows| {
            let row = rows
                .entry(k)
                .or_insert_with(|| Row::new(entry.clone(), false, self.provider != "local"));
            if merge {
                let mut saved = row.record.entry.clone();
                merge_labels(&mut saved, &entry)?;
                if saved.url.is_empty() {
                    saved.url = entry.url
                }
                if saved.title == saved.id && entry.title != entry.id {
                    saved.title = entry.title
                }
                entry = saved;
            }
            if row.record.entry != entry || !row.record.saved {
                row.record.entry = entry;
                row.record.saved = true;
                row.record.pending = self.provider != "local" && row.record.remote != Some(true);
                row.bump()?;
            }
            Ok(row.record.clone())
        })
    }
    /// Compare and update one membership. Editing labels is a local annotation only, including
    /// on a source-managed entry. A stale UI, a tombstone or invalid input leaves the file intact.
    pub fn set_collection(
        &self,
        kind: Kind,
        id: &str,
        revision: u64,
        label: &str,
        member: bool,
    ) -> io::Result<Record> {
        let k = key(kind, &identity(id, &self.provider)?, &self.provider);
        let label = label.trim();
        if !text(label, 256) {
            return Err(bad("invalid collection label"));
        }
        self.change(|rows| {
            let row = rows.get_mut(&k).ok_or_else(|| bad("unknown saved item"))?;
            if row.record.revision != revision {
                return Err(bad(
                    "saved item changed, refresh before editing collections",
                ));
            }
            if !row.record.saved {
                return Err(bad("restore the saved item before editing collections"));
            }
            let labels = &mut row.record.entry.collections;
            let old = labels
                .iter()
                .position(|name| name.eq_ignore_ascii_case(label));
            match (member, old) {
                (true, None) => {
                    if labels.len() >= MAX_COLLECTIONS {
                        return Err(bad("too many saved collections on one entry"));
                    }
                    labels.push(label.to_owned());
                }
                (false, Some(i)) => {
                    labels.remove(i);
                }
                _ => return Ok(row.record.clone()),
            }
            row.bump()?;
            Ok(row.record.clone())
        })
    }
    pub fn unsave(&self, kind: Kind, id: &str) -> io::Result<Record> {
        let k = key(kind, &identity(id, &self.provider)?, &self.provider);
        self.change(|rows| {
            let row = rows.get_mut(&k).ok_or_else(|| bad("unknown saved item"))?;
            if row.record.saved {
                row.record.saved = false;
                row.record.pending = self.provider != "local" && row.record.remote == Some(true);
                row.bump()?;
            }
            Ok(row.record.clone())
        })
    }

    /// Complete account observation. Use delta for partial pages and snapshot_kind for
    /// a single complete category such as repository stars.
    pub fn snapshot(&self, entries: Vec<Entry>) -> io::Result<Report> {
        self.reconcile(entries.into_iter().map(Delta::Save).collect(), true, None)
    }
    pub fn snapshot_kind(&self, kind: Kind, entries: Vec<Entry>) -> io::Result<Report> {
        if entries.iter().any(|item| item.kind != kind) {
            return Err(bad("unexpected entry kind in complete category"));
        }
        self.reconcile(
            entries.into_iter().map(Delta::Save).collect(),
            true,
            Some(kind),
        )
    }
    pub fn delta(&self, changes: Vec<Delta>) -> io::Result<Report> {
        self.reconcile(changes, false, None)
    }
    fn reconcile(
        &self,
        changes: Vec<Delta>,
        complete: bool,
        kind: Option<Kind>,
    ) -> io::Result<Report> {
        if changes.len() > MAX_RECORDS {
            return Err(bad("too many saved entries"));
        }
        let mut incoming = BTreeMap::new();
        let mut budget = MAX_BYTES;
        for change in changes {
            let (k, value) = match change {
                Delta::Save(mut e) => {
                    let k = e.normalize(&self.provider)?;
                    budget = budget
                        .checked_sub(serde_json::to_vec(&e)?.len() as u64)
                        .ok_or_else(|| bad("excessive account metadata"))?;
                    (k, Some(e))
                }
                Delta::Remove { kind, id } => (
                    key(kind, &identity(&id, &self.provider)?, &self.provider),
                    None,
                ),
            };
            if incoming.get(&k).is_some_and(|earlier| earlier != &value) {
                return Err(bad("conflicting duplicate in one remote delivery"));
            }
            incoming.insert(k, value);
        }
        self.change(|rows| {
            if complete {
                for (k, row) in rows.iter() {
                    if row.record.remote == Some(true) && kind.is_none_or(|scope| k.0 == scope) {
                        incoming.entry(k.clone()).or_insert(None);
                    }
                }
            }
            let mut report = Report::default();
            for (k, item) in incoming {
                let Some(row) = rows.get_mut(&k) else {
                    if let Some(entry) = item {
                        rows.insert(k, Row::new(entry, true, false));
                        report.added += 1;
                    } else {
                        report.unchanged += 1;
                    }
                    continue;
                };
                let present = item.is_some();
                let unchanged =
                    row.record.remote == Some(present) && (!present || row.observed == item);
                if unchanged {
                    report.unchanged += 1;
                    continue;
                }
                if row.imported.is_some() {
                    return Err(bad(
                        "review the earlier imported version before refreshing this entry",
                    ));
                }
                let old = row.observed.take();
                let mut conflict = row.record.saved != present;
                if let Some(entry) = item {
                    if !row.record.entry.url.is_empty()
                        && !entry.url.is_empty()
                        && row.record.entry.url != entry.url
                    {
                        conflict = true;
                    } else if row.record.entry.url.is_empty() {
                        row.record.entry.url = entry.url.clone();
                    }
                    if old
                        .as_ref()
                        .is_some_and(|e| e.title == row.record.entry.title)
                    {
                        row.record.entry.title = entry.title.clone();
                    }
                    merge_observed_labels(&mut row.record.entry, &entry, old.as_ref())?;
                    row.observed = Some(entry);
                } else {
                    row.observed = old;
                }
                row.record.remote = Some(present);
                row.record.conflict = conflict;
                if row.record.saved == present {
                    row.record.pending = false;
                }
                row.bump()?;
                report.updated += 1;
            }
            Ok(report.finish(rows))
        })
    }
    pub fn resolve(&self, kind: Kind, id: &str, decision: Decision) -> io::Result<Record> {
        self.resolve_if(kind, id, decision, None)
    }
    /// Guard review dialogs against concurrent provider refreshes.
    pub fn resolve_if(
        &self,
        kind: Kind,
        id: &str,
        decision: Decision,
        expected_revision: Option<u64>,
    ) -> io::Result<Record> {
        let k = key(kind, &identity(id, &self.provider)?, &self.provider);
        self.change(|rows| {
            let row = rows.get_mut(&k).ok_or_else(|| bad("unknown saved item"))?;
            if expected_revision.is_some_and(|n| n != row.record.revision) {
                return Err(bad("saved item changed during review"));
            }
            let review = row.review().ok_or_else(|| bad("no conflict to review"))?;
            match decision {
                Decision::KeepLocal => {
                    row.record.pending =
                        self.provider != "local" && row.record.remote != Some(row.record.saved);
                }
                Decision::AcceptRemote => {
                    let original = std::mem::replace(&mut row.record.entry, review.incoming);
                    row.keep(original)?;
                    row.record.saved = review.incoming_saved;
                    row.record.pending = review.from_import
                        && self.provider != "local"
                        && row.record.remote != Some(row.record.saved);
                }
                Decision::PreserveBoth => {
                    row.keep(review.incoming.clone())?;
                    row.record.saved |= review.incoming_saved;
                    merge_labels(&mut row.record.entry, &review.incoming)?;
                    row.record.pending = false;
                }
            }
            row.record.conflict = false;
            row.imported = None;
            row.bump()?;
            Ok(row.record.clone())
        })
    }
    /// Write a portable, checksummed account document to a fresh user-selected path.
    pub fn export(&self, path: &Path) -> io::Result<()> {
        let path = disk::clean_root(path)?;
        if path.starts_with(&self.folder) {
            return Err(bad("choose a path outside the account folder"));
        }
        let _guard = self.lock()?;
        let data = self.encode(&self.current()?)?;
        disk::ensure_dir(disk::parent(&path)?)?;
        let mut file = tempfile::NamedTempFile::new_in(disk::parent(&path)?)?;
        file.write_all(&data)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(path).map_err(|e| e.error)?;
        Ok(())
    }
    /// Merge a portable document from the same provider and account. Absence is never deletion.
    pub fn import(&self, path: &Path) -> io::Result<Report> {
        let incoming = self.read(path)?;
        self.change(|rows| {
            let mut report = Report::default();
            for (k, other) in incoming {
                let Some(local) = rows.get_mut(&k) else {
                    rows.insert(k, other);
                    report.added += 1;
                    continue;
                };
                if local == &other || local.imported.as_ref() == Some(&other.record) {
                    report.unchanged += 1;
                    continue;
                }
                if local.record.conflict || other.record.conflict {
                    return Err(bad(
                        "resolve the existing review before merging another version",
                    ));
                }
                let before = local.clone();
                for entry in other.preserved {
                    local.keep(entry)?;
                }
                if local.record.entry != other.record.entry
                    || local.record.saved != other.record.saved
                {
                    local.record.conflict = true;
                    local.imported = Some(other.record);
                }
                if *local == before {
                    report.unchanged += 1;
                } else {
                    local.bump()?;
                    report.updated += 1;
                }
            }
            Ok(report.finish(rows))
        })
    }
}
impl Report {
    fn finish(mut self, rows: &Rows) -> Self {
        self.total = rows.len();
        self.conflicts = rows.values().filter(|r| r.record.conflict).count();
        self.pending = rows.values().filter(|r| r.record.pending).count();
        self
    }
}
