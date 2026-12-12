//! Public Hugging Face bookmarks. Only the official CLI handles its own sign-in check.
//! Public reads deliberately use a separate anonymous HTTP client.
use mw_library::follows::{Delta, Entry, Kind, Report, Store};
use reqwest::{
    blocking::Client,
    header::{HeaderMap, LINK},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use url::Url;

const PROVIDER: &str = "hugging-face";
const ENDPOINT: &str = "https://huggingface.co";
const PAGE_BYTES: u64 = 8 << 20;
const TOTAL_BYTES: u64 = 32 << 20;
const MAX_PAGES: usize = 96;
const MAX_RECORDS: usize = 80_000;

#[derive(Debug, Default, Serialize)]
pub struct Status {
    pub installed: bool,
    pub signed_in: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}
#[derive(Debug, Default, Serialize)]
pub struct Sync {
    pub report: Report,
    pub favorites: usize,
    pub collections: usize,
    pub creators: usize,
    pub complete: bool,
    pub notes: Vec<String>,
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with(['.', '-'])
        && !value.ends_with(['.', '-'])
        && !value.contains("..")
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        && !value.to_ascii_lowercase().starts_with("hf_")
}
fn profile(value: &str) -> bool {
    valid_id(value) && !value.contains('.') && value.len() <= 96
}
fn classify(line: &str, success: bool) -> Status {
    let line = line.trim();
    if matches!(
        line.to_ascii_lowercase().trim_end_matches('.'),
        "not logged in" | "not signed in" | "not authenticated"
    ) {
        return Status {
            installed: true,
            signed_in: Some(false),
            profile: None,
        };
    }
    let value = line.strip_prefix("user:").unwrap_or(line).trim();
    if success
        && profile(value)
        && !matches!(
            value.to_ascii_lowercase().as_str(),
            "anonymous" | "unknown" | "error"
        )
    {
        return Status {
            installed: true,
            signed_in: Some(true),
            profile: Some(value.to_owned()),
        };
    }
    Status {
        installed: true,
        ..Default::default()
    }
}

/// Project just the current public account name, if available. Never pass command output,
/// organizations, exception text or environment details to callers.
pub fn status() -> io::Result<Status> {
    let mut command = Command::new("hf");
    command
        .args(["auth", "whoami"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env("NO_COLOR", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("HF_HUB_DISABLE_TELEMETRY", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Status::default()),
        Err(_) => return Err(io::Error::other("Hugging Face client could not start")),
    };
    let start = Instant::now();
    let exit = loop {
        if let Ok(Some(exit)) = child.try_wait() {
            break exit;
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Status {
                installed: true,
                ..Default::default()
            });
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let mut data = [0; 256];
    let n = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("missing client status"))?
        .read(&mut data)?;
    let first = data[..n].split(|&v| v == b'\n').next().unwrap_or_default();
    Ok(classify(
        std::str::from_utf8(first).unwrap_or_default(),
        exit.success(),
    ))
}

#[derive(Clone, Copy)]
enum Route {
    Likes,
    Collections,
    Following,
}
impl Route {
    fn path(self, user: &str) -> String {
        match self {
            Self::Likes => format!("/api/users/{user}/likes"),
            Self::Collections => format!("/api/collections?owner={user}"),
            Self::Following => format!("/api/users/{user}/following"),
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Likes => "Public likes",
            Self::Collections => "Public collections",
            Self::Following => "Public following",
        }
    }
}

/// The anonymous Hub list of likes returns only public repositories. Unexpected
/// private flags or schema changes fail closed. Unused fields are never retained.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Repository {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    private: bool,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Item {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    private: bool,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Row {
    private: bool,
    repo: Option<Repository>,
    #[serde(rename = "type")]
    kind: String,
    user: String,
    fullname: Option<String>,
    slug: String,
    title: String,
    items: Vec<Item>,
}
fn repo_key(kind: &str, id: &str) -> Option<String> {
    let mut parts = id.split('/');
    if !valid_id(parts.next()?)
        || parts.next().is_some_and(|part| !valid_id(part))
        || parts.next().is_some()
    {
        return None;
    }
    matches!(kind, "model" | "dataset" | "space" | "kernel").then(|| format!("{kind}/{id}"))
}
fn project(route: Route, row: Row, user: &str) -> Option<(Entry, Vec<String>)> {
    if row.private {
        return None;
    }
    let mut members = vec![];
    let (kind, id, title, path) = match route {
        Route::Likes => {
            let r = row.repo?;
            if r.private {
                return None;
            }
            let id = repo_key(&r.kind, &r.name)?;
            let p = match r.kind.as_str() {
                "model" => "",
                "dataset" => "datasets/",
                "space" => "spaces/",
                "kernel" => "kernels/",
                _ => return None,
            };
            (Kind::Favorite, id, r.name.clone(), format!("{p}{}", r.name))
        }
        Route::Following => {
            if !profile(&row.user) || !matches!(row.kind.as_str(), "user" | "") {
                return None;
            }
            (
                Kind::Creator,
                row.user.clone(),
                row.fullname.unwrap_or_else(|| row.user.clone()),
                row.user,
            )
        }
        Route::Collections => {
            let (owner, slug) = row.slug.split_once('/')?;
            if !owner.eq_ignore_ascii_case(user) || !valid_id(slug) {
                return None;
            }
            members = row
                .items
                .into_iter()
                .filter(|i| !i.private)
                .filter_map(|i| repo_key(&i.kind, &i.id))
                .collect();
            (
                Kind::Collection,
                row.slug.clone(),
                row.title,
                format!("collections/{}", row.slug),
            )
        }
    };
    Entry {
        kind,
        id,
        title,
        url: format!("{ENDPOINT}/{path}"),
        ..Default::default()
    }
    .canonical(PROVIDER)
    .ok()
    .map(|entry| (entry, members))
}

fn pagination(headers: &HeaderMap, base: &Url) -> io::Result<Option<Url>> {
    let error = || io::Error::other("unexpected public pagination link");
    let mut next = None;
    for raw in headers.get_all(LINK) {
        let text = raw.to_str().map_err(|_| error())?;
        for part in text.split(',') {
            let (uri, attributes) = part.trim().split_once('>').ok_or_else(error)?;
            if !attributes
                .split(';')
                .any(|s| matches!(s.trim(), "rel=\"next\"" | "rel=next"))
            {
                continue;
            }
            if next.is_some() {
                return Err(error());
            }
            let raw = uri.strip_prefix('<').ok_or_else(error)?;
            if raw.len() > 4096 {
                return Err(error());
            }
            let url = base.join(raw).map_err(|_| error())?;
            if url.origin() != base.origin()
                || url.path() != base.path()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.fragment().is_some()
            {
                return Err(error());
            }
            let mut cursor = false;
            let mut owner = None;
            for (key, value) in url.query_pairs() {
                match key.as_ref() {
                    "cursor" if !cursor && !value.is_empty() && value.len() <= 3072 => {
                        cursor = true
                    }
                    "owner" if owner.is_none() => owner = Some(value.into_owned()),
                    _ => return Err(error()),
                }
            }
            let expected = base
                .query_pairs()
                .find(|(k, _)| k == "owner")
                .map(|(_, v)| v.into_owned());
            if !cursor || owner != expected {
                return Err(error());
            }
            next = Some(url);
        }
    }
    Ok(next)
}

#[derive(Default)]
struct Delivery {
    entries: BTreeMap<(Kind, String), Entry>,
    labels: BTreeMap<String, BTreeSet<String>>,
    notes: Vec<String>,
    pages: usize,
    bytes: u64,
}
impl Delivery {
    fn add(&mut self, route: Route, rows: Vec<Row>, user: &str) -> io::Result<()> {
        let mut excluded = false;
        for row in rows {
            if self.entries.len() >= MAX_RECORDS {
                return Err(io::Error::other("public item budget reached"));
            }
            let Some((item, members)) = project(route, row, user) else {
                excluded = true;
                continue;
            };
            if item.title.len() <= 256 {
                for id in members {
                    if self.labels.len() >= MAX_RECORDS {
                        return Err(io::Error::other("public membership budget reached"));
                    }
                    let set = self.labels.entry(id).or_default();
                    if set.len() < 256 {
                        set.insert(item.title.clone());
                    } else {
                        excluded = true;
                    }
                }
            } else if !members.is_empty() {
                excluded = true;
            }
            let key = (item.kind, item.id.clone());
            if self.entries.get(&key).is_some_and(|seen| *seen != item) {
                excluded = true;
                continue;
            }
            self.entries.insert(key, item);
        }
        if excluded {
            self.notes.push(format!(
                "{} omitted unsupported or nonpublic entries.",
                route.title()
            ));
        }
        Ok(())
    }
    fn fetch(
        &mut self,
        client: &Client,
        user: &str,
        route: Route,
        start: Instant,
    ) -> io::Result<()> {
        let base = Url::parse(&format!("{ENDPOINT}{}", route.path(user)))
            .map_err(|_| io::Error::other("invalid public endpoint"))?;
        let mut page = Some(base.clone());
        let mut visited = BTreeSet::new();
        while let Some(url) = page {
            if self.pages >= MAX_PAGES
                || self.bytes >= TOTAL_BYTES
                || start.elapsed() > Duration::from_secs(90)
                || !visited.insert(url.as_str().to_owned())
            {
                return Err(io::Error::other("public listing is incomplete"));
            }
            let response = client
                .get(url)
                .header("Accept", "application/json")
                .send()
                .map_err(|_| io::Error::other("public request unavailable"))?;
            if !response.status().is_success() {
                return Err(io::Error::other("public listing unavailable"));
            }
            let next = pagination(response.headers(), &base);
            let max = PAGE_BYTES.min(TOTAL_BYTES - self.bytes);
            let mut bytes = vec![];
            response
                .take(max + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| io::Error::other("incomplete public response"))?;
            if bytes.len() as u64 > max {
                return Err(io::Error::other("public listing exceeds page budget"));
            }
            self.bytes += bytes.len() as u64;
            let rows: Vec<Row> = serde_json::from_slice(&bytes)
                .map_err(|_| io::Error::other("unexpected public response schema"))?;
            self.pages += 1;
            self.add(route, rows, user)?;
            page = next?;
        }
        Ok(())
    }
    fn commit(mut self, store: &Store) -> io::Result<Sync> {
        if self.pages == 0 || self.entries.is_empty() && !self.notes.is_empty() {
            return Err(io::Error::other(
                "No complete public response. Check the Hugging Face profile name and connectivity.",
            ));
        }
        self.notes.sort();
        self.notes.dedup();
        let mut sync = Sync {
            complete: self.notes.is_empty(),
            notes: self.notes,
            ..Default::default()
        };
        let mut rows = Vec::with_capacity(self.entries.len());
        for (_, mut item) in self.entries {
            match item.kind {
                Kind::Favorite => {
                    sync.favorites += 1;
                    if let Some(labels) = self.labels.remove(&item.id) {
                        item.collections = labels.into_iter().collect();
                    }
                }
                Kind::Collection => sync.collections += 1,
                Kind::Creator => sync.creators += 1,
            }
            rows.push(item);
        }
        sync.report = if sync.complete {
            store.snapshot(rows)?
        } else {
            store.delta(rows.into_iter().map(Delta::Save).collect())?
        };
        Ok(sync)
    }
}

/// Resolve a public name once. Use it for both the local partition and the remote request.
pub fn handle(public_profile: &str) -> io::Result<String> {
    let user = if public_profile.trim().is_empty() {
        status()?.profile.ok_or_else(|| {
            io::Error::other(
                "Provide a public Hugging Face profile name or sign in with the official client.",
            )
        })?
    } else {
        public_profile.trim().to_owned()
    };
    if !profile(&user) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Use a public Hugging Face handle, without a URL.",
        ));
    }
    Ok(user)
}
/// Read public likes, the public collections owned by a profile and followed users.
/// A partial response contributes additions only. No social operation is sent to the Hub.
pub fn sync(root: &Path, account: &str, public_profile: &str) -> io::Result<Sync> {
    let user = handle(public_profile)?;
    let store = Store::open(root, PROVIDER, account)?;
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(22))
        .user_agent("ModWorkshop/0.1 public-listings")
        .build()
        .map_err(|_| io::Error::other("public client unavailable"))?;
    let mut incoming = Delivery::default();
    let start = Instant::now();
    for route in [Route::Likes, Route::Collections, Route::Following] {
        if incoming.fetch(&client, &user, route, start).is_err() {
            incoming.notes.push(format!(
                "{} incomplete. Existing local saves were retained.",
                route.title()
            ));
        }
    }
    incoming.commit(&store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample() -> tempfile::TempDir {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target/mw-sdk-tests");
        std::fs::create_dir_all(&path).unwrap();
        tempfile::tempdir_in(path).unwrap()
    }
    fn rows(data: serde_json::Value) -> Vec<Row> {
        serde_json::from_value(data).unwrap()
    }
    #[test]
    fn public_profile_only_and_no_client_diagnostics() {
        assert_eq!(classify("Not logged in", true).signed_in, Some(false));
        assert_eq!(
            classify("user: Studio-Example", true).profile.as_deref(),
            Some("Studio-Example")
        );
        assert_eq!(
            classify("SampleCreator", true).profile.as_deref(),
            Some("SampleCreator")
        );
        for input in [
            "organizations: Example",
            "error: details",
            "hf_example",
            "https://test.invalid",
            "demo\\user",
            "owner/anonymous",
            "test\norgs: x",
        ] {
            let projection = classify(input, true);
            assert!(projection.profile.is_none() && projection.signed_in.is_none());
        }
        assert_eq!(classify("Example", false).signed_in, None);
    }
    #[test]
    fn pagination_preserves_public_endpoint_and_owner() {
        let base = Url::parse("https://huggingface.co/api/collections?owner=Studio").unwrap();
        let page = |s: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(LINK, s.parse().unwrap());
            pagination(&headers, &base)
        };
        let good = page("<?owner=Studio&cursor=abc>; rel=\"next\"")
            .unwrap()
            .unwrap();
        assert_eq!(
            good.as_str(),
            "https://huggingface.co/api/collections?owner=Studio&cursor=abc"
        );
        assert!(
            page("<?owner=Studio&cursor=abc>; rel=\"prev\"")
                .unwrap()
                .is_none()
        );
        for bad in [
            "<https://unrelated.example/api/collections?owner=Studio&cursor=x>; rel=next",
            "</other?owner=Studio&cursor=x>; rel=next",
            "<?owner=Other&cursor=x>; rel=next",
            "<?owner=Studio&cursor=x&another=y>; rel=next",
            "<?cursor=x>; rel=next",
        ] {
            assert!(page(bad).is_err());
        }
    }
    #[test]
    fn public_projection_merges_memberships_and_excludes_hidden_data() {
        let dir = sample();
        let store = Store::open(dir.path(), PROVIDER, "local").unwrap();
        let mut data = Delivery {
            pages: 3,
            ..Default::default()
        };
        data.add(
            Route::Likes,
            rows(json!([
                {"repo":{"name":"Team/Acorn","type":"dataset"}},
                {"repo":{"name":"Team/Acorn","type":"model"}},
                {"repo":{"name":"Team/Hidden","type":"model","private":true}},
                {"repo":{"name":"Team/Bad?query","type":"model"}}
            ])),
            "Studio",
        )
        .unwrap();
        data.add(Route::Collections,rows(json!([
            {"slug":"Studio/trees-abc","title":"Tree pack","private":false,
             "items":[{"type":"dataset","id":"Team/Acorn"},{"type":"model","id":"Team/Acorn","private":true}]},
            {"slug":"Studio/nope","private":true},
            {"slug":"Other/trees-abc","title":"Not this owner","private":false}
        ])),"Studio").unwrap();
        data.add(Route::Following,rows(json!([
            {"user":"Maker","fullname":"Example Studio","type":"user","_id":"unrelated","email":"omitted"},
            {"user":"Another","private":true}
        ])),"Studio").unwrap();
        let synced = data.commit(&store).unwrap();
        assert!(!synced.complete);
        assert_eq!(
            (synced.favorites, synced.collections, synced.creators),
            (2, 1, 1)
        );
        let saved = store.list().unwrap();
        assert_eq!(saved[0].entry.collections, ["Tree pack"]);
        assert_eq!(
            saved[0].entry.url,
            "https://huggingface.co/datasets/Team/Acorn"
        );
        assert!(saved[1].entry.collections.is_empty());
        assert_eq!(saved.last().unwrap().entry.title, "Example Studio");
        let copy = dir.path().join("profile.json");
        store.export(&copy).unwrap();
        let raw = std::fs::read_to_string(copy).unwrap();
        for term in [
            "unrelated",
            "omitted",
            "Another",
            "Hidden",
            "Other/trees",
            "nope",
            "Bad?query",
        ] {
            assert!(!raw.contains(term));
        }
        let mut partial = Delivery {
            pages: 1,
            notes: vec!["Other pages unavailable".into()],
            ..Default::default()
        };
        partial
            .add(
                Route::Likes,
                rows(json!([{"repo":{"name":"Team/Acorn","type":"dataset"}}])),
                "Studio",
            )
            .unwrap();
        assert_eq!(partial.commit(&store).unwrap().report.conflicts, 0);
        assert_eq!(store.list().unwrap().len(), 4);
        assert!(Delivery::default().commit(&store).is_err());
        assert_eq!(store.list().unwrap().len(), 4);
    }
    #[test]
    #[ignore = "explicit public Hugging Face example using the documented profile and no credentials"]
    fn public_example() {
        let dir = sample();
        let result = sync(dir.path(), "example-only", "julien-c").unwrap();
        eprintln!(
            "Anonymous read: {} likes, {} collections, {} followed creators, complete: {}, notes: {:?}",
            result.favorites, result.collections, result.creators, result.complete, result.notes
        );
        assert!(result.favorites > 0 && result.collections > 0 && result.creators > 0);
        let saved = Store::open(dir.path(), PROVIDER, "example-only")
            .unwrap()
            .list()
            .unwrap();
        assert_eq!(
            result.favorites + result.collections + result.creators,
            saved.len()
        );
        assert!(
            saved
                .iter()
                .all(|row| row.entry.url.starts_with("https://huggingface.co/")
                    && row.saved
                    && row.remote == Some(true))
        );
    }
}
