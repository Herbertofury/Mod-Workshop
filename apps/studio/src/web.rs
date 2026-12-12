//! Workshop panels and commands. Renderer and browser storage remain in
//! the separately pinned Noxviola host. No broker endpoint receives pixels.
use super::*;
use mw_sdk::browser::{
    dock::{self, Action, Event, PageIndex, Surface, Tabs},
    public_page,
};
use std::{cell::Cell, rc::Rc, sync::mpsc};
type Area = Rc<Cell<Bounds<Pixels>>>;
type Writer = mpsc::Sender<(String, PageIndex)>;
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct WebLayout {
    pub(crate) split: bool,
    horizontal: bool,
    profiles: [String; 2],
    filtering: bool,
    open: [bool; 2],
    scale: [f32; 2],
    vertical: bool,
    assets: bool,
}
impl Default for WebLayout {
    fn default() -> Self {
        Self {
            split: false,
            horizontal: false,
            filtering: true,
            profiles: ["assets".into(), "reference".into()],
            open: [false; 2],
            scale: [1.; 2],
            vertical: false,
            assets: false,
        }
    }
}
struct Pane {
    handle: Option<Surface>,
    url: Entity<InputState>,
    profile: Entity<InputState>,
    focus: FocusHandle,
    bounds: Area,
    epoch: u64,
    label: String,
    state: Option<Tabs>,
    frame: Option<Arc<RenderImage>>,
    page_size: (u32, u32),
    index: PageIndex,
    persist: bool,
    stopped: bool,
    visited: String,
    sync_url: Option<String>,
    frames: u64,
    index_open: bool,
}
impl Pane {
    fn new(i: usize, layout: &WebLayout, w: &mut Window, cx: &mut C) -> Self {
        let url = input(w, cx, "Public HTTPS page", String::new());
        cx.subscribe_in(&url, w, move |s, field, e: &InputEvent, w, cx| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                let url = field.read(cx).value().trim().to_string();
                s.open_page(i, &url, false, false);
                s.browser.panes[i].focus.focus(w, cx);
                cx.notify();
            }
        })
        .detach();
        let profile = input(w, cx, "Profile", layout.profiles[i].clone());
        Self {
            handle: None,
            url,
            profile,
            focus: cx.focus_handle(),
            bounds: Rc::default(),
            epoch: 0,
            label: "Choose a public listing or enter an address".into(),
            state: None,
            frame: None,
            page_size: (1024, 620),
            index: PageIndex::default(),
            persist: false,
            stopped: false,
            visited: String::new(),
            sync_url: None,
            frames: 0,
            index_open: false,
        }
    }
    fn current(&self) -> Option<&dock::Tab> {
        self.state.as_ref()?.current()
    }
    fn page(&self) -> String {
        self.current().map(|t| t.url.clone()).unwrap_or_default()
    }
    fn send(&self, action: Action<'_>) {
        if let Some(h) = &self.handle {
            let _ = h.send(action);
        }
    }
    fn coord(&self, pt: Point<Pixels>) -> (f32, f32) {
        let a = self.bounds.get();
        let f = |x: Pixels| f32::from(x);
        (
            f(pt.x - a.origin.x) * self.page_size.0 as f32 / f(a.size.width).max(1.),
            f(pt.y - a.origin.y) * self.page_size.1 as f32 / f(a.size.height).max(1.),
        )
    }
    fn clear(&mut self, cx: &mut C) {
        if let Some(img) = self.frame.take() {
            cx.drop_image(img, None);
        }
    }
}
pub struct Web {
    panes: [Pane; 2],
    retiring: Vec<Surface>,
    active: usize,
    edit_profiles: bool,
    save: Option<Writer>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Web {
    pub fn new(layout: &WebLayout, w: &mut Window, cx: &mut C, tx: Sender) -> Self {
        let (save, rx) = mpsc::channel::<(String, PageIndex)>();
        let worker = std::thread::spawn(move || {
            for (profile, index) in rx {
                if index.save(&profile).is_err() {
                    let _ = tx.try_send(Box::new(|s, _| {
                        s.status = "Could not update the encrypted page list".into()
                    }));
                }
            }
        });
        Self {
            panes: std::array::from_fn(|i| Pane::new(i, layout, w, cx)),
            retiring: vec![],
            active: 0,
            edit_profiles: false,
            save: Some(save),
            worker: Some(worker),
        }
    }
    pub fn check(&self, i: usize) -> (u64, usize, bool) {
        let a = &self.panes[i];
        (
            a.frames,
            a.state.as_ref().map_or(0, |v| v.tabs.len()),
            a.current()
                .is_some_and(|t| t.phase == "ready" && t.title == "Example Domain"),
        )
    }
    fn store(&self, i: usize, profile: &str) {
        if self.panes[i].persist
            && let Some(tx) = &self.save
        {
            let _ = tx.send((profile.to_owned(), self.panes[i].index.clone()));
        }
    }
}
impl Drop for Web {
    fn drop(&mut self) {
        for pane in &mut self.panes {
            if let Some(mut handle) = pane.handle.take() {
                handle.begin_close();
                self.retiring.push(handle);
            }
        }
        self.save.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
pub(super) fn surface_check() -> bool {
    std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-browser"))
}
fn normalize(value: &str) -> Result<String> {
    let raw = value.trim();
    if raw.is_empty() {
        return Err("Enter a public site address".into());
    }
    let addr = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("https://{raw}")
    };
    public_page(&addr)
}
impl Studio {
    pub fn web_visible(&mut self, on: bool) {
        for (i, p) in self.browser.panes.iter().enumerate() {
            p.send(Action::Visible(
                on && (i == 0 || self.l.web.split) && !p.stopped,
            ));
        }
    }
    pub fn close_test_panes(&mut self, cx: &mut C) {
        for i in [0, 1] {
            self.close_web(i, cx)
        }
    }
    pub fn busy_closing(&self) -> bool {
        self.browser.retiring.iter().any(|h| !h.finished())
    }
    pub fn restore_web(&mut self) {
        for i in 0..if self.l.web.split { 2 } else { 1 } {
            if self.l.web.open[i] && self.browser.panes[i].handle.is_none() {
                self.open_page(i, "https://example.com/", false, true);
            }
        }
    }
    pub(super) fn show_page(&mut self, url: &str, w: &mut Window, cx: &mut C) {
        let i = self.browser.active;
        if !self.browser_showing() {
            self.snapshot_tab();
            self.desk.stop_play();
            if self.l.tab == Tab::Accounts {
                self.section(Section::Websites, w, cx);
            }
            self.l.tab = Tab::Browser;
            self.preview(false, cx);
            self.web_visible(true);
        }
        self.open_page(i, url, true, false);
        self.save();
        cx.notify()
    }
    fn close_web(&mut self, i: usize, cx: &mut C) {
        let pane = &mut self.browser.panes[i];
        if let Some(mut handle) = pane.handle.take() {
            handle.begin_close();
            self.browser.retiring.push(handle);
        }
        self.browser.retiring.retain(|h| !h.finished());
        pane.epoch += 1;
        pane.clear(cx);
        pane.state = None;
        pane.stopped = false;
        pane.visited.clear();
        pane.persist = false;
        pane.label = "Preview closed  ·  Reopen to restore the last workspace".into();
        pane.index = Default::default();
        pane.sync_url = Some(String::new());
        self.l.web.open[i] = false;
        self.save();
    }
    pub(crate) fn open_page(&mut self, i: usize, url: &str, new_tab: bool, restore: bool) {
        self.browser.active = i;
        let url = match normalize(url) {
            Ok(u) => u,
            Err(e) => {
                self.browser.panes[i].label = e.clone();
                self.status = e;
                return;
            }
        };
        let profile = self.l.web.profiles[i].clone();
        let pane = &mut self.browser.panes[i];
        pane.stopped = false;
        pane.index_open = false;
        pane.sync_url = Some(url.clone());
        pane.label = "Starting Noxviola…".into();
        if let Some(h) = &pane.handle
            && !h.finished()
        {
            let _ = h.send(Action::Visible(true));
            pane.label = match h.send(Action::Navigate(&url, new_tab)) {
                Ok(()) => "Loading…".into(),
                Err(e) => e,
            };
            return;
        }
        pane.epoch += 1;
        let epoch = pane.epoch;
        let tx = self.tx.clone();
        let local = profile.clone();
        let pending = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handle = Surface::open_with_filters(
            &url,
            &profile,
            pane.page_size,
            restore,
            self.l.web.filtering,
            move |event| {
                let index =
                    if matches!(event, Event::Online { persistent: true }) && !surface_check() {
                        Some(PageIndex::load(&local))
                    } else {
                        None
                    };
                let mut frame = None;
                let event = match event {
                    Event::Frame { tab, mut pixels } => {
                        if pending.swap(true, std::sync::atomic::Ordering::AcqRel) {
                            return;
                        }
                        for p in pixels.as_chunks_mut::<4>().0 {
                            p.swap(0, 2);
                        }
                        frame = Some((
                            tab,
                            Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
                        ));
                        None
                    }
                    evt => Some(evt),
                };
                // Never wait on the foreground thread, even during shutdown.
                let queued = frame.is_some();
                let sent = pending.clone();
                let result = tx.try_send(Box::new(move |s, cx| {
                    if queued {
                        sent.store(false, std::sync::atomic::Ordering::Release);
                    }
                    let pane = &mut s.browser.panes[i];
                    if pane.epoch != epoch {
                        return;
                    }
                    if let Some((tab, img)) = frame {
                        if pane.current().is_some_and(|t| t.id == tab) && !pane.stopped {
                            pane.clear(cx);
                            pane.frame = Some(img);
                            pane.frames += 1;
                        }
                        return;
                    }
                    match event {
                        Some(Event::Tabs(tabs)) => {
                            if pane.current().map(|t| t.id) != Some(tabs.active) {
                                pane.clear(cx)
                            }
                            pane.state = Some(tabs);
                            let url = pane.page();
                            if !url.is_empty() && pane.visited != url {
                                pane.visited = url.clone();
                                pane.sync_url = Some(url.clone());
                            }
                            pane.label = match pane.current().map(|t| t.phase.as_str()) {
                                Some("ready") => "Loaded",
                                Some("failed") => "Could not render this page",
                                _ => "Loading…",
                            }
                            .into();
                            if pane.label == "Loaded" && pane.index.visit(&url) {
                                s.browser.store(i, &s.l.web.profiles[i])
                            }
                        }
                        Some(Event::Online { persistent }) => {
                            if let Some(Ok(index)) = index {
                                pane.index = index;
                                pane.persist = persistent;
                            }
                            pane.send(Action::Zoom(s.l.web.scale[i]));
                        }
                        Some(Event::Notice(message)) => pane.label = message.into(),
                        Some(Event::Stopped(status)) => {
                            pane.label = status.err().unwrap_or_else(|| "Preview closed".into());
                            pane.clear(cx);
                            pane.state = None;
                            pane.handle = None;
                        }
                        _ => {}
                    }
                }));
                if queued && result.is_err() {
                    pending.store(false, std::sync::atomic::Ordering::Release);
                }
            },
        );
        match handle {
            Ok(handle) => {
                pane.handle = Some(handle);
                self.l.web.open[i] = true;
                self.save()
            }
            Err(e) => pane.label = e,
        }
    }

    fn web_zoom(&mut self, i: usize, delta: f32) {
        let scale = &mut self.l.web.scale[i];
        *scale = if delta == 0. {
            1.
        } else {
            (*scale + delta).clamp(0.5, 3.)
        };
        self.browser.panes[i].send(Action::Zoom(*scale));
        self.save()
    }
    fn web_mark(&mut self, i: usize, pin: bool) {
        let pane = &mut self.browser.panes[i];
        let page = pane.page();
        pane.label = match pane.index.toggle(&page, pin) {
            Ok(true) if pin => "Pinned to this profile".into(),
            Ok(true) => "Bookmarked".into(),
            Ok(false) => "Removed".into(),
            Err(e) => e,
        };
        self.browser.store(i, &self.l.web.profiles[i])
    }
    fn web_goto_asset(&mut self, i: usize, w: &mut Window, cx: &mut C) {
        let url = self.browser.panes[i].page();
        if let Ok((provider, _)) = online::identify_url(&url) {
            self.l.provider = provider;
            self.l.last_discovery = url;
            self.tab(Tab::Discover, w, cx);
        }
    }
    fn web_command(&mut self, i: usize, cmd: &str, w: &mut Window, cx: &mut C) {
        self.browser.active = i;
        let p = &mut self.browser.panes[i];
        match cmd {
            "close" => {
                if let Some(state) = &p.state
                    && state.tabs.len() > 1
                {
                    if p.index.pins.contains(&p.page()) {
                        p.label = "Unpin this page to close its tab".into();
                    } else {
                        p.send(Action::Close(state.active));
                    }
                } else {
                    self.close_web(i, cx)
                }
            }
            "address" => p.url.update(cx, |a, cx| a.focus(w, cx)),
            "back" => p.send(Action::Back),
            "forward" => p.send(Action::Forward),
            "reload" => {
                p.stopped = false;
                p.send(Action::Visible(true));
                p.send(Action::Reload);
            }
            "stop" => {
                p.stopped = true;
                p.label = "Stopped".into();
                p.send(Action::Stop);
            }
            "zoom-up" => self.web_zoom(i, 0.1),
            "zoom-down" => self.web_zoom(i, -0.1),
            "reset" => self.web_zoom(i, 0.),
            "pin" => self.web_mark(i, true),
            "bookmark" => self.web_mark(i, false),
            "index" => p.index_open = !p.index_open,
            "open" => {
                let url = p.url.read(cx).value().trim().to_string();
                self.open_page(i, &url, false, false);
            }
            "new" => {
                let url = p.url.read(cx).value().trim().to_string();
                if !url.is_empty() {
                    self.open_page(i, &url, true, false);
                }
                self.browser.panes[i].url.update(cx, |a, cx| a.focus(w, cx))
            }
            "restore" => self.open_page(i, "https://example.com/", false, true),
            "account" => self.tab(Tab::Accounts, w, cx),
            "asset" => self.web_goto_asset(i, w, cx),
            "outside" => {
                if let Ok(url) = public_page(&p.page()) {
                    cx.open_url(&url)
                }
            }
            "window" => {
                let page = p.page();
                self.browse(&page);
            }
            "done" => self.close_web(i, cx),
            "apply-profile" => {
                let id = p.profile.read(cx).value().trim().to_owned();
                if let Err(e) = dock::validate_profile(&id) {
                    p.label = e;
                    return;
                }
                if id == self.l.web.profiles[1 - i] {
                    p.label = "Choose a different profile for this pane".into();
                    return;
                }
                if id != self.l.web.profiles[i] {
                    self.close_web(i, cx);
                    self.l.web.profiles[i] = id;
                    self.save();
                    self.browser.panes[i].label = "Open a site or restore this profile".into()
                }
            }
            _ => {}
        }
        cx.notify()
    }
    pub fn web_key(
        &mut self,
        k: &Keystroke,
        down: bool,
        repeat: bool,
        w: &mut Window,
        cx: &mut C,
    ) -> bool {
        if !self.browser_showing() {
            return false;
        }
        let i = self.browser.active;
        let p = &self.browser.panes[i];
        if self.l.tab != Tab::Browser
            && !p.focus.is_focused(w)
            && !(down && (k.modifiers.control || k.modifiers.platform) && k.key == "l")
        {
            return false;
        }
        if down {
            let accel = k.modifiers.control || k.modifiers.platform;
            let cmd = match k.key.as_str() {
                "f11" => {
                    w.toggle_fullscreen();
                    return true;
                }
                "l" if accel => "address",
                "t" if accel => "new",
                "w" if accel => "close",
                "r" if accel => "reload",
                "d" if accel => "bookmark",
                "h" if accel => "index",
                "0" if accel => "reset",
                "-" if accel => "zoom-down",
                "+" | "=" if accel => "zoom-up",
                "left" if k.modifiers.alt => "back",
                "right" if k.modifiers.alt => "forward",
                _ => "",
            };
            if !cmd.is_empty() {
                self.web_command(i, cmd, w, cx);
                return true;
            }
            if accel && matches!(k.key.as_str(), "1" | "2" | "k") {
                return false;
            }
        }
        if !p.focus.is_focused(w) {
            return false;
        }
        let raw = k.key_char.as_deref().unwrap_or(&k.key);
        let logical = match k.key.as_str() {
            "escape" => "Escape",
            "backspace" => "Backspace",
            "delete" => "Delete",
            "enter" => "Enter",
            "space" => " ",
            "tab" => "Tab",
            "left" => "ArrowLeft",
            "right" => "ArrowRight",
            "up" => "ArrowUp",
            "down" => "ArrowDown",
            "pageup" => "PageUp",
            "pagedown" => "PageDown",
            "home" => "Home",
            "end" => "End",
            _ => raw,
        };
        let code = match k.key.as_str() {
            "space" => "Space".to_owned(),
            key if key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() => {
                format!("Key{}", key.to_ascii_uppercase())
            }
            key if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => format!("Digit{key}"),
            _ => logical.to_owned(),
        };
        p.send(Action::Key {
            down,
            key: logical,
            code: &code,
            ctrl: k.modifiers.control,
            alt: k.modifiers.alt,
            meta: k.modifiers.platform,
            shift: k.modifiers.shift,
            repeat,
        });
        true
    }
    pub(super) fn web_panel(&mut self, w: &mut Window, cx: &mut C, width: f32) -> AnyElement {
        let mut controls = row()
            .px(px(14.))
            .h(px(43.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(LINE))
            .child(glyph("globe").text_color(rgb(GOLD)))
            .child(line("Noxviola").font_weight(FontWeight::SEMIBOLD))
            .child(
                small(if width > 1000. {
                    "Public preview  ·  Sign in through Accounts"
                } else {
                    ""
                })
                .flex_1(),
            )
            .child(button(
                cx,
                "toggle-web-filtering",
                "shield",
                if width < 650. {
                    ""
                } else if self.l.web.filtering {
                    "Ad block on"
                } else {
                    "Ad block off"
                },
                self.l.web.filtering,
                |s, _, _| {
                    let on = !s.l.web.filtering;
                    s.l.web.filtering = on;
                    for p in &s.browser.panes {
                        p.send(Action::Filters(on));
                    }
                    s.status = if on {
                        "Brave network filters on  ·  Reload to recheck the page"
                    } else {
                        "Brave network filters paused  ·  Reload to recheck the page"
                    }
                    .into();
                    s.save()
                },
            ));
        controls = controls
            .child(button(
                cx,
                "profile-edit",
                "user-round",
                if width < 650. { "" } else { "Profiles" },
                self.browser.edit_profiles,
                |s, _, _| s.browser.edit_profiles = !s.browser.edit_profiles,
            ))
            .child(button(
                cx,
                "browser-vertical",
                "panel-left",
                if width > 1100. { "Side tabs" } else { "" },
                self.l.web.vertical,
                |s, _, _| {
                    s.l.web.vertical = !s.l.web.vertical;
                    s.save()
                },
            ))
            .child(button(
                cx,
                "split-web",
                "columns-2",
                if width < 650. { "" } else { "Split" },
                self.l.web.split,
                |s, _, _| {
                    s.l.web.split = !s.l.web.split;
                    if !s.l.web.split {
                        s.browser.active = 0;
                    }
                    s.web_visible(true);
                    s.restore_web();
                    s.save();
                },
            ));
        if self.l.web.split {
            controls = controls.child(button(
                cx,
                "split-axis",
                "rows-2",
                "",
                self.l.web.horizontal,
                |s, _, _| {
                    s.l.web.horizontal = !s.l.web.horizontal;
                    s.save()
                },
            ))
        }
        if self.l.tab == Tab::Browser {
            controls = controls.child(button(
                cx,
                "web-library",
                "library",
                "Assets",
                self.l.web.assets,
                |s, _, _| {
                    s.l.web.assets = !s.l.web.assets;
                    s.save()
                },
            ));
        }
        let assets = self.l.web.assets && self.l.tab == Tab::Browser;
        let mut body = row().items_stretch().gap(px(2.)).min_h_0().flex_1();
        let available = width - if assets { 265. } else { 0. };
        let stacked = self.l.web.split && (self.l.web.horizontal || available < 970.);
        let mut pages = if stacked {
            col()
        } else {
            row().items_stretch().min_w_0().min_h_0()
        };
        let narrow = if self.l.web.split && !stacked {
            available / 2.
        } else {
            available
        };
        for i in 0..if self.l.web.split { 2 } else { 1 } {
            pages = pages.child(self.web_pane(i, w, cx, narrow));
        }
        body = body.child(pages.flex_1());
        if assets {
            let mut strip = panel().border_l_1().w(px(265.)).px(px(12.)).child(
                row()
                    .h(px(40.))
                    .child(label("LIBRARY"))
                    .child(spacer())
                    .child(small(format!("{} assets", self.local.len()))),
            );
            let n = self.local.len();
            strip = strip.child(
                uniform_list(
                    "browser-asset-links",
                    n,
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|j| {
                                let item = s.local[j].clone();
                                let url = item.url().to_owned();
                                let id = item.key();
                                let mut r = row()
                                    .w_full()
                                    .h(px(58.))
                                    .border_b_1()
                                    .border_color(rgb(LINE))
                                    .child(div().size(px(44.)).child(s.picture(&item)))
                                    .child(
                                        col()
                                            .flex_1()
                                            .child(line(item.name().to_owned()))
                                            .child(s.site_line(&item)),
                                    );
                                if public_page(&url).is_ok() {
                                    r = r.child(button(
                                        cx,
                                        format!("ref-{j}"),
                                        "globe",
                                        "",
                                        false,
                                        move |s, _, _| {
                                            s.open_page(s.browser.active, &url, true, false)
                                        },
                                    ));
                                }
                                r.child(button(
                                    cx,
                                    format!("inspect-{j}"),
                                    "arrow-up-right",
                                    "",
                                    false,
                                    move |s, w, cx| s.show_local(id.clone(), w, cx),
                                ))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .flex_1()
                .min_h_0()
                .w_full(),
            );
            body = body.child(strip)
        }
        col()
            .flex_1()
            .child(controls)
            .child(body)
            .into_any_element()
    }

    fn web_pane(&mut self, i: usize, w: &mut Window, cx: &mut C, width: f32) -> AnyElement {
        let p = &mut self.browser.panes[i];
        if let Some(url) = p.sync_url.take() {
            p.url.update(cx, |v, cx| v.set_value(url, w, cx));
        }
        let p = &self.browser.panes[i];
        let url = p.page();
        let narrow = width < 700.;
        let column = self.l.web.vertical && !narrow;
        let b = |key: &'static str, icon: &str, title: String, on: bool, cx: &mut C| {
            button(
                cx,
                format!("page-{i}-{key}"),
                icon,
                title,
                on,
                move |s, w, cx| s.web_command(i, key, w, cx),
            )
            .px(px(6.))
        };
        let mut shell = col().flex_1().bg(rgb(PANEL)).border_1().border_color(rgb(
            if self.browser.active == i && self.l.web.split {
                GOLD
            } else {
                LINE
            },
        ));
        if self.browser.edit_profiles {
            shell = shell.child(
                row()
                    .h(px(41.))
                    .px(px(10.))
                    .flex_shrink_0()
                    .child(small("Profile"))
                    .child(div().flex_1().child(Input::new(&p.profile)))
                    .child(b("apply-profile", "check", "Switch".into(), false, cx))
                    .child(b("restore", "archive-restore", "Restore".into(), false, cx)),
            );
        }
        let title_bar = row()
            .px(px(7.))
            .h(px(44.))
            .flex_shrink_0()
            .gap(px(3.))
            .child(b(
                "back",
                "arrow-left",
                "".into(),
                p.current().is_some_and(|t| t.back),
                cx,
            ))
            .child(b(
                "forward",
                "arrow-right",
                "".into(),
                p.current().is_some_and(|t| t.forward),
                cx,
            ))
            .child(
                if !p.stopped && p.current().is_some_and(|t| t.phase == "loading") {
                    b("stop", "square", "".into(), false, cx)
                } else {
                    b("reload", "rotate-cw", "".into(), false, cx)
                },
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .child(Input::new(&p.url).cleanable(true)),
            )
            .child(b(
                "open",
                "arrow-right",
                if width < 475. { "" } else { "Go" }.into(),
                false,
                cx,
            ))
            .child(b("new", "plus", "".into(), false, cx))
            .child(b(
                "bookmark",
                "bookmark",
                "".into(),
                p.index.bookmarks.contains(&url),
                cx,
            ))
            .child(b("index", "rotate-ccw-clock", "".into(), p.index_open, cx));
        shell = shell.child(title_bar);
        let mut section = row().min_h_0().items_stretch().flex_1().gap_0();
        let mut content = col().flex_1();
        if let Some(state) = &p.state {
            let mut tabs = if column {
                col()
                    .w(px(178.))
                    .flex_shrink_0()
                    .px(px(6.))
                    .gap(px(4.))
                    .id(("web-tabs", i))
                    .overflow_y_scroll()
            } else {
                row()
                    .w_full()
                    .h(px(39.))
                    .flex_shrink_0()
                    .px(px(7.))
                    .gap(px(4.))
                    .id(("web-tabs", i))
                    .overflow_x_scroll()
            };
            let mut entries = state.tabs.iter().collect::<Vec<_>>();
            entries.sort_by_key(|t| !p.index.pins.contains(&t.url));
            for t in entries {
                let id = t.id;
                let pin = p.index.pins.contains(&t.url);
                let title = known(&t.title, "Loading…").to_owned();
                let tab = button(
                    cx,
                    format!("tab-{i}-{id}"),
                    if pin { "pin" } else { "" },
                    title,
                    state.active == id,
                    move |s, _, _| {
                        s.browser.active = i;
                        let p = &mut s.browser.panes[i];
                        p.stopped = false;
                        p.index_open = false;
                        p.send(Action::Visible(true));
                        p.send(Action::Select(id))
                    },
                );
                let mut chip = row()
                    .gap_0()
                    .min_w_0()
                    .flex_shrink_0()
                    .w(px(if column { 164. } else { 156. }))
                    .child(tab.flex_1().min_w_0().flex_shrink(1.));
                if !pin {
                    chip = chip.child(
                        button(
                            cx,
                            format!("tab-x-{i}-{id}"),
                            "x",
                            "",
                            false,
                            move |s, _, cx| {
                                if s.browser.panes[i]
                                    .state
                                    .as_ref()
                                    .is_some_and(|state| state.tabs.len() == 1)
                                {
                                    s.close_web(i, cx)
                                } else {
                                    s.browser.panes[i].send(Action::Close(id))
                                }
                            },
                        )
                        .px(px(4.)),
                    );
                }
                tabs = tabs.child(chip)
            }
            if column {
                section = section.child(tabs)
            } else {
                content = content.child(tabs)
            }
        }
        let frame = if p.index_open || p.handle.is_none() {
            self.web_links(i, cx)
        } else {
            self.web_image(i, cx)
        };
        content = content.child(frame);
        let mut actions = row()
            .px(px(9.))
            .gap(px(3.))
            .h(px(38.))
            .flex_shrink_0()
            .child(small(format!("{} · {}", self.l.web.profiles[i], p.label)).flex_1());
        if p.handle.is_some() {
            if online::identify_url(&url).is_ok() {
                actions = actions.child(primary(b(
                    "asset",
                    "box",
                    if narrow { "Asset" } else { "Find in Discover" }.into(),
                    false,
                    cx,
                )))
            }
            actions = actions
                .child(b("pin", "pin", "".into(), p.index.pins.contains(&url), cx))
                .child(b("zoom-down", "minus", "".into(), false, cx))
                .child(b(
                    "reset",
                    "",
                    format!("{:.0}%", self.l.web.scale[i] * 100.),
                    false,
                    cx,
                ))
                .child(b("zoom-up", "plus", "".into(), false, cx));
            if !narrow {
                actions = actions.child(b("window", "app-window", "Pop out".into(), false, cx))
            }
            actions = actions
                .child(b("outside", "external-link", "".into(), false, cx))
                .child(b("done", "power", "".into(), false, cx));
        }
        shell
            .child(section.child(content))
            .child(actions)
            .into_any_element()
    }
    fn web_links(&self, i: usize, cx: &mut C) -> AnyElement {
        let p = &self.browser.panes[i];
        let mut list = col()
            .p(px(18.))
            .id(("web-links", i))
            .flex_1()
            .overflow_y_scroll()
            .bg(rgb(BLACK))
            .gap(px(5.));
        if p.handle.is_none() {
            list = list
                .child(
                    row()
                        .child(primary(button(
                            cx,
                            format!("resume-{i}"),
                            "rotate-ccw-clock",
                            "Restore tabs",
                            false,
                            move |s, w, cx| s.web_command(i, "restore", w, cx),
                        )))
                        .child(button(
                            cx,
                            format!("login-{i}"),
                            "user-round",
                            "Accounts",
                            false,
                            move |s, w, cx| s.web_command(i, "account", w, cx),
                        )),
                )
                .child(label("OPEN A SOURCE"));
            if let Some(selected) = &self.selected
                && let Ok(url) = public_page(selected.url())
            {
                list = list.child(button(
                    cx,
                    format!("sel-page-{i}"),
                    "arrow-up-right",
                    format!("View  ·  {}", selected.name()),
                    true,
                    move |s, _, _| s.open_page(i, &url, true, false),
                ));
            }
            let mut seen = BTreeSet::new();
            for id in online::sources() {
                if let Some(site) = mw_sdk::directory::route(&id)
                    && public_page(&site.home).is_ok()
                    && seen.insert(&site.home)
                {
                    list = list.child(
                        button(
                            cx,
                            format!("open-{i}-{id}"),
                            "",
                            "",
                            false,
                            move |s, _, _| s.open_page(i, &site.home, true, false),
                        )
                        .child(self.source_icon(&id, 17.))
                        .child(line(site.name.clone())),
                    );
                }
            }
        } else {
            list = list.child(small(if p.persist {
                "Encrypted on this PC"
            } else {
                "Temporary session  ·  Encrypted storage unavailable"
            }));
            if p.index.bookmarks.is_empty() && p.index.visits.is_empty() {
                list = list.child(line(
                    "Visit a public page to start your history. Use Ctrl+D to bookmark it.",
                ));
            }
            for (j, (label_text, pages)) in [
                ("PINS", &p.index.pins),
                ("BOOKMARKS", &p.index.bookmarks),
                ("HISTORY", &p.index.visits),
            ]
            .into_iter()
            .enumerate()
            {
                if pages.is_empty() {
                    continue;
                }
                list = list.child(label(label_text));
                for (k, url) in pages.iter().enumerate() {
                    let url = url.clone();
                    list = list.child(button(
                        cx,
                        format!("open-{i}-{j}-{k}"),
                        "arrow-up-right",
                        url.clone(),
                        false,
                        move |s, _, _| s.open_page(i, &url, true, false),
                    ));
                }
            }
        }
        list.into_any_element()
    }

    fn web_image(&self, i: usize, cx: &mut C) -> AnyElement {
        let p = &self.browser.panes[i];
        let bounds = p.bounds.clone();
        let handle = cx.weak_entity();
        let target = canvas(
            move |b, w, cx| {
                let old = bounds.replace(b);
                if b.size != old.size {
                    let size = (
                        f32::from(b.size.width).round().clamp(240., 2560.) as u32,
                        f32::from(b.size.height).round().clamp(160., 1600.) as u32,
                    );
                    w.defer(cx, move |_, cx| {
                        let _ = handle.update(cx, |s, _| {
                            let p = &mut s.browser.panes[i];
                            if p.page_size != size {
                                p.page_size = size;
                                p.send(Action::Resize(size.0, size.1));
                            }
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let mut div = div()
            .id(("browser-viewport", i))
            .relative()
            .min_h_0()
            .min_w_0()
            .flex_1()
            .overflow_hidden()
            .bg(rgb(BLACK))
            .track_focus(&p.focus)
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, _| {
                let p = &s.browser.panes[i];
                let (x, y) = p.coord(e.position);
                p.send(Action::Pointer(x, y));
            }))
            .on_scroll(cx.listener(move |s, e: &ScrollEvent, _, cx| {
                let p = &s.browser.panes[i];
                let (x, y) = p.coord(e.position);
                let delta = e.delta.pixel_delta(px(32.));
                p.send(Action::Scroll(delta.x.into(), delta.y.into(), x, y));
                cx.stop_propagation()
            }));
        for (mouse, name) in [
            (MouseButton::Left, "left"),
            (MouseButton::Right, "right"),
            (MouseButton::Middle, "middle"),
        ] {
            div = div
                .on_mouse_down(
                    mouse,
                    cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                        s.browser.active = i;
                        let p = &s.browser.panes[i];
                        p.focus.focus(w, cx);
                        p.send(Action::Focus(true));
                        let (x, y) = p.coord(e.position);
                        p.send(Action::Button(true, name, x, y));
                        cx.notify()
                    }),
                )
                .on_mouse_up(
                    mouse,
                    cx.listener(move |s, e: &MouseUpEvent, _, _| {
                        let p = &s.browser.panes[i];
                        let (x, y) = p.coord(e.position);
                        p.send(Action::Button(false, name, x, y))
                    }),
                );
        }
        if let Some(frame) = &p.frame {
            div = div.child(img(frame.clone()).size_full().object_fit(ObjectFit::Fill));
        } else {
            div = div
                .flex()
                .justify_center()
                .items_center()
                .child(small(p.label.clone()))
        }
        div.child(target).into_any_element()
    }
}
