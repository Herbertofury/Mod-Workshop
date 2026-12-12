//! Noxviola's own native window embedded as a Windows child. The parent can
//! resize and close it. It cannot read the page, send text or issue searches.
use super::*;
use noxviola_core::host::HostLaunch;
use serde_json::Value;
use std::{
    io::{self, BufRead, Read, Write},
    num::NonZeroIsize,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use url::Url;
use windows_sys::Win32::{
    Storage::FileSystem::{FILE_ATTRIBUTE_ENCRYPTED, FILE_ATTRIBUTE_REPARSE_POINT},
    UI::WindowsAndMessaging::{
        GetParent, GetWindowThreadProcessId, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    },
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle, Win32WindowHandle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}
struct Parent {
    window: NonZeroIsize,
    pid: u32,
    first: Rect,
    origin: String,
    signin: String,
}
static TARGET: OnceLock<Parent> = OnceLock::new();
static PAINTED: AtomicBool = AtomicBool::new(false);
static LAST: OnceLock<std::sync::Mutex<&'static str>> = OnceLock::new();
fn note(s: &'static str) {
    let mut pipe = io::stdout().lock();
    let _ = writeln!(pipe, "MWA1 {s}");
    let _ = pipe.flush();
}
fn rect(v: &Value) -> Option<Rect> {
    let val = |k: &str, a, b| {
        i32::try_from(v[k].as_i64()?)
            .ok()
            .filter(|n| (a..=b).contains(n))
    };
    Some(Rect {
        left: val("x", 0, 16384)?,
        top: val("y", 0, 16384)?,
        width: val("w", 80, 16384)?,
        height: val("h", 80, 16384)?,
    })
}
fn parent_ok(w: NonZeroIsize, pid: u32) -> bool {
    let mut id = 0;
    // SAFETY: read-only HWND validation, and an initialized DWORD out pointer.
    unsafe { GetWindowThreadProcessId(w.get() as _, &mut id) != 0 && pid != 0 && id == pid }
}
fn line(input: &mut impl BufRead) -> Option<String> {
    let mut buf = String::new();
    input.take(12289).read_line(&mut buf).ok()?;
    (buf.ends_with('\n') && buf.len() <= 12288).then_some(buf)
}
pub fn active() -> bool {
    TARGET.get().is_some()
}
pub fn init(test: bool) -> Result<HostLaunch, Box<dyn Error>> {
    let mut input = io::stdin().lock();
    let launch = HostLaunch::read_from(line(&mut input).ok_or("Missing host")?.as_bytes())?;
    let init: Value = serde_json::from_str(&line(&mut input).ok_or("Missing parent")?)?;
    let parent = NonZeroIsize::new(init["parent"].as_i64().ok_or("No parent")?.try_into()?)
        .ok_or("No window")?;
    let pid = u32::try_from(init["pid"].as_u64().ok_or("No parent PID")?)?;
    if !parent_ok(parent, pid) || launch.consumer != "mod-workshop" {
        return Err("Invalid parent".into());
    }
    let url = Url::parse(&launch.url)?;
    let signin;
    if test {
        if !crate::workshop_surface::fixture_site(&url)
            || !matches!(launch.profile.as_str(), "check-one" | "check-two")
        {
            return Err("Invalid fixture".into());
        }
        signin = String::new();
    } else {
        if url.scheme() != "https"
            || url.port().is_some()
            || url.fragment().is_some()
            || url.query().is_some()
            || url.domain().is_none()
            || !launch.profile.starts_with("account-")
        {
            return Err("Invalid site".into());
        }
        let routes: Value = serde_json::from_str(include_str!("workshop_routes.json"))?;
        let canonical = routes["sites"]
            .as_array()
            .ok_or("Missing routes")?
            .iter()
            .find(|r| {
                let Some(login) = r["login"].as_str() else {
                    return false;
                };
                let Some(home) = r["home"].as_str() else {
                    return false;
                };
                // Home pages can belong to a provider's creator subdomain
                // or use a different host for sign-in. Only exact directory
                // destinations are accepted through the launch channel.
                if r["kind"] != "browser" {
                    return false;
                }
                if [Some(home), Some(login), r["library"].as_str()].contains(&Some(url.as_str())) {
                    return true;
                }
                let key = url
                    .path()
                    .trim_matches('/')
                    .strip_prefix("project/")
                    .unwrap_or_default();
                r["private"] == true
                    && Url::parse(home).is_ok_and(|u| u.origin() == url.origin())
                    && !key.is_empty()
                    && key.len() <= 36
                    && key.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
            })
            .ok_or("Use a reviewed site entry")?;
        signin = canonical["login"].as_str().unwrap_or_default().to_owned();
    }
    use std::os::windows::fs::MetadataExt;
    let data = launch.profile_dir()?;
    for path in data.ancestors().take(4) {
        let meta = std::fs::symlink_metadata(path)?;
        if !meta.is_dir()
            || meta.file_attributes() & (FILE_ATTRIBUTE_ENCRYPTED | FILE_ATTRIBUTE_REPARSE_POINT)
                != FILE_ATTRIBUTE_ENCRYPTED
        {
            return Err("Windows encryption is required".into());
        }
    }
    let target = Parent {
        window: parent,
        pid,
        first: rect(&init).ok_or("Invalid bounds")?,
        origin: url.origin().ascii_serialization(),
        signin,
    };
    if !talaria_servo::set_site(url, test) || TARGET.set(target).is_err() {
        return Err("One site per host".into());
    }
    Ok(launch)
}
pub fn attach(attr: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    let Some(target) = TARGET.get() else {
        return attr;
    };
    if !parent_ok(target.window, target.pid) {
        std::process::exit(2)
    }
    let parent = RawWindowHandle::Win32(Win32WindowHandle::new(target.window));
    let area = target.first;
    // SAFETY: the live parent belongs to the identified host process. Workshop
    // keeps it alive until close. Windows also destroys children with a parent.
    unsafe { attr.with_parent_window(Some(parent)) }
        .with_transparent(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_position(dpi::PhysicalPosition::new(area.left, area.top))
        .with_inner_size(dpi::PhysicalSize::new(
            area.width as u32,
            area.height as u32,
        ))
}
pub fn origin(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|page| {
            matches!(page.scheme(), "https" | "http").then(|| page.origin().ascii_serialization())
        })
        .or_else(|| TARGET.get().map(|t| t.origin.clone()))
        .unwrap_or_default()
}
pub fn setup_chrome(w: &MainWindow, data: &std::path::Path) {
    // A single preference stored in this browser profile. No hostnames,
    // page history or session information goes to the parent UI.
    let disabled = data.join("adblock-disabled-v1");
    let enabled = !disabled.exists();
    talaria_servo::set_filtering(enabled);
    w.set_filtering(enabled);
    w.set_workshop_origin(origin("").into());
    let weak = w.as_weak();
    w.on_toggle_filtering(move || {
        let Some(win) = weak.upgrade() else { return };
        let enabled = !talaria_servo::filtering();
        let saved = if enabled {
            std::fs::remove_file(&disabled).is_ok() || !disabled.exists()
        } else {
            std::fs::File::create_new(&disabled).is_ok()
        };
        if saved {
            talaria_servo::set_filtering(enabled);
            win.set_filtering(enabled);
            win.set_session_error("".into());
        } else {
            win.set_session_error(
                "Could not save the ad blocker setting in this site profile.".into(),
            );
        }
    });
}
pub fn painted() {
    if active() && !PAINTED.swap(true, Ordering::AcqRel) {
        note("paint")
    }
}
pub fn load(state: &LoadState, link: &str) {
    let Some(target) = TARGET.get() else { return };
    let phase = match state {
        LoadState::Loading => "loading",
        LoadState::Loaded if link.split(['?', '#']).next() == Some(target.signin.as_str()) => {
            "form"
        }
        LoadState::Loaded => "page",
        LoadState::Failed { .. } => "failed",
        _ => return,
    };
    if let Ok(mut last) = LAST.get_or_init(|| std::sync::Mutex::new("")).lock()
        && phase != *last
    {
        *last = phase;
        note(phase)
    }
}
pub fn configure(window: &MainWindow, close: Rc<Cell<bool>>) -> slint::Timer {
    let target = TARGET.get().unwrap();
    let w = window.as_weak();
    let (tx, rx) = mpsc::sync_channel::<Rect>(4);
    std::thread::spawn(move || {
        let mut stream = io::stdin().lock();
        while let Some(s) = line(&mut stream) {
            let Ok(v) = serde_json::from_str::<Value>(&s) else {
                break;
            };
            let Some(r) = rect(&v) else { break };
            if tx.send(r).is_err() {
                break;
            }
        }
    });
    let mut area = target.first;
    let mut place = true;
    let mut checked = false;
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(80),
        move || {
            let Some(w) = w.upgrade() else { return };
            if talaria_servo::site_blocked() {
                note("blocked")
            }
            if !parent_ok(target.window, target.pid) {
                close.set(true);
                return;
            }
            loop {
                match rx.try_recv() {
                    Ok(new) => {
                        area = new;
                        place = true
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        close.set(true);
                        return;
                    }
                }
            }
            if place {
                w.window().with_winit_window(|win| {
                    let Ok(handle) = win.window_handle() else {
                        return;
                    };
                    let RawWindowHandle::Win32(h) = handle.as_raw() else {
                        return;
                    };
                    let hwnd = h.hwnd.get() as _;
                    // SAFETY: both handles are live. This moves only our own
                    // native child inside its verified parent, never another app.
                    let attached = unsafe {
                        GetParent(hwnd) == target.window.get() as _
                            && SetWindowPos(
                                hwnd,
                                std::ptr::null_mut(),
                                area.left,
                                area.top,
                                area.width,
                                area.height,
                                SWP_NOACTIVATE | SWP_NOZORDER,
                            ) != 0
                    };
                    if attached {
                        place = false;
                        if !checked {
                            note("attached");
                            checked = true
                        } else {
                            note("sized")
                        }
                    } else {
                        close.set(true)
                    }
                });
            }
        },
    );
    timer
}
