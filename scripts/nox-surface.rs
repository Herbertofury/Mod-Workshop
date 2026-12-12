//! Workshop-only transport over a private inherited pipe. Built in the verified
//! Hermes application. Noxviola owns the browser session, tabs, engine and lock.
use super::{dispatch_pending_commands, session};
use noxviola_core::host::{HostLaunch, child_directory};
use serde_json::{Value, json};
use servo::{
    DeviceIntPoint, DeviceIntRect, DeviceIntSize, RenderingContext, SoftwareRenderingContext,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    error::Error,
    ffi::OsStr,
    io::{self, BufRead, Read, Write},
    rc::Rc,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use talaria_core::{
    BrowserCommand as Command, BrowserController, KeyLocation, KeyState, KeyboardInput,
    KeyboardModifiers, LoadState, PointerButton, PointerButtonAction, TabId, WebView,
};
use talaria_servo::{EventLoopWaker, NEW_TAB_URL, ServoRuntime, ServoWebView, ViewportSize};
use url::Url;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX_TABS: usize = 16;
fn send(writer: &mut impl Write, msg: Value, pixels: &[u8]) -> Result<()> {
    let header = serde_json::to_vec(&msg)?;
    if header.len() > 256 * 1024 || pixels.len() > 2560 * 1600 * 4 {
        return Err("Frame budget exceeded".into());
    }
    writer.write_all(b"MWP1")?;
    writer.write_all(&(header.len() as u32).to_le_bytes())?;
    writer.write_all(&(pixels.len() as u32).to_le_bytes())?;
    writer.write_all(&header)?;
    writer.write_all(pixels)?;
    writer.flush()?;
    Ok(())
}
fn read_line(input: &mut impl BufRead) -> Result<String> {
    let mut line = String::new();
    input.take(16385).read_line(&mut line)?;
    if line.len() > 16384 || !line.ends_with('\n') {
        return Err("Closed control pipe".into());
    }
    Ok(line)
}
fn clamp_width(n: u64) -> u32 {
    n.clamp(240, 2560) as u32
}
fn clamp_height(n: u64) -> u32 {
    n.clamp(160, 1600) as u32
}
fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or_default().clamp(-1e5, 1e5) as f32
}
fn input(v: &Value) -> Option<Command> {
    let x = number(&v["x"]);
    let y = number(&v["y"]);
    let flag = |k: &str| v[k].as_bool() == Some(true);
    Some(match v["op"].as_str()? {
        "move" => Command::PointerMoved { x, y },
        "down" | "up" => Command::PointerButton {
            action: if v["op"] == "down" {
                PointerButtonAction::Down
            } else {
                PointerButtonAction::Up
            },
            button: match v["button"].as_str() {
                Some("right") => PointerButton::Right,
                Some("middle") => PointerButton::Middle,
                _ => PointerButton::Left,
            },
            x,
            y,
        },
        "scroll" => Command::Scrolled {
            x,
            y,
            delta_x: number(&v["dx"]),
            delta_y: number(&v["dy"]),
        },
        "focus" => Command::FocusChanged {
            focused: flag("focused"),
        },
        "key" => Command::KeyboardInput(KeyboardInput {
            state: if flag("down") {
                KeyState::Down
            } else {
                KeyState::Up
            },
            key: v["key"].as_str()?.chars().take(64).collect(),
            code: v["code"].as_str()?.chars().take(36).collect(),
            location: KeyLocation::Standard,
            repeat: flag("repeat"),
            is_composing: false,
            modifiers: KeyboardModifiers {
                control: flag("ctrl"),
                alt: flag("alt"),
                meta: flag("meta"),
                shift: flag("shift"),
            },
        }),
        "back" => Command::GoBack,
        "forward" => Command::GoForward,
        "reload" => Command::Reload,
        _ => return None,
    })
}
pub(crate) fn fixture_site(url: &Url) -> bool {
    talaria_servo::workshop_public_url(url, true)
}
fn safe_url(value: &str, fixture: bool) -> bool {
    value.len() <= 2048
        && Url::parse(value).is_ok_and(|u| talaria_servo::workshop_public_url(&u, fixture))
}
fn snapshot(controller: &BrowserController, fixture: bool) -> noxviola_core::Session {
    let mut session = controller.session_snapshot();
    for tab in &mut session.tabs {
        if !safe_url(&tab.url, fixture) {
            tab.url.clear();
            tab.title.clear();
        }
        tab.title = tab
            .title
            .chars()
            .filter(|ch| !ch.is_control())
            .take(200)
            .collect();
    }
    session
}
fn state(controller: &BrowserController, fixture: bool) -> Value {
    let tabs=controller.tabs().map(|tab|{
        let s=tab.state();
        let allowed=safe_url(s.url(),fixture);
        let url=if allowed{s.url()}else{""};
        let title=if allowed{s.page_title().chars().filter(|c|!c.is_control()).take(140).collect::<String>()}else{"Public preview".into()};
        let phase=match s.load_state(){LoadState::Idle=>"idle",LoadState::Loading=>"loading",LoadState::Loaded=>"ready",LoadState::Failed{..}=>"failed"};
        json!({"id":tab.id().value(),"url":url,"title":title,"phase":phase,"back":s.can_go_back(),"forward":s.can_go_forward()})
    }).collect::<Vec<_>>();
    json!({"type":"tabs","active":controller.active_tab_id().value(),"tabs":tabs})
}
pub fn run(fixture: bool) -> Result<()> {
    let (launch, init) = {
        let mut input = io::stdin().lock();
        let launch = HostLaunch::read_from(read_line(&mut input)?.as_bytes())?;
        let init: Value = serde_json::from_str(&read_line(&mut input)?)?;
        (launch, init)
    };
    if launch.consumer != "mod-workshop"
        || !safe_url(&launch.url, fixture)
        || (fixture && launch.profile != "self-test")
        || (!fixture && !launch.profile.starts_with("studio-"))
    {
        return Err("Invalid Workshop surface launch".into());
    }
    talaria_servo::set_filtering(init["filtering"] != false);
    let data = launch.profile_dir()?;
    let (mut restored, storage) = session::SessionStore::open_at(&data)?;
    let engine = child_directory(&data, OsStr::new("engine"))?;
    restored.tabs.retain(|tab| safe_url(&tab.url, fixture));
    restored.tabs.truncate(MAX_TABS);
    if !restored
        .tabs
        .iter()
        .any(|t| Some(t.id.as_str()) == restored.active_id.as_deref())
    {
        restored.active_id = restored.tabs.first().map(|t| t.id.clone());
    }
    let mut controller = BrowserController::from_session(restored)?;
    // New visits preserve previous tabs. Restoration alone avoids re-opening the start page.
    if controller.state().url().is_empty() {
        controller.handle_event(
            controller.active_tab_id(),
            talaria_core::BrowserEvent::AddressChanged { url: launch.url },
        );
    } else if init["restore"] != true {
        let matching = controller
            .tabs()
            .find(|t| t.state().url() == launch.url)
            .map(|t| t.id());
        if let Some(id) = matching {
            controller.select_tab(id);
        } else if controller.tabs().len() < MAX_TABS {
            controller.open_tab_with_url(&launch.url)?;
        } else {
            return Err("Close a preview tab first".into());
        }
    }
    let controller = RefCell::new(controller);
    let root = thread::current();
    let wake = root.clone();
    let waker = EventLoopWaker::new(move || wake.unpark());
    let (sender, rx) = mpsc::sync_channel::<Value>(128);
    thread::spawn(move || {
        let mut r = io::stdin().lock();
        while let Ok(line) = read_line(&mut r) {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                break;
            };
            if sender.send(msg).is_err() {
                break;
            }
            root.unpark();
        }
        drop(sender);
        root.unpark();
    });
    let mut out = io::stdout().lock();
    let mut width = clamp_width(init["width"].as_u64().unwrap_or(960));
    let mut height = clamp_height(init["height"].as_u64().unwrap_or(650));
    let context = Rc::new(
        SoftwareRenderingContext::new(dpi::PhysicalSize::new(width, height))
            .map_err(|e| format!("Rendering context: {e:?}"))?,
    );
    let runtime = ServoRuntime::new(waker, engine);
    let mut views = HashMap::<TabId, ServoWebView>::new();
    let (events, received) = mpsc::channel::<talaria_core::TabEvent>();
    let mut last = None;
    let mut dirty = true;
    let mut zoom = 1.0f32;
    let mut shown = true;
    let mut paint_at = Instant::now();
    let mut save_at = Instant::now();
    let mut saved = 0u64;
    let mut resize = true;
    let mut waiting = false;
    'life: loop {
        runtime.spin_event_loop();
        for event in received.try_iter() {
            let id = event.tab_id();
            dirty |= controller.borrow_mut().handle_event(id, event.into_event());
        }
        for _ in 0..96 {
            let v = match rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break 'life,
            };
            let operation = v["op"].as_str().unwrap_or_default();
            let mut tabs = controller.borrow_mut();
            let id = TabId::new(v["id"].as_u64().unwrap_or(0));
            match operation {
                "exit" => break 'life,
                "filters" => {
                    if let Some(on) = v["value"].as_bool() {
                        talaria_servo::set_filtering(on)
                    }
                }
                "resize" => {
                    let size = (
                        clamp_width(v["width"].as_u64().unwrap_or(960)),
                        clamp_height(v["height"].as_u64().unwrap_or(650)),
                    );
                    if size != (width, height) {
                        (width, height) = size;
                        resize = true;
                    }
                }
                "zoom" => {
                    zoom = number(&v["scale"]).clamp(0.5, 3.);
                    resize = true;
                }
                "shown" => {
                    shown = v["value"] == true;
                }
                "open" | "visit" => {
                    let u = v["url"].as_str().unwrap_or_default();
                    if !safe_url(u, fixture) {
                        continue;
                    }
                    shown = true;
                    if operation == "open" {
                        if tabs.tabs().len() >= MAX_TABS {
                            send(&mut out, json!({"type":"limit"}), &[])?;
                            continue;
                        }
                        tabs.open_tab_with_url(u)?;
                    } else {
                        tabs.queue_navigation(u)?
                    }
                    dirty = true;
                }
                "select" => {
                    shown = true;
                    dirty |= tabs.select_tab(id)
                }
                "close" => dirty |= tabs.close_tab(id),
                "stop" => {
                    let active = tabs.active_tab_id();
                    views.remove(&active);
                    last = None;
                    shown = false;
                    dirty = true;
                }
                _ => {
                    if matches!(operation, "reload" | "back" | "forward") {
                        shown = true
                    }
                    if let Some(cmd) = input(&v) {
                        tabs.queue_command(cmd)
                    }
                }
            }
        }
        let active = controller.borrow().active_tab_id();
        views.retain(|id, _| controller.borrow().tabs().any(|tab| tab.id() == *id));
        let desired = shown.then_some(active);
        if last != desired {
            if let Some(previous) = last.and_then(|id| views.get_mut(&id)) {
                previous.set_focus(false)?;
                previous.hide();
            }
            if shown {
                if let std::collections::hash_map::Entry::Vacant(slot) = views.entry(active) {
                    let tabs = controller.borrow();
                    let u = tabs.state().url();
                    let u = if safe_url(u, fixture) { u } else { NEW_TAB_URL };
                    slot.insert(runtime.create_web_view(
                        context.clone(),
                        u,
                        1.0,
                        active,
                        events.clone(),
                    )?);
                }
                if let Some(view) = views.get_mut(&active) {
                    view.show();
                    view.set_focus(true)?;
                }
                resize = true;
            }
            last = desired;
        }
        if shown
            && resize
            && let Some(view) = views.get(&active)
        {
            view.set_scale_factor(zoom);
            view.resize(ViewportSize::new(width, height).ok_or("Empty viewport")?);
            resize = false;
        }
        let pending = dispatch_pending_commands(&controller, &mut views)
            .map_err(|_| "View command failed")?;
        if dirty {
            send(&mut out, state(&controller.borrow(), fixture), &[])?;
            dirty = false;
        }
        for result in storage.results.try_iter() {
            waiting = false;
            if result.result.is_err() {
                send(&mut out, json!({"type":"save-error"}), &[])?;
            } else {
                saved = result.revision;
            }
        }
        let revision = controller.borrow().session_revision();
        if !waiting && saved != revision && save_at.elapsed() > Duration::from_millis(750) {
            let session = snapshot(&controller.borrow(), fixture);
            storage
                .sender()
                .send(session::Message::Save { session, revision })
                .map_err(|_| "Storage unavailable")?;
            waiting = true;
            save_at = Instant::now();
        }
        let now = Instant::now();
        if shown
            && now >= paint_at
            && let Some(view) = views.get(&active)
            && view.paint_if_available()
        {
            let rect = DeviceIntRect::from_origin_and_size(
                DeviceIntPoint::zero(),
                DeviceIntSize::new(width as i32, height as i32),
            );
            if let Some(image) = context.read_to_image(rect) {
                send(
                    &mut out,
                    json!({"type":"frame","id":active.value(),"width":width,"height":height}),
                    image.as_raw(),
                )?;
            }
            paint_at = now + Duration::from_millis(50);
        }
        if !pending {
            let sleep = paint_at
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::from_millis(150));
            thread::park_timeout(sleep);
        }
    }
    let end = snapshot(&controller.borrow(), fixture);
    views.clear();
    drop(runtime);
    drop(context);
    storage.finish(Some(end))?;
    Ok(())
}
