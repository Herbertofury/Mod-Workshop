//! Finite end-to-end checks. Every response and all state are made here,
//! in a new profile on an ephemeral loopback port. No other site or user session.
use super::*;
use std::net::TcpListener;
fn serve(listener: TcpListener, stop: Arc<AtomicBool>) {
    listener.set_nonblocking(true).unwrap();
    while !stop.load(Ordering::Relaxed) {
        let Ok((mut conn, _)) = listener.accept() else {
            thread::sleep(Duration::from_millis(8));
            continue;
        };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        thread::spawn(move || {
            let _ = conn.set_read_timeout(Some(Duration::from_secs(3)));
            let mut bytes = [0; 16384];
            let mut n = 0;
            while n < bytes.len() {
                let Ok(len) = conn.read(&mut bytes[n..]) else {
                    break;
                };
                if len == 0 {
                    break;
                }
                n += len;
                let partial = String::from_utf8_lossy(&bytes[..n]);
                if let Some((headers, body)) = partial.split_once("\r\n\r\n") {
                    let want = headers
                        .lines()
                        .find_map(|line| {
                            let (name, size) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| size.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .unwrap_or(0);
                    if body.len() >= want {
                        break;
                    }
                }
            }
            if n == 0 {
                return;
            }
            let request = String::from_utf8_lossy(&bytes[..n]);
            let returned = request
                .lines()
                .any(|s| s.eq_ignore_ascii_case("Cookie: workshop_fixture=1"));
            let next = request.starts_with("GET /fixture/b ");
            let title = if request.starts_with("POST /fixture/submit ") {
                if request.ends_with("first=x&masked=y&enabled=yes") && returned {
                    "Form passed"
                } else {
                    "Form mismatch"
                }
            } else if next {
                "Second"
            } else if returned {
                "Returned"
            } else {
                "First"
            };
            let color = if next { "#2040b0" } else { "#50b020" };
            let body = format!(
                r#"<!doctype html><meta charset=utf-8><title>{title}</title><style>html,body{{margin:0;width:100%;height:200%;background:{color}}}a{{position:absolute;left:0;top:0;width:125px;height:100px;background:#be3020}}</style><a href="/fixture/b">Next</a><script>document.addEventListener("keydown",e=>document.title=e.key=="x"?"Typed":"Other")</script>
            <form action="/fixture/submit" method="post">
              <input name="first" style="position:absolute;left:175px;top:160px;width:180px;height:32px" oninput="document.title='First edit'">
              <input name="masked" type="password" style="position:absolute;left:175px;top:210px;width:180px;height:32px" oninput="document.title='Second edit'">
              <input name="enabled" type="checkbox" value="yes" style="position:absolute;left:180px;top:260px;width:25px;height:25px" onchange="document.title='Checked'">
              <button type="submit" style="position:absolute;left:175px;top:305px;width:170px;height:34px">Submit local test</button>
            </form>"#
            );
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\nSet-Cookie: workshop_fixture=1; Path=/fixture/; Max-Age=300; HttpOnly; SameSite=Strict\r\n\r\n",
                body.len()
            );
            let _ = write!(conn, "{header}{body}");
        });
    }
}
fn expect(rx: &mpsc::Receiver<Event>, label: &str, check: impl Fn(&Event) -> bool) {
    let until = Instant::now() + Duration::from_secs(24);
    while Instant::now() < until {
        let Ok(ev) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) else {
            break;
        };
        match &ev {
            Event::Stopped(r) => eprintln!("host exit: {r:?}"),
            Event::Notice(s) => eprintln!("notice: {s}"),
            Event::Tabs(t) => {
                if let Some(t) = t.current() {
                    eprintln!("test tab {} {:?} {}", t.id, t.title, t.phase)
                }
            }
            Event::Frame { pixels, .. } => eprintln!(
                "frame {:?} pixel {:?}",
                pixels.dimensions(),
                pixels.get_pixel(150, 120)
            ),
            _ => {}
        }
        if check(&ev) {
            eprintln!("verified {label}");
            return;
        }
    }
    panic!("missing {label}")
}
fn title(rx: &mpsc::Receiver<Event>, label: &str) {
    expect(
        rx,
        label,
        |e| matches!(e,Event::Tabs(t) if t.current().is_some_and(|tab|tab.title==label && tab.phase=="ready")),
    )
}
#[test]
#[ignore = "explicit native renderer, encrypted disposable profile and loopback only"]
fn loopback_surface_lifecycle() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let exe = repo.join("target/noxviola/debug/hermes-desktop.exe");
    let expected = fs::read_to_string(exe.with_file_name("host.sha256")).unwrap();
    let tool = tools::Tool {
        id: "noxviola".into(),
        family: "browser".into(),
        cli: exe,
        sha256: expected.trim().to_owned(),
        gui: None,
        gui_sha256: None,
        probe: None,
    };
    let exe = tool.checked(false).unwrap();
    let temp = tempfile::tempdir_in(repo.join("target/tmp")).unwrap();
    let root = protected(temp.path()).expect("Windows EFS support required for this qualification");
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/fixture/", server.local_addr().unwrap());
    let flag = Arc::new(AtomicBool::new(false));
    let done = flag.clone();
    let job = thread::spawn(move || serve(server, done));
    let start = |restore: bool, url: String, location: PathBuf| {
        let exe = exe.clone();
        let (tx, rx) = mpsc::channel::<Event>();
        let session = Surface::start(move |cmds, stop| {
            let emit: Receiver = Arc::new(move |e| {
                let _ = tx.send(e);
            });
            let result = run(
                Launch {
                    exe,
                    root: location,
                    profile: "self-test".into(),
                    url,
                    size: (640, 400),
                    restore,
                    persistent: true,
                    filtering: true,
                    fixture: true,
                },
                cmds,
                stop,
                emit.clone(),
            );
            emit(Event::Stopped(result))
        });
        (session, rx)
    };
    let (session, rx) = start(false, format!("{base}a"), root.clone());
    title(&rx, "First");
    expect(
        &rx,
        "real colored page",
        |event| matches!(event,Event::Frame{pixels,..} if pixels.get_pixel(150,120)[1]>140 && pixels.get_pixel(150,120)[0]<150 && pixels.get_pixel(40,60)[0]>155),
    );
    session.send(Action::Resize(780, 480)).unwrap();
    expect(
        &rx,
        "resize",
        |e| matches!(e,Event::Frame{pixels,..} if pixels.dimensions()==(780,480)),
    );
    session.send(Action::Pointer(48., 35.)).unwrap();
    session
        .send(Action::Button(true, "left", 48., 35.))
        .unwrap();
    session
        .send(Action::Button(false, "left", 48., 35.))
        .unwrap();
    title(&rx, "Second");
    session.send(Action::Back).unwrap();
    expect(
        &rx,
        "page history",
        |e| matches!(e,Event::Tabs(t) if t.current().is_some_and(|t|t.url.ends_with("/fixture/a")&&t.forward)),
    );
    session.send(Action::Forward).unwrap();
    title(&rx, "Second");
    session
        .tx
        .as_ref()
        .unwrap()
        .send(json!({"op":"open","url":format!("{base}a")}))
        .unwrap();
    expect(
        &rx,
        "two tabs",
        |e| matches!(e,Event::Tabs(t)if t.tabs.len()==2),
    );
    title(&rx, "Returned");
    for down in [true, false] {
        session
            .send(Action::Key {
                down,
                key: "x",
                code: "KeyX",
                ctrl: false,
                shift: false,
                alt: false,
                meta: false,
                repeat: false,
            })
            .unwrap();
    }
    title(&rx, "Typed");
    let click = |x, y| {
        session.send(Action::Pointer(x, y)).unwrap();
        for down in [true, false] {
            session.send(Action::Button(down, "left", x, y)).unwrap()
        }
    };
    session.send(Action::Filters(false)).unwrap();
    for (y, key, code, label) in [
        (174., "x", "KeyX", "First edit"),
        (224., "y", "KeyY", "Second edit"),
    ] {
        click(245., y);
        for down in [true, false] {
            session
                .send(Action::Key {
                    down,
                    key,
                    code,
                    ctrl: false,
                    shift: false,
                    alt: false,
                    meta: false,
                    repeat: false,
                })
                .unwrap();
        }
        title(&rx, label)
    }
    click(190., 266.);
    title(&rx, "Checked");
    session.send(Action::Filters(true)).unwrap();
    click(245., 320.);
    title(&rx, "Form passed");
    session
        .tx
        .as_ref()
        .unwrap()
        .send(json!({"op":"visit","url":format!("{base}a")}))
        .unwrap();
    title(&rx, "Returned");
    drop(session);
    expect(&rx, "clean EOF", |e| matches!(e, Event::Stopped(Ok(()))));
    let (again, rx) = start(true, format!("{base}a"), root);
    expect(
        &rx,
        "restored session order",
        |e| matches!(e,Event::Tabs(t) if t.tabs.len()==2 && t.active==2 && t.tabs[0].url.ends_with("/fixture/b")),
    );
    title(&rx, "Returned");
    again.send(Action::Select(1)).unwrap();
    title(&rx, "Second");
    again.send(Action::Close(1)).unwrap();
    expect(
        &rx,
        "close and return",
        |e| matches!(e,Event::Tabs(t) if t.tabs.len()==1 && t.active==2),
    );
    drop(again);
    expect(&rx, "clean restart exit", |e| {
        matches!(e, Event::Stopped(Ok(())))
    });
    let independent = tempfile::tempdir_in(repo.join("target/tmp")).unwrap();
    let (other, rx) = start(
        false,
        format!("{base}a"),
        protected(independent.path()).unwrap(),
    );
    title(&rx, "First");
    drop(other);
    expect(&rx, "independent profile exit", |e| {
        matches!(e, Event::Stopped(Ok(())))
    });
    flag.store(true, Ordering::Relaxed);
    job.join().unwrap();
}
