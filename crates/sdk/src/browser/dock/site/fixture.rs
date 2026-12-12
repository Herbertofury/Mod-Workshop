//! No real routes, credentials or existing profiles. This test runs in the
//! Studio renderer qualification build only, served once from loopback.
use super::*;
use std::net::TcpListener;
#[derive(Default, Clone, Debug, Serialize)]
pub struct Evidence {
    pub starts: u32,
    pub pages: Vec<String>,
    pub previous: Vec<bool>,
    pub first_party_posts: u32,
    pub custom_form: bool,
    pub blocked_escape: bool,
}
pub struct TestSite {
    _temp: tempfile::TempDir,
    root: PathBuf,
    base: String,
    exe: PathBuf,
    stats: Arc<std::sync::Mutex<Evidence>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl TestSite {
    pub fn new() -> Result<Self> {
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let exe = repo.join("target/noxviola/debug/hermes-desktop.exe");
        let expected = fs::read_to_string(exe.with_file_name("host.sha256")).map_err(msg)?;
        let exe = tools::Tool {
            id: "noxviola".to_owned(),
            family: "browser".to_owned(),
            cli: exe,
            sha256: expected.trim().to_owned(),
            gui: None,
            gui_sha256: None,
            probe: None,
        }
        .checked(false)?;
        let temp = tempfile::tempdir_in(repo.join("target/tmp")).map_err(msg)?;
        let root = encrypted_root(temp.path(), "site-check-v1")?;
        let listener = TcpListener::bind("127.0.0.1:0").map_err(msg)?;
        listener.set_nonblocking(true).map_err(msg)?;
        let base = format!("http://{}/fixture/", listener.local_addr().map_err(msg)?);
        let stats = Arc::new(std::sync::Mutex::new(Evidence {
            blocked_escape: true,
            ..Default::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let state = stats.clone();
        let worker = thread::spawn(move || {
            while !flag.load(Ordering::Acquire) {
                let Ok((mut conn, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
                let mut bytes = [0; 8192];
                let mut n = 0;
                while n < bytes.len() && !bytes[..n].windows(4).any(|s| s == b"\r\n\r\n") {
                    match conn.read(&mut bytes[n..]) {
                        Ok(0) | Err(_) => break,
                        Ok(size) => n += size,
                    }
                }
                // Read only the fixed test form, including a split packet.
                if bytes[..n].starts_with(b"POST /fixture/confirm ") {
                    let body_len = String::from_utf8_lossy(&bytes[..n])
                        .lines()
                        .find_map(|line| {
                            let (k, v) = line.split_once(':')?;
                            if k.eq_ignore_ascii_case("Content-Length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or_default()
                        .min(128);
                    let headers = bytes[..n]
                        .windows(4)
                        .position(|s| s == b"\r\n\r\n")
                        .unwrap_or(n);
                    while n < bytes.len() && n < headers + 4 + body_len {
                        match conn.read(&mut bytes[n..]) {
                            Ok(0) | Err(_) => break,
                            Ok(size) => n += size,
                        }
                    }
                }
                if n == 0 {
                    continue;
                }
                let request = String::from_utf8_lossy(&bytes[..n]);
                let returned = request
                    .lines()
                    .any(|s| s.eq_ignore_ascii_case("Cookie: demo_site=1"));
                let mut state = state.lock().unwrap();
                let page = request.lines().next().unwrap_or_default();
                state.pages.push(
                    if page
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"/.- ".contains(&b))
                        && page.len() < 70
                    {
                        page.to_owned()
                    } else {
                        "other".to_string()
                    },
                );
                let mut extra = "";
                let body = if request.starts_with("GET /fixture/start-") {
                    state.starts += 1;
                    state.previous.push(returned);
                    if state.starts == 1 {
                        r#"<!doctype html><title>Sample</title><body style="background:#13271e;color:white;font:20px sans-serif">
                        Local browser test
                        <form id="go" method="post" action="/fixture/confirm">
                          <demo-input name="mode"></demo-input>
                          <input type="checkbox" name="persist" value="yes" checked>
                          <button type="submit">Continue</button>
                        </form>
                        <script>
                        class Field extends HTMLElement {
                            static formAssociated = true;
                            constructor() {
                                super();
                                this.data = this.attachInternals();
                                const input = document.createElement('input');
                                this.attachShadow({mode:'open'}).appendChild(input);
                                this.data.setFormValue('fixture');
                            }
                        }
                        customElements.define('demo-input',Field);
                        document.getElementById('go').requestSubmit();
                        </script>"#
                    } else {
                        r#"<!doctype html><title>Return</title><body style="background:#162331;color:white;font:24px sans-serif">Checking site separation"#
                    }
                } else if request.starts_with("POST /fixture/confirm ") {
                    state.first_party_posts += 1;
                    state.custom_form = request.ends_with("mode=fixture&persist=yes");
                    extra = "Set-Cookie: demo_site=1; Path=/fixture/; Max-Age=300; HttpOnly; SameSite=Lax\r\n";
                    r#"<!doctype html><title>Done</title><body style="background:#134820;color:white;font:24px sans-serif">Site test complete<script>window.location.href='/outside'</script>"#
                } else {
                    if request.starts_with("GET /outside ") {
                        state.blocked_escape = false
                    }
                    ""
                };
                drop(state);
                let _ = write!(
                    conn,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n{body}",
                    body.len()
                );
            }
        });
        Ok(Self {
            _temp: temp,
            root,
            base,
            exe,
            stats,
            stop,
            worker: Some(worker),
        })
    }
    pub fn facts(&self) -> Evidence {
        self.stats.lock().unwrap().clone()
    }
    pub fn open(
        &self,
        round: u32,
        parent: isize,
        area: Area,
        listener: impl Fn(Report) + Send + Sync + 'static,
    ) -> Window {
        let req = Request {
            exe: self.exe.clone(),
            root: self.root.clone(),
            profile: if round == 2 { "check-two" } else { "check-one" }.to_owned(),
            start: format!("{}start-{round}", self.base),
            fixture: true,
        };
        Window::launch(move || Ok(req), parent, area, listener)
    }
}
impl Drop for TestSite {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
