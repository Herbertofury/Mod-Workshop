//! Host-only side of the optional Noxviola rendered surface. Pipe input is
//! bounded. Frames are transient and are never exposed by the broker.
use super::*;
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
pub mod site;
const MAX_HEADER: usize = 256 * 1024;
const MAX_PIXELS: usize = 2560 * 1600 * 4;
#[derive(Clone, Deserialize, Debug)]
pub struct Tab {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub phase: String,
    pub back: bool,
    pub forward: bool,
}
#[derive(Clone, Deserialize, Debug)]
pub struct Tabs {
    pub active: u64,
    pub tabs: Vec<Tab>,
}
impl Tabs {
    pub fn current(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active)
    }
}
pub enum Event {
    Online { persistent: bool },
    Tabs(Tabs),
    Frame { tab: u64, pixels: image::RgbaImage },
    Notice(&'static str),
    Stopped(Result<()>),
}
/// Coordinates are measured within the exact page image, in image pixels.
/// Inputs are sent to the active view only. Never archive or forward input traces.
pub enum Action<'a> {
    Navigate(&'a str, bool),
    Select(u64),
    Close(u64),
    Reload,
    Back,
    Forward,
    Stop,
    Visible(bool),
    Filters(bool),
    Focus(bool),
    Resize(u32, u32),
    Zoom(f32),
    Pointer(f32, f32),
    Button(bool, &'a str, f32, f32),
    Scroll(f32, f32, f32, f32),
    Key {
        down: bool,
        key: &'a str,
        code: &'a str,
        ctrl: bool,
        shift: bool,
        alt: bool,
        meta: bool,
        repeat: bool,
    },
}
impl Action<'_> {
    fn packet(self) -> Result<Value> {
        use Action::*;
        Ok(match self {
            Navigate(url, new) => json!({"op":if new{"open"}else{"visit"},"url":public_page(url)?}),
            Select(id) => json!({"op":"select","id":id}),
            Close(id) => json!({"op":"close","id":id}),
            Reload => json!({"op":"reload"}),
            Back => json!({"op":"back"}),
            Forward => json!({"op":"forward"}),
            Stop => json!({"op":"stop"}),
            Visible(value) => json!({"op":"shown","value":value}),
            Filters(value) => json!({"op":"filters","value":value}),
            Focus(value) => json!({"op":"focus","focused":value}),
            Resize(w, h) => {
                json!({"op":"resize","width":w.clamp(240,2560),"height":h.clamp(160,1600)})
            }
            Zoom(scale) => json!({"op":"zoom","scale":scale.clamp(0.5,3.)}),
            Pointer(x, y) => json!({"op":"move","x":x,"y":y}),
            Button(down, button, x, y) => {
                json!({"op":if down{"down"}else{"up"},"button":button,"x":x,"y":y})
            }
            Scroll(dx, dy, x, y) => json!({"op":"scroll","dx":dx,"dy":dy,"x":x,"y":y}),
            Key {
                down,
                key,
                code,
                ctrl,
                shift,
                alt,
                meta,
                repeat,
            } => {
                if key.len() > 128 || code.len() > 64 {
                    return Err("Unsupported key".into());
                }
                json!({"op":"key","down":down,"key":key,"code":code,"ctrl":ctrl,"shift":shift,"alt":alt,"meta":meta,"repeat":repeat})
            }
        })
    }
}
fn next_frame(stream: &mut impl Read, fixture: bool) -> Result<Option<Event>> {
    let mut prefix = [0u8; 12];
    if stream.read(&mut prefix[..1]).map_err(msg)? == 0 {
        return Ok(None);
    }
    stream.read_exact(&mut prefix[1..]).map_err(msg)?;
    if &prefix[..4] != b"MWP1" {
        return Err("Incorrect Noxviola surface protocol".into());
    }
    let n = u32::from_le_bytes(prefix[4..8].try_into().unwrap()) as usize;
    let bytes = u32::from_le_bytes(prefix[8..12].try_into().unwrap()) as usize;
    if !(1..=MAX_HEADER).contains(&n) || bytes > MAX_PIXELS {
        return Err("Browser frame exceeds the display budget".into());
    }
    let mut data = vec![0; n];
    stream.read_exact(&mut data).map_err(msg)?;
    let meta: Value = serde_json::from_slice(&data).map_err(|_| "Bad page response")?;
    let ty = meta["type"].as_str().ok_or("Unknown page event")?;
    if ty != "frame" && bytes != 0 {
        return Err("Unexpected page data".into());
    }
    Ok(Some(match ty {
        "frame" => {
            let w = meta["width"]
                .as_u64()
                .filter(|w| (240..=2560).contains(w))
                .ok_or("Invalid page width")? as u32;
            let h = meta["height"]
                .as_u64()
                .filter(|h| (160..=1600).contains(h))
                .ok_or("Invalid page height")? as u32;
            let tab = meta["id"].as_u64().ok_or("Missing page identity")?;
            if (w * h * 4) as usize != bytes {
                return Err("Invalid frame size".into());
            }
            let mut data = vec![0; bytes];
            stream.read_exact(&mut data).map_err(msg)?;
            let pixels = image::RgbaImage::from_raw(w, h, data).ok_or("Invalid page image")?;
            Event::Frame { tab, pixels }
        }
        "tabs" => {
            let tabs: Tabs = serde_json::from_value(meta).map_err(|_| "Invalid browser state")?;
            if tabs.tabs.len() > 16
                || tabs.current().is_none()
                || tabs.tabs.iter().any(|tab| {
                    tab.title.len() > 1024
                        || tab.title.chars().any(char::is_control)
                        || (!tab.url.is_empty()
                            && !url::Url::parse(&tab.url)
                                .is_ok_and(|u| policy::workshop_public_url(&u, fixture)))
                })
            {
                return Err("Unsupported page state".into());
            }
            Event::Tabs(tabs)
        }
        "limit" => Event::Notice("Close a tab before opening more than 16 at a time"),
        "save-error" => Event::Notice("The browser could not save the workspace"),
        _ => return Err("Unknown browser event".into()),
    }))
}
pub fn validate_profile(p: &str) -> Result<()> {
    if p.is_empty()
        || p.len() > 40
        || !p.as_bytes()[0].is_ascii_lowercase()
        || !p
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
    {
        return Err("Choose a profile starting with a lowercase letter, followed by up to 39 lowercase letters, digits, - or _".into());
    }
    Ok(())
}
/// Encrypt only a newly created, application-owned directory, never user
/// documents, a library, an existing profile, or any other browser's data.
#[cfg(windows)]
fn encrypted_root(base: &Path, name: &str) -> Result<PathBuf> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    use windows_sys::Win32::Storage::FileSystem::{
        EncryptFileW, FILE_ATTRIBUTE_ENCRYPTED, FILE_ATTRIBUTE_REPARSE_POINT,
    };
    let path = base.join(name);
    let safe = |p: &Path, encrypted: bool| -> Result<()> {
        let meta = fs::symlink_metadata(p).map_err(msg)?;
        let bits = meta.file_attributes();
        if !meta.is_dir()
            || bits & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || (encrypted && bits & FILE_ATTRIBUTE_ENCRYPTED == 0)
        {
            return Err("Requires an ordinary Windows encrypted profile directory".into());
        }
        Ok(())
    };
    safe(base, false)?;
    match fs::create_dir(&path) {
        Ok(()) => {
            safe(&path, false)?;
            if fs::read_dir(&path).map_err(msg)?.next().is_some() {
                return Err("Expected an empty profile root".into());
            }
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
            if wide[..wide.len() - 1].contains(&0) {
                return Err("Invalid profile directory".into());
            }
            // SAFETY: the pointer references the above owned, NUL-terminated
            // path for the entire synchronous call. The directory is new.
            if unsafe { EncryptFileW(wide.as_ptr()) } == 0 {
                return Err("Windows profile encryption unavailable".into());
            }
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(msg(e)),
    }
    safe(&path, true)?;
    let check = tempfile::NamedTempFile::new_in(&path).map_err(msg)?;
    if check.as_file().metadata().map_err(msg)?.file_attributes() & FILE_ATTRIBUTE_ENCRYPTED == 0 {
        return Err("Encrypted storage check failed".into());
    }
    Ok(path)
}
#[cfg(not(windows))]
fn encrypted_root(_: &Path, _: &str) -> Result<PathBuf> {
    Err("Encrypted browser profiles are only supported on Windows".into())
}

fn protected(base: &Path) -> Result<PathBuf> {
    encrypted_root(base, "workshop-web-v1")
}
pub struct Surface {
    tx: Option<mpsc::SyncSender<Value>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
struct Launch {
    exe: PathBuf,
    root: PathBuf,
    profile: String,
    url: String,
    size: (u32, u32),
    restore: bool,
    persistent: bool,
    filtering: bool,
    fixture: bool,
}
type Receiver = Arc<dyn Fn(Event) + Send + Sync>;
impl Surface {
    pub fn open(
        page: &str,
        profile: &str,
        size: (u32, u32),
        restore: bool,
        callback: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::open_with_filters(page, profile, size, restore, true, callback)
    }
    pub fn open_with_filters(
        page: &str,
        profile: &str,
        size: (u32, u32),
        restore: bool,
        filtering: bool,
        callback: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self> {
        let page = public_page(page)?;
        validate_profile(profile)?;
        let profile = format!("studio-{profile}");
        let callback: Receiver = Arc::new(callback);
        Ok(Self::start(move |tx, stop| {
            let result = (|| {
                let exe = tools::Workstation::load()?
                    .tool("noxviola")?
                    .checked(false)?;
                if stop.load(Ordering::Acquire) {
                    return Ok(());
                }
                let test_dir;
                let base = if std::env::args_os().nth(1).as_deref()
                    == Some(std::ffi::OsStr::new("--check-browser"))
                {
                    let scratch = std::env::current_dir().map_err(msg)?.join("target/tmp");
                    test_dir = tempfile::tempdir_in(scratch).map_err(msg)?;
                    test_dir.path().to_owned()
                } else {
                    config()
                };
                fs::create_dir_all(&base).map_err(msg)?;
                let location = protected(&base);
                let temp;
                let (root, persistent) = match location {
                    Ok(p) => (p, true),
                    Err(_) => {
                        temp = tempfile::tempdir_in(base).map_err(msg)?;
                        (temp.path().to_owned(), false)
                    }
                };
                run(
                    Launch {
                        exe,
                        root,
                        profile,
                        url: page,
                        size,
                        restore,
                        persistent,
                        filtering,
                        fixture: false,
                    },
                    tx,
                    stop,
                    callback.clone(),
                )
            })();
            callback(Event::Stopped(result))
        }))
    }
    fn start(f: impl FnOnce(mpsc::Receiver<Value>, Arc<AtomicBool>) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::sync_channel(128);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let worker = thread::spawn(move || f(rx, flag));
        Self {
            tx: Some(tx),
            stop,
            worker: Some(worker),
        }
    }
    pub fn send(&self, action: Action<'_>) -> Result<()> {
        let packet = action.packet()?;
        self.tx
            .as_ref()
            .ok_or("Browser closed")?
            .try_send(packet)
            .map_err(|e| match e {
                mpsc::TrySendError::Full(_) => "Browser busy".to_string(),
                mpsc::TrySendError::Disconnected(_) => "Browser closed".to_string(),
            })
    }
    pub fn begin_close(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.tx.take();
    }
    pub fn finished(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(|worker| worker.is_finished())
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        self.begin_close();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn run(
    req: Launch,
    commands: mpsc::Receiver<Value>,
    stop: Arc<AtomicBool>,
    callback: Receiver,
) -> Result<()> {
    let mut child = tools::app_command(&req.exe)
        .arg(if req.fixture {
            "--mw-fixture-v1"
        } else {
            "--mw-surface-v1"
        })
        .current_dir(&req.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .and_then(worker::supervise)
        .map_err(msg)?;
    let mut input = child.stdin.take().ok_or("Cannot start preview")?;
    let mut out = io::BufReader::new(child.stdout.take().ok_or("Cannot attach preview")?);
    let emit = callback.clone();
    let reader = thread::spawn(move || -> Result<()> {
        emit(Event::Online {
            persistent: req.persistent,
        });
        while let Some(frame) = next_frame(&mut out, req.fixture)? {
            if !stop.load(Ordering::Acquire) {
                emit(frame)
            }
        }
        Ok(())
    });
    let launch = json!({"version":1,"consumer":"mod-workshop","profile":req.profile,"data_root":req.root,"url":req.url});
    let options = json!({"restore":req.restore,"width":req.size.0,"height":req.size.1,"filtering":req.filtering});
    writeln!(input, "{launch}\n{options}").map_err(msg)?;
    input.flush().map_err(msg)?;
    let mut requested = false;
    while !reader.is_finished() && child.try_wait().map_err(msg)?.is_none() {
        match commands.recv_timeout(Duration::from_millis(250)) {
            Ok(cmd) => {
                if writeln!(input, "{cmd}")
                    .and_then(|_| input.flush())
                    .is_err()
                {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                requested = true;
                let _ = writeln!(input, "{}", json!({"op":"exit"}));
                let _ = input.flush();
                break;
            }
        }
    }
    drop(input);
    let start = Instant::now();
    let status = loop {
        if let Some(code) = child.try_wait().map_err(msg)? {
            break code;
        }
        if start.elapsed() > Duration::from_secs(8) {
            drop(child);
            return Err("Browser exceeded its shutdown window".into());
        }
        thread::sleep(Duration::from_millis(25));
    };
    // Closing the job first also closes inherited handles in subordinate processes.
    drop(child);
    reader.join().map_err(|_| "Browser display stopped")??;
    if !status.success() || !requested {
        return Err("Noxviola preview closed. Check that its profile is free and the current host is installed.".into());
    }
    Ok(())
}
/// A local index of explicitly public pages in a single browser profile.
/// Only read or write when Windows has verified encrypted profile storage.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct PageIndex {
    pub pins: Vec<String>,
    pub bookmarks: Vec<String>,
    pub visits: Vec<String>,
}
impl PageIndex {
    fn file(profile: &str) -> Result<PathBuf> {
        validate_profile(profile)?;
        let path = protected(&config())?.join(format!("studio-{profile}.pages.json"));
        if let Ok(info) = fs::symlink_metadata(&path)
            && (!info.is_file() || info.len() > 1024 * 1024)
        {
            return Err("Unexpected browser index".into());
        }
        Ok(path)
    }
    fn check(&self) -> Result<()> {
        if self.pins.len() > 16
            || self.bookmarks.len() > 250
            || self.visits.len() > 100
            || self
                .pins
                .iter()
                .chain(&self.bookmarks)
                .chain(&self.visits)
                .any(|url| public_page(url).is_err())
        {
            return Err("Invalid browser index. Existing bookmarks have been preserved.".into());
        }
        Ok(())
    }
    pub fn load(profile: &str) -> Result<Self> {
        let path = Self::file(profile)?;
        if !path.try_exists().map_err(msg)? {
            return Ok(Self::default());
        }
        let index: Self = serde_json::from_slice(&fs::read(path).map_err(msg)?)
            .map_err(|_| "Cannot read browser index")?;
        index.check()?;
        Ok(index)
    }
    pub fn save(&self, profile: &str) -> Result<()> {
        self.check()?;
        crate::save_json(&Self::file(profile)?, self).map_err(msg)
    }
    pub fn visit(&mut self, url: &str) -> bool {
        if self.visits.first().is_some_and(|u| u == url) || public_page(url).is_err() {
            return false;
        }
        self.visits.retain(|u| u != url);
        self.visits.insert(0, url.to_owned());
        self.visits.truncate(100);
        true
    }
    pub fn toggle(&mut self, url: &str, pin: bool) -> Result<bool> {
        let url = public_page(url)?;
        let (list, limit) = if pin {
            (&mut self.pins, 16)
        } else {
            (&mut self.bookmarks, 250)
        };
        if list.contains(&url) {
            list.retain(|u| *u != url);
            return Ok(false);
        }
        if list.len() >= limit {
            return Err("This list is full. Remove an entry first.".into());
        }
        list.insert(0, url);
        Ok(true)
    }
}
#[cfg(test)]
mod qualification;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_only_and_bounded_messages() {
        for id in ["", ".", "A", "a/b", "x:", "../p", "-oops", "one two"] {
            assert!(validate_profile(id).is_err())
        }
        assert!(validate_profile("tools-2").is_ok());
        for u in [
            "https://open3dlab.com/project/1/",
            "https://example.org/login",
            "http://localhost/",
            "https://example.org/?secret=x",
        ] {
            assert!(Action::Navigate(u, true).packet().is_err())
        }
        assert!(
            Action::Navigate("https://ambientcg.com/view?id=Clay042", false)
                .packet()
                .is_ok()
        );
        let mut p = b"MWP1".to_vec();
        p.extend_from_slice(&u32::MAX.to_le_bytes());
        p.extend_from_slice(&0u32.to_le_bytes());
        assert!(next_frame(&mut p.as_slice(), false).is_err());
        assert!(next_frame(&mut b"WRNG00000000".as_slice(), false).is_err());
    }
}
