//! Windows-only, human-operated Noxviola site window. There is deliberately
//! no navigation, input, screenshot, DOM, profile inspection or login API.
use super::*;
use crate::{directory, lab};
use sha2::{Digest, Sha256};
use std::io::BufRead;
use url::Url;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page<'a> {
    Home,
    SignIn,
    Library,
    Listing(&'a str),
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Report {
    Attached,
    Paint,
    Resized,
    Loading,
    Form,
    Page,
    Blocked,
    Failed,
    Closed,
    Error(&'static str),
}
pub struct Window {
    inner: Surface,
    area: Area,
}
struct Request {
    exe: PathBuf,
    root: PathBuf,
    profile: String,
    start: String,
    fixture: bool,
}
type Listener = Arc<dyn Fn(Report) + Send + Sync>;

fn entry(route: &directory::Route, page: Page<'_>) -> Result<Url> {
    let no = "Use the official sign-in window for this provider";
    let parse = |s: &str| Url::parse(s).map_err(|_| no.to_owned());
    let login = parse(route.login.as_deref().ok_or(no)?)?;
    let home = parse(&route.home)?;
    if route.kind != "browser" || login.scheme() != "https" || home.scheme() != "https" {
        return Err(no.into());
    }
    let url = match page {
        Page::Home => home,
        Page::SignIn => login,
        Page::Library => parse(route.library.as_deref().ok_or(no)?)?,
        Page::Listing(raw) => {
            let (site, url, _) = lab::identify(raw)?;
            if !route.private || site.id != route.id {
                return Err("Wrong project site".into());
            }
            parse(&url)?
        }
    };
    if url.scheme() != "https"
        || url.port().is_some()
        || url.password().is_some()
        || !url.username().is_empty()
        || url.fragment().is_some()
        || url.query().is_some()
    {
        return Err(no.into());
    }
    Ok(url)
}
pub fn eligible(route: &directory::Route, page: Page<'_>) -> bool {
    cfg!(windows) && entry(route, page).is_ok()
}
// Share a profile only for the exact same reviewed login destination. The
// existing on-origin key format preserves already established site sessions.
fn profile_for(route: &directory::Route, alias: &str) -> Result<String> {
    let login = entry(route, Page::SignIn)?;
    let key = login.origin().ascii_serialization();
    profile(&key, alias)
}
fn profile(origin: &str, alias: &str) -> Result<String> {
    validate_profile(alias)?;
    Ok(format!(
        "account-{:.48}",
        format!("{:x}", Sha256::digest(format!("site-v1|{origin}|{alias}")))
    ))
}
impl Window {
    pub fn open(
        id: &str,
        page: Page<'_>,
        alias: &str,
        parent: isize,
        area: Area,
        listener: impl Fn(Report) + Send + Sync + 'static,
    ) -> Result<Self> {
        if parent == 0 || !cfg!(windows) {
            return Err("Requires a Windows Workshop window".into());
        }
        let r = directory::all()?
            .iter()
            .find(|r| r.id == id)
            .ok_or("Unknown site")?;
        if r.private && !lab::Preferences::load()?.allows(lab::Site::from_id(id)?) {
            return Err("Enable this private site first".into());
        }
        let url = entry(r, page)?;
        let profile = profile_for(r, alias)?;
        Ok(Self::launch(
            move || {
                let exe = tools::Workstation::load()
                    .and_then(|ws| ws.tool("noxviola")?.checked(false))
                    .map_err(|_| "Install or repair the verified Workshop browser")?;
                let base = config();
                fs::create_dir_all(&base).map_err(|_| "Cannot open Workshop settings")?;
                let root = encrypted_root(&base, "workshop-sites-v1").map_err(
                    |_| "Windows encrypted storage is unavailable. Use the external browser.",
                )?;
                Ok(Request {
                    exe,
                    root,
                    start: url.into(),
                    fixture: false,
                    profile,
                })
            },
            parent,
            area,
            listener,
        ))
    }
    fn launch(
        build: impl FnOnce() -> std::result::Result<Request, &'static str> + Send + 'static,
        parent: isize,
        area: Area,
        listener: impl Fn(Report) + Send + Sync + 'static,
    ) -> Self {
        let listener: Listener = Arc::new(listener);
        let inner = Surface::start(move |rx, stop| {
            let result=build().and_then(|req|{
                if stop.load(Ordering::Acquire){return Ok(())}
                supervise(req,parent,area,rx,stop,listener.clone())
                    .map_err(|_|"Could not attach the site window. Check for another open copy or repair Workshop.")
            });
            listener(match result {
                Ok(()) => Report::Closed,
                Err(e) => Report::Error(e),
            })
        });
        Self { inner, area }
    }
    pub fn resize(&mut self, area: Area) {
        if self.area != area
            && self
                .inner
                .tx
                .as_ref()
                .is_some_and(|tx| tx.try_send(json!(area)).is_ok())
        {
            self.area = area
        }
    }
    pub fn begin_close(&mut self) {
        self.inner.begin_close()
    }
    pub fn finished(&self) -> bool {
        self.inner.finished()
    }
}
fn parse_note(line: &str) -> Option<Report> {
    Some(match line.trim_end() {
        "MWA1 attached" => Report::Attached,
        "MWA1 paint" => Report::Paint,
        "MWA1 sized" => Report::Resized,
        "MWA1 loading" => Report::Loading,
        "MWA1 form" => Report::Form,
        "MWA1 page" => Report::Page,
        "MWA1 failed" => Report::Failed,
        "MWA1 blocked" => Report::Blocked,
        _ => return None,
    })
}
fn supervise(
    req: Request,
    parent: isize,
    area: Area,
    rx: mpsc::Receiver<Value>,
    stop: Arc<AtomicBool>,
    listener: Listener,
) -> io::Result<()> {
    let mut cmd = tools::app_command(&req.exe);
    cmd.arg(if req.fixture {
        "--mw-site-fixture-v1"
    } else {
        "--mw-site-v1"
    })
    .current_dir(&req.root)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    // The renderer has no need for API keys or machine-specific tool flags.
    cmd.env_clear();
    for key in [
        "SystemRoot",
        "WINDIR",
        "SystemDrive",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramData",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "NUMBER_OF_PROCESSORS",
        "PROCESSOR_ARCHITECTURE",
    ] {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    if let Some(dir) = std::env::var_os("SystemRoot") {
        cmd.env("PATH", PathBuf::from(dir).join("System32"));
    }
    #[cfg(feature = "site-check")]
    if req.fixture {
        cmd.stderr(Stdio::inherit());
    }
    let mut child = worker::supervise(cmd.spawn()?)?;
    let mut input = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("No channel"))?;
    let out = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("No channel"))?;
    let launch = json!({"version":1,"consumer":"mod-workshop","profile":req.profile,"data_root":req.root,"url":req.start});
    let mut options = json!(area);
    options["parent"] = json!(parent);
    options["pid"] = json!(std::process::id());
    writeln!(input, "{launch}\n{options}")?;
    input.flush()?;
    let reader = thread::spawn(move || {
        let mut stream = io::BufReader::new(out);
        loop {
            let mut buf = String::new();
            if !matches!(stream.by_ref().take(128).read_line(&mut buf), Ok(1..))
                || !buf.ends_with('\n')
            {
                return;
            }
            if let Some(event) = parse_note(&buf) {
                listener(event)
            }
        }
    });
    while !stop.load(Ordering::Acquire) && !reader.is_finished() && child.try_wait()?.is_none() {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(cmd) => {
                writeln!(input, "{cmd}")?;
                input.flush()?;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    drop(input);
    let deadline = Instant::now() + Duration::from_secs(8);
    let code = loop {
        if let Some(code) = child.try_wait()? {
            break code;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            break child.wait()?;
        }
        thread::sleep(Duration::from_millis(20));
    };
    drop(child);
    let _ = reader.join();
    #[cfg(feature = "site-check")]
    if req.fixture {
        eprintln!("Disposable site test exited with {code}");
    }
    if !code.success() {
        return Err(io::Error::other("Site window stopped"));
    }
    Ok(())
}
#[cfg(feature = "site-check")]
pub mod fixture;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_private_entries_and_isolated_profiles() {
        for site in lab::SITES {
            let r = directory::all()
                .unwrap()
                .iter()
                .find(|r| r.id == site.id)
                .unwrap();
            assert_eq!(entry(r, Page::SignIn).unwrap().as_str(), site.login());
            assert_eq!(entry(r, Page::Home).unwrap().as_str(), site.home());
            assert!(entry(r, Page::Listing(&format!("{}project/42/", site.home()))).is_ok());
            for raw in [
                "https://example.org/project/12/",
                "https://sfmlab.com/accounts/logout/",
                "https://open3dlab.com/project/1/?key=example",
            ] {
                assert!(entry(r, Page::Listing(raw)).is_err())
            }
        }
        let a = profile("https://sfmlab.com", "main").unwrap();
        assert_ne!(a, profile("https://smutba.se", "main").unwrap());
        assert_ne!(a, profile("https://sfmlab.com", "alt").unwrap());
        assert!(a.len() <= 64 && !a.contains("main") && !a.contains("sfmlab"));
        assert!(profile("https://sfmlab.com", "../path").is_err());
    }
    #[test]
    fn shared_sign_in_reuses_the_parent_profile_when_browsing_a_creator() {
        for (parent, child) in [
            ("itch", "limezu"),
            ("github", "github-icons"),
            ("gumroad", "blackspire-nature"),
            ("mixamo", "adobe-fonts"),
        ] {
            let first = directory::route(parent).unwrap();
            let second = directory::route(child).unwrap();
            assert_ne!(
                entry(first, Page::Home).unwrap(),
                entry(second, Page::Home).unwrap()
            );
            assert_eq!(
                profile_for(first, "main").unwrap(),
                profile_for(second, "main").unwrap()
            );
            assert_ne!(
                profile_for(first, "work").unwrap(),
                profile_for(second, "main").unwrap()
            );
        }
    }
    #[test]
    fn only_allow_fixed_signals() {
        assert_eq!(parse_note("MWA1 form\n"), Some(Report::Form));
        assert_eq!(parse_note("MWA1 form text\n"), None);
        assert_eq!(parse_note("MWA1 signin\n"), None);
    }
}
