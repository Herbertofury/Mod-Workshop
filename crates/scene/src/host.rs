//! Foreground-only preview of a reviewed package. No directory walking, writable routes,
//! global headers, external requests or access to arbitrary files while listening.
use super::Scene;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};

const RUNTIME_FILES: [&str; 14] = [
    "index.html",
    "style.css",
    "game.mjs",
    "adapter.mjs",
    "creator.mjs",
    "preview.mjs",
    "mw_scene.js",
    "mw_scene_bg.wasm",
    "pixi.min.mjs",
    "pixijs-3d.min.mjs",
    "pixijs-3d-webgl.min.mjs",
    "pixijs-3d-webgpu.min.mjs",
    "pixijs-3d-meshopt.min.mjs",
    "THIRD-PARTY.txt",
];
const STUDIO_FILES: [&str; 2] = ["media.mjs", "studio.mjs"];
const MAX_FILE: u64 = 128 << 20;
const MAX_PACKAGE: u64 = 384 << 20;
const MAX_FILES: usize = 8192;
const MAX_JSON: u64 = 8 << 20;
const INTA_REVISION: &str = "70764a94756cc4de564e493c8ba46c4b5fe03ed1";
const INTA_RECEIPT: &str = "20958b32eb1b0e4e2392c8adb7af7287ddd22f707db93a4f4320bfd340f0875c";
const INTA_PREFIX: &str = "flagship/free-roam/";
fn bad(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn name_valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 2048
        && !name.contains(['\\', ':', '?', '#', '\0'])
        && !name.chars().any(char::is_control)
        && name.split('/').all(|s| {
            !s.is_empty()
                && s.len() <= 255
                && !s.ends_with(['.', ' '])
                && !matches!(
                    s.split('.')
                        .next()
                        .unwrap_or_default()
                        .to_ascii_uppercase()
                        .as_str(),
                    "CON"
                        | "PRN"
                        | "AUX"
                        | "NUL"
                        | "COM1"
                        | "COM2"
                        | "COM3"
                        | "COM4"
                        | "COM5"
                        | "COM6"
                        | "COM7"
                        | "COM8"
                        | "COM9"
                        | "LPT1"
                        | "LPT2"
                        | "LPT3"
                        | "LPT4"
                        | "LPT5"
                        | "LPT6"
                        | "LPT7"
                        | "LPT8"
                        | "LPT9"
                )
        })
}
fn direct(path: &Path) -> io::Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(bad("preview inputs must not use reparse points"));
        }
    }
    if m.is_symlink() {
        return Err(bad("preview inputs must not use symbolic links"));
    }
    Ok(m)
}

struct Root(PathBuf);
impl Root {
    fn open(path: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        for ancestor in path.ancestors() {
            if !direct(ancestor)?.is_dir() {
                return Err(bad("expected a regular package folder"));
            }
        }
        Ok(Self(path.canonicalize()?))
    }
    fn read(&self, name: &str, limit: u64) -> io::Result<Vec<u8>> {
        if !name_valid(name) {
            return Err(bad("unrecognized package path"));
        }
        let mut path = self.0.clone();
        for part in name.split('/') {
            path.push(part);
            direct(&path)?;
        }
        let info = direct(&path)?;
        if !info.is_file() || info.len() > limit || !path.canonicalize()?.starts_with(&self.0) {
            return Err(bad(format!("missing, redirected or oversized file {name}")));
        }
        let mut data = Vec::with_capacity(info.len() as usize);
        File::open(&path)?.take(limit + 1).read_to_end(&mut data)?;
        if data.len() as u64 != info.len() {
            return Err(bad("file changed during preview preparation"));
        }
        Ok(data)
    }
}

#[derive(Deserialize)]
struct Runtime {
    schema: String,
    files: BTreeMap<String, String>,
}
#[derive(Deserialize)]
struct Project {
    schema: u32,
    mode: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    id: String,
    filename: String,
    path: String,
    sha256: String,
    bytes: u64,
    dependencies: Vec<Member>,
}
#[derive(Deserialize)]
struct Member {
    path: String,
    sha256: String,
    bytes: u64,
}
#[derive(Deserialize)]
struct GameManifest {
    schema: u32,
    revision: String,
    entry: String,
    files: Vec<Member>,
}

/// An immutable set of verified bytes. The optional runtime digest can be pinned by a distributor.
pub struct Snapshot {
    files: BTreeMap<String, Vec<u8>>,
    seen: BTreeSet<String>,
    size: u64,
    entry: &'static str,
}
impl Snapshot {
    fn put(&mut self, name: &str, bytes: Vec<u8>) -> io::Result<()> {
        let n = bytes.len() as u64;
        if !name_valid(name)
            || self.files.len() >= MAX_FILES
            || n > MAX_FILE
            || n > MAX_PACKAGE - self.size
            || !self.seen.insert(name.to_lowercase())
        {
            return Err(bad("duplicate, invalid or over-budget preview input"));
        }
        self.size += n;
        self.files.insert(name.to_owned(), bytes);
        Ok(())
    }
    fn member(
        &mut self,
        root: &Root,
        path: &str,
        prefix: &str,
        digest: &str,
        size: Option<u64>,
    ) -> io::Result<()> {
        let limit = MAX_FILE.min(MAX_PACKAGE - self.size);
        if size.is_some_and(|n| n > limit) {
            return Err(bad("package exceeds preview budget"));
        }
        let bytes = root.read(path, size.unwrap_or(limit))?;
        if size.is_some_and(|n| n != bytes.len() as u64) || hash(&bytes) != digest {
            return Err(bad(format!("package file changed: {path}")));
        }
        self.put(&format!("{prefix}{path}"), bytes)
    }
    /// Read the exact web runtime and verify all build-time digests.
    pub fn runtime(dir: &Path, pin: Option<&str>) -> io::Result<Self> {
        let root = Root::open(dir)?;
        let raw = root.read("runtime.json", 65536)?;
        if pin.is_some_and(|expected| !hash(&raw).eq_ignore_ascii_case(expected.trim())) {
            return Err(bad("web runtime differs from this installation"));
        }
        let manifest: Runtime = serde_json::from_slice(&raw)?;
        let extra: &[&str] = match manifest.schema.as_str() {
            "mw-scene-web/1" => &[],
            "mw-scene-web/2" => &STUDIO_FILES,
            _ => return Err(bad("unexpected web runtime version")),
        };
        if manifest.files.len() != RUNTIME_FILES.len() + extra.len() {
            return Err(bad("unexpected web runtime version or file list"));
        }
        let mut site = Self {
            files: BTreeMap::new(),
            seen: BTreeSet::new(),
            size: 0,
            entry: "index.html",
        };
        site.put("runtime.json", raw)?;
        for name in RUNTIME_FILES.into_iter().chain(extra.iter().copied()) {
            let digest = manifest
                .files
                .get(name)
                .ok_or_else(|| bad("missing runtime member"))?;
            site.member(&root, name, "", digest, None)?;
        }
        Ok(site)
    }
    /// Read one web package, checking project membership and dependencies against the authored map.
    pub fn open(dir: &Path, pin: Option<&str>) -> io::Result<Self> {
        let mut site = Self::runtime(dir, pin)?;
        let root = Root::open(dir)?;
        let map = root.read("scene.json", MAX_JSON)?;
        let scene =
            Scene::from_json(std::str::from_utf8(&map).map_err(|_| bad("invalid map encoding"))?)
                .map_err(bad)?;
        let mut pins: BTreeMap<_, _> = scene
            .nodes
            .iter()
            .filter_map(|n| n.asset_id.as_deref().zip(n.sha256.as_deref()))
            .collect();
        let assets = root.read("assets.json", MAX_JSON)?;
        let manifest: Project = serde_json::from_slice(&assets)?;
        if manifest.schema != 1 || manifest.mode != "package" || manifest.assets.len() != pins.len()
        {
            return Err(bad("select a complete packaged map with matching assets"));
        }
        site.put("scene.json", map)?;
        site.put("assets.json", assets)?;
        site.put("CREDITS.txt", root.read("CREDITS.txt", MAX_JSON)?)?;
        for a in manifest.assets {
            let folder = format!("assets/{}/", a.id);
            if pins.remove(a.id.as_str()) != Some(a.sha256.as_str())
                || a.filename.contains('/')
                || a.path != format!("{folder}{}", a.filename)
            {
                return Err(bad("asset differs from the authored map"));
            }
            site.member(&root, &a.path, "", &a.sha256, Some(a.bytes))?;
            for dep in a.dependencies {
                site.member(
                    &root,
                    &format!("{folder}{}", dep.path),
                    "",
                    &dep.sha256,
                    Some(dep.bytes),
                )?;
            }
        }
        Ok(site)
    }
    /// Enable Free Roam as the host game for this local session. It is never packed into an export.
    pub fn with_free_roam(mut self, dir: &Path) -> io::Result<Self> {
        let root = Root::open(dir)?;
        let raw = root.read("manifest.json", MAX_JSON)?;
        if hash(&raw) != INTA_RECEIPT {
            return Err(bad("unqualified Free Roam runtime manifest"));
        }
        let manifest: GameManifest = serde_json::from_slice(&raw)?;
        if manifest.schema != 1
            || manifest.entry != "index.html"
            || manifest.revision != INTA_REVISION
        {
            return Err(bad("unexpected Free Roam revision"));
        }
        for row in manifest.files {
            self.member(&root, &row.path, INTA_PREFIX, &row.sha256, Some(row.bytes))?;
        }
        let original = self
            .files
            .get(&format!("{INTA_PREFIX}index.html"))
            .ok_or_else(|| bad("missing game entry"))?;
        let html = std::str::from_utf8(original).map_err(|_| bad("invalid game entry"))?;
        if !html.contains("</head>") {
            return Err(bad("missing game page header"));
        }
        let embedded = html.replacen(
            "</head>",
            "<script type=\"module\" src=\"/_mw/game-bridge.mjs\"></script></head>",
            1,
        );
        self.put(
            &format!("{INTA_PREFIX}workshop.html"),
            embedded.into_bytes(),
        )?;
        for (name, data) in [
            (
                "_mw/game-bridge.mjs",
                include_str!("../embed/game-bridge.mjs"),
            ),
            ("_mw/embedded.mjs", include_str!("../embed/embedded.mjs")),
            ("_mw/models.mjs", include_str!("../embed/models.mjs")),
            ("_mw/embedded.css", include_str!("../embed/embedded.css")),
            ("_mw/embedded.html", include_str!("../embed/embedded.html")),
        ] {
            self.put(name, data.as_bytes().to_vec())?;
        }
        self.entry = "_mw/embedded.html";
        Ok(self)
    }
    pub fn total_bytes(&self) -> u64 {
        self.size
    }
    pub fn file_count(&self) -> usize {
        self.files.len()
    }
    /// Enumerate only the standalone Workshop runtime. Excludes game files and local overlays.
    pub fn runtime_files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .filter(|(k, _)| {
                k.as_str() == "runtime.json"
                    || RUNTIME_FILES.contains(&k.as_str())
                    || STUDIO_FILES.contains(&k.as_str())
            })
            .map(|(k, v)| (k.as_str(), v.as_slice()))
    }
    /// Bind IPv4 loopback only. Passing zero selects an available ephemeral port.
    pub fn bind(self, port: u16) -> io::Result<Preview> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let host = listener.local_addr()?.to_string();
        Ok(Preview {
            listener,
            host,
            site: self,
        })
    }
}

pub struct Preview {
    listener: TcpListener,
    host: String,
    site: Snapshot,
}

fn path_for(url: &str, entry: &str) -> Option<String> {
    let raw = url.split('?').next()?.strip_prefix('/')?;
    if raw.is_empty() {
        return Some(entry.to_owned());
    }
    let mut decoded = Vec::with_capacity(raw.len());
    let mut bytes = raw.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            let byte = (high * 16 + low) as u8;
            if byte == b'/' {
                return None;
            }
            decoded.push(byte)
        } else {
            decoded.push(b)
        }
    }
    let name = String::from_utf8(decoded).ok()?;
    name_valid(&name).then_some(name)
}
fn mime(name: &str) -> &'static str {
    let asset = name.starts_with("assets/");
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" if !asset => "text/html; charset=utf-8",
        "js" | "mjs" if !asset => "text/javascript; charset=utf-8",
        "css" if !asset => "text/css; charset=utf-8",
        "wasm" if !asset => "application/wasm",
        "svg" if !asset => "image/svg+xml",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "png" | "apng" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "ktx" => "image/ktx",
        "ogg" | "opus" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
impl Preview {
    pub fn url(&self) -> String {
        format!("http://{}/", self.host)
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.site
    }
    fn route(&self, request: &str) -> Option<(bool, String)> {
        let mut lines = request.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let head = match first.next()? {
            "GET" => false,
            "HEAD" => true,
            _ => return None,
        };
        let name = path_for(first.next()?, self.site.entry)?;
        if first.next()? != "HTTP/1.1" || first.next().is_some() {
            return None;
        }
        let mut seen = false;
        for line in lines {
            if line.is_empty() {
                break;
            }
            let (key, value) = line.split_once(':')?;
            if key.eq_ignore_ascii_case("host") {
                if seen || value.trim() != self.host {
                    return None;
                }
                seen = true;
            }
            if key.eq_ignore_ascii_case("origin") && value.trim() != format!("http://{}", self.host)
            {
                return None;
            }
            if key.eq_ignore_ascii_case("sec-fetch-site") && value.trim() == "cross-site" {
                return None;
            }
        }
        (seen && self.site.files.contains_key(&name)).then_some((head, name))
    }
    fn respond(&self, mut stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(4)))?;
        stream.set_write_timeout(Some(Duration::from_secs(15)))?;
        let mut request = [0u8; 16 * 1024];
        let mut used = 0;
        let start = std::time::Instant::now();
        while used < request.len() && start.elapsed() < Duration::from_secs(6) {
            let n = stream.read(&mut request[used..])?;
            if n == 0 {
                return Ok(());
            }
            used += n;
            if request[..used].windows(4).any(|part| part == b"\r\n\r\n") {
                break;
            }
        }
        let route = std::str::from_utf8(&request[..used])
            .ok()
            .and_then(|s| s.split_once("\r\n\r\n"))
            .and_then(|(h, _)| self.route(h));
        let Some((head, name)) = route else {
            return stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        };
        let data = &self.site.files[&name];
        write!(
            stream,
            concat!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n",
                "X-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\n",
                "Content-Security-Policy: default-src 'self' blob: data:; script-src 'self' 'unsafe-inline' 'unsafe-eval' blob:; ",
                "style-src 'self' 'unsafe-inline'; frame-src 'self'; frame-ancestors 'self'; base-uri 'none'; object-src 'none'; form-action 'self'\r\n",
                "Referrer-Policy: no-referrer\r\nConnection: close\r\n\r\n"
            ),
            mime(&name),
            data.len()
        )?;
        if !head {
            stream.write_all(data)?;
        }
        Ok(())
    }
    /// Verify the loopback transport with a real HTTP request, then release the socket.
    pub fn check(self) -> io::Result<()> {
        let mut client = TcpStream::connect(self.listener.local_addr()?)?;
        client.set_read_timeout(Some(Duration::from_secs(5)))?;
        write!(client, "HEAD / HTTP/1.1\r\nHost: {}\r\n\r\n", self.host)?;
        self.respond(self.listener.accept()?.0)?;
        let mut header = String::new();
        client.take(16 << 10).read_to_string(&mut header)?;
        if header.starts_with("HTTP/1.1 200 OK\r\nContent-Type: text/html") {
            Ok(())
        } else {
            Err(bad("loopback preview check failed"))
        }
    }
    /// Serve only this snapshot. All workers end with the foreground process.
    pub fn run(self) -> io::Result<()> {
        std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| -> io::Result<()> {
                        for request in self.listener.incoming() {
                            let connection = request?;
                            // Preconnects, interrupted media playback and closed tabs are normal.
                            let _ = self.respond(connection);
                        }
                        Ok(())
                    })
                })
                .collect();
            for worker in workers {
                worker
                    .join()
                    .map_err(|_| io::Error::other("preview worker stopped"))??;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn site() -> Snapshot {
        let mut site = Snapshot {
            files: BTreeMap::new(),
            seen: BTreeSet::new(),
            size: 0,
            entry: "index.html",
        };
        site.put("index.html", b"<title>Local</title>".to_vec())
            .unwrap();
        site.put("assets/hello world.png", vec![1, 2]).unwrap();
        site
    }
    #[test]
    fn local_route_checks_and_immutable_snapshot() {
        let mut site = site();
        assert!(site.put("INDEX.HTML", vec![]).is_err());
        assert!(site.put("../external", vec![]).is_err());
        let server = site.bind(0).unwrap();
        let host = &server.host;
        let get = |path: &str| server.route(&format!("GET {path} HTTP/1.1\r\nHost: {host}"));
        assert_eq!(get("/"), Some((false, "index.html".into())));
        assert!(get("/assets/hello%20world.png?v=1").is_some());
        for path in [
            "/missing",
            "/../index.html",
            "/%2e%2e/index.html",
            "/assets%2fhello%20world.png",
            "/C:/index.html",
            "/assets\\hello%20world.png",
            "//index.html",
            "/index.html%00",
        ] {
            assert!(get(path).is_none(), "{path}");
        }
        for req in [
            "GET / HTTP/1.1".to_string(),
            "GET / HTTP/1.1\r\nHost: other.example".to_string(),
            format!("POST / HTTP/1.1\r\nHost: {host}"),
            format!("GET / HTTP/1.1\r\nHost: {host}\r\nHost: {host}"),
            format!("GET / HTTP/1.1\r\nHost: {host}\r\nOrigin: https://external.example"),
            format!("GET / HTTP/1.1\r\nHost: {host}\r\nSec-Fetch-Site: cross-site"),
        ] {
            assert!(server.route(&req).is_none());
        }
        assert_eq!(mime("assets/hidden.js"), "application/octet-stream");
        assert_eq!(mime("mw_scene_bg.wasm"), "application/wasm");
        assert_eq!(mime("index.html"), "text/html; charset=utf-8");
        assert!(server.url().starts_with("http://127.0.0.1:"));
        assert_eq!(server.snapshot().file_count(), 2);
        server.check().unwrap();
    }
}
