#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
use gpui::{prelude::*, *};
use gpui_kit::component::{
    Theme, ThemeMode,
    input::{Input, InputEvent, InputState},
};
use mw_sdk::{
    Result, Settings,
    library::{Asset, Edit, Library},
    msg,
    online::{self, RemoteAsset},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};
mod console;
mod listings;
use listings::Listings;
mod desk;
mod queue;
use queue::Transfer;
mod qualification;
mod ui;
use desk::Desk;
use ui::*;
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
enum Tab {
    #[default]
    Discover,
    Library,
    Stars,
    Collection(String),
    Downloads,
    Settings,
    Compare,
    Workstation,
    Accounts,
    Browser,
    Map,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Layout {
    tab: Tab,
    web: WebLayout,
    workspace: Workspace,
    site_profile: String,
    q: String,
    provider: String,
    kind: String,
    free: bool,
    compact: bool,
    large: bool,
    inspector: bool,
    sort: usize,
    flip: bool,
    selected: String,
    saved: Vec<String>,
    saved_local: Vec<String>,
    history_local: Vec<String>,
    last_discovery: String,
    filter: online::AssetFilter,
    filters_visible: bool,
    history: Vec<String>,
    recent: Vec<String>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            tab: Tab::Discover,
            web: WebLayout::default(),
            workspace: Workspace::default(),
            site_profile: "main".into(),
            q: "forest".into(),
            provider: String::new(),
            kind: String::new(),
            free: true,
            compact: false,
            large: false,
            inspector: true,
            sort: 0,
            flip: false,
            selected: String::new(),
            saved: vec![],
            saved_local: vec![],
            history_local: vec![],
            last_discovery: "forest".into(),
            filter: Default::default(),
            filters_visible: false,
            history: vec![],
            recent: vec![],
        }
    }
}
#[derive(Clone)]
enum Item {
    Local(Arc<Asset>),
    Web(Arc<RemoteAsset>),
}
impl Item {
    fn key(&self) -> String {
        match self {
            Self::Local(a) => a.id.clone(),
            Self::Web(a) => format!("{}:{}", a.source, a.id),
        }
    }
    fn name(&self) -> &str {
        match self {
            Self::Local(a) => &a.name,
            Self::Web(a) => &a.name,
        }
    }
    fn creator(&self) -> &str {
        match self {
            Self::Local(a) => &a.source.creator,
            Self::Web(a) => &a.creator,
        }
    }
    fn license(&self) -> &str {
        match self {
            Self::Local(a) => &a.source.license,
            Self::Web(a) => &a.license,
        }
    }
    fn kind(&self) -> &str {
        match self {
            Self::Local(a) => &a.category,
            Self::Web(a) => &a.kind,
        }
    }
    fn site_id(&self) -> &str {
        match self {
            Self::Local(a) => &a.source.site,
            Self::Web(a) => &a.source,
        }
    }
    fn site(&self) -> &str {
        match self {
            Self::Local(a) => online::source_name(&a.source.site)
                .unwrap_or_else(|_| known(&a.source.site, "Local")),
            Self::Web(a) => &a.source_name,
        }
    }
    fn url(&self) -> &str {
        match self {
            Self::Local(a) => &a.source.url,
            Self::Web(a) => &a.url,
        }
    }
}
type Update = Box<dyn FnOnce(&mut Studio, &mut Context<Studio>) + Send>;
type Sender = async_channel::Sender<Update>;
fn post(tx: &Sender, f: impl FnOnce(&mut Studio, &mut Context<Studio>) + Send + 'static) {
    let _ = tx.send_blocking(Box::new(f));
}
struct Studio {
    frames: u64,
    ranks: HashMap<String, u64>,
    links: Listings,
    sort_note: String,
    desk: Desk,
    browser: Web,
    site: Option<SitePane>,
    console: console::Console,
    settings: Settings,
    l: Layout,
    search: Entity<InputState>,
    collection: Entity<InputState>,
    filter_inputs: [Entity<InputState>; 3],
    loading_details: BTreeSet<String>,
    notes: Entity<InputState>,
    tx: Sender,
    thumb_tx: async_channel::Sender<(u64, PathBuf, Item)>,
    thumbs: HashMap<String, Option<PathBuf>>,
    icons: HashMap<String, PathBuf>,
    requested_icons: BTreeSet<String>,
    local: Vec<Item>,
    documents: Vec<String>,
    reload_version: u64,
    remote: Vec<Item>,
    rows: Vec<Item>,
    pinned: Vec<Item>,
    selected: Option<Item>,
    variant: usize,
    details: HashMap<String, Arc<RemoteAsset>>,
    jobs: Vec<Transfer>,
    scroll: UniformListScrollHandle,
    status: String,
    busy: bool,
    serial: u64,
    epoch: u64,
    offset: usize,
    more: bool,
    cols: usize,
    focus: FocusHandle,
    zoom: bool,
    sidebar: bool,
    resize: Option<Resize>,
    overlay: Overlay,
    detached: bool,
    provider_info: String,
    accounts: Accounts,
    saves: Saves,
    account_label: String,
    checking_account: bool,
}
fn input(
    window: &mut Window,
    cx: &mut App,
    placeholder: &'static str,
    value: String,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}
impl Studio {
    fn root(&self) -> PathBuf {
        self.settings.root.clone()
    }
    fn new(
        settings: Settings,
        initial_icons: HashMap<String, PathBuf>,
        detached: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut l: Layout = serde_json::from_value(settings.workspace.clone()).unwrap_or_default();
        l.workspace.sanitize();
        let sidebar = l.workspace.panels.sidebar;
        let search = input(
            w,
            cx,
            "Search assets, creators or paste a listing URL",
            l.q.clone(),
        );
        let filter_inputs = [
            input(
                w,
                cx,
                "Creator",
                l.filter.creator.clone().unwrap_or_default(),
            ),
            input(w, cx, "Format", l.filter.format.clone().unwrap_or_default()),
            input(
                w,
                cx,
                "License",
                l.filter.license.clone().unwrap_or_default(),
            ),
        ];
        for field in &filter_inputs {
            cx.subscribe_in(field, w, |s, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    s.apply_filters(cx)
                }
            })
            .detach()
        }
        let collection = input(w, cx, "Add to collection", String::new());
        let notes = input(w, cx, "New note", String::new());
        cx.subscribe_in(&search, w, |this, _, e: &InputEvent, _, cx| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                this.submit(cx)
            }
        })
        .detach();
        let (tx, rx) = async_channel::bounded::<Update>(256);
        cx.spawn(async move |this, cx| {
            while let Ok(f) = rx.recv().await {
                if this
                    .update(cx, |s, cx| {
                        f(s, cx);
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let (thumb_tx, thumb_rx) = async_channel::bounded::<(u64, PathBuf, Item)>(128);
        for _ in 0..5 {
            let rx = thumb_rx.clone();
            let send = tx.clone();
            std::thread::spawn(move || {
                while let Ok((epoch, root, item)) = rx.recv_blocking() {
                    let key = item.key();
                    let result = match &item {
                        Item::Local(a) => mw_sdk::preview::local(&root, a),
                        Item::Web(a) => mw_sdk::preview::remote(&root, a),
                    };
                    post(&send, move |s, _| {
                        if epoch == s.epoch {
                            s.thumbs.insert(key, result.ok());
                        }
                    });
                }
            });
        }
        Self::guard_site(w, cx);
        if std::env::args_os()
            .nth(1)
            .is_some_and(|a| a == "--check-ui" || a == "--check-browser" || viewer_check())
        {
            // Windows stops issuing repaint events to hidden windows. Exercise
            // the same GPUI layout and image pipelines without stealing focus.
            cx.spawn_in(w, async move |_, cx| {
                for _ in 0..680 {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(70))
                        .await;
                    if cx.update(|window, cx| window.draw(cx).clear(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        let mut this = Self {
            frames: 0,
            ranks: Default::default(),
            links: Default::default(),
            sort_note: String::new(),
            desk: Desk::new(&settings.root),
            browser: Web::new(&l.web, w, cx, tx.clone()),
            site: None,
            console: console::Console::new(w, cx),
            settings,
            l,
            search,
            notes,
            collection,
            filter_inputs,
            loading_details: Default::default(),
            tx,
            thumb_tx,
            thumbs: HashMap::new(),
            icons: initial_icons,
            requested_icons: BTreeSet::new(),
            local: vec![],
            documents: vec![],
            reload_version: 0,
            remote: vec![],
            rows: vec![],
            pinned: vec![],
            selected: None,
            variant: 0,
            details: HashMap::new(),
            jobs: vec![],
            scroll: UniformListScrollHandle::new(),
            status: String::new(),
            busy: false,
            serial: 0,
            epoch: 0,
            offset: 0,
            more: false,
            cols: 3,
            focus: cx.focus_handle(),
            zoom: false,
            sidebar,
            resize: None,
            overlay: Overlay::None,
            detached,
            provider_info: String::new(),
            account_label: "Check your GitHub CLI sign-in for pack updates".into(),
            checking_account: false,
            accounts: Accounts::new(w, cx),
            saves: Saves::new(w, cx),
        };
        #[cfg(feature = "render-check")]
        if !detached && viewer_check() {
            this.l = Layout {
                tab: Tab::Library,
                q: String::new(),
                ..Default::default()
            };
            this.search.update(cx, |v, cx| v.set_value("", w, cx));
            this.reload(cx);
            Self::qualify_viewer(cx);
            return this;
        }
        if !detached
            && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-ui"))
        {
            this.l = Layout::default();
            Self::qualification(
                cx,
                std::env::current_dir()
                    .unwrap()
                    .join("target/ui-check.json"),
            );
        }
        #[cfg(feature = "render-check")]
        if !detached
            && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check-site"))
        {
            this.l = Layout::default();
            this.l.tab = Tab::Accounts;
            this.saves.section = Section::Private;
            Self::check_site(w, cx);
            return this;
        }
        if !detached
            && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--sites"))
        {
            this.l.tab = Tab::Accounts;
            this.saves.section = Section::Websites;
            this.directory_art(String::new(), false);
        }
        if !detached
            && std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--accounts"))
        {
            this.l.tab = Tab::Accounts;
            this.saves.section = Section::Private;
        }
        if !detached
            && std::env::args_os().nth(1).as_deref()
                == Some(std::ffi::OsStr::new("--check-browser"))
        {
            this.l = Layout::default();
            this.l.tab = Tab::Browser;
            this.l.web.split = true;
            Self::qualify_browser(cx);
        } else if this.browser_showing() {
            this.restore_web();
        }
        this.snapshot_tab();
        this.fetch_icons();
        if !detached && !fixture_check() {
            this.recover_jobs();
        }
        this.reload(cx);
        if this.l.tab == Tab::Discover {
            this.request(false, cx)
        }
        this
    }
    fn save(&mut self) {
        self.snapshot_tab();
        if self.detached
            || std::env::args_os().nth(1).is_some_and(|a| {
                a == "--check-ui" || a == "--check-browser" || a == "--check-site" || viewer_check()
            })
        {
            return;
        }
        self.settings.workspace = serde_json::to_value(&self.l).unwrap_or_default();
        if let Err(e) = self.settings.save() {
            self.status = format!("Settings error · {e}")
        }
    }
    fn check_account(&mut self, pack: Option<String>) {
        if self.checking_account {
            return;
        }
        self.checking_account = true;
        let tx = self.tx.clone();
        self.account_label = "Checking with GitHub CLI…".into();
        std::thread::spawn(move || {
            let status = match pack {
                Some(k) => mw_sdk::accounts::check_pack(&k).map(|v| {
                    let revision = v["current_revision"].as_str().unwrap_or_default();
                    format!(
                        "{}  /  {}  ·  {}  /  {}",
                        v["repository"].as_str().unwrap_or("GitHub"),
                        &revision[..8],
                        if v["review_required"] == true {
                            "New revision to review"
                        } else {
                            "Current"
                        },
                        if v["starred"] == true {
                            "Starred"
                        } else {
                            "Unstarred"
                        }
                    )
                }),
                None => mw_sdk::accounts::profiles().map(|profiles| {
                    if profiles.is_empty() {
                        return "No profile  ·  Run mw account github login in your terminal"
                            .into();
                    }
                    profiles
                        .iter()
                        .map(|p| {
                            format!(
                                "{}   {}",
                                p.login,
                                if p.ready() {
                                    "Connected via OS keyring"
                                } else if !p.active {
                                    "Inactive"
                                } else {
                                    "Check sign-in or credential storage"
                                }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("    /    ")
                }),
            };
            post(&tx, move |s, _| {
                s.account_label = status.unwrap_or_else(|e| e);
                s.checking_account = false;
            });
        });
    }
    fn reload(&mut self, _cx: &mut Context<Self>) {
        let root = self.root();
        let tx = self.tx.clone();
        self.reload_version += 1;
        let version = self.reload_version;
        let epoch = self.epoch;
        std::thread::spawn(move || {
            let r = Library::open(&root).and_then(|l| l.list()).map(|items| {
                items
                    .into_iter()
                    .map(|a| {
                        let fields = a.search_document();
                        (Item::Local(Arc::new(a)), fields)
                    })
                    .unzip::<_, _, Vec<_>, Vec<_>>()
            });
            post(&tx, move |s, cx| {
                if epoch == s.epoch && version == s.reload_version {
                    match r {
                        Ok((items, docs)) => {
                            s.links.reload(&items);
                            s.local = items;
                            s.documents = docs;
                            s.rebuild(cx)
                        }
                        Err(e) => s.status = e.to_string(),
                    }
                }
            });
            let _ = mw_sdk::preview::trim(&root);
        });
    }
    fn apply_filters(&mut self, cx: &mut Context<Self>) {
        let [creator, format, license] = self.filter_inputs.each_ref().map(|state| {
            let v = state.read(cx).value().trim().to_string();
            (!v.is_empty()).then_some(v)
        });
        self.l.filter.creator = creator;
        self.l.filter.format = format;
        self.l.filter.license = license;
        self.rebuild(cx);
        self.save()
    }
    fn submit(&mut self, cx: &mut Context<Self>) {
        let q = self.search.read(cx).value().trim().to_string();
        if q.contains("://") && online::identify_url(&q).is_err() {
            self.status = "Use a supported public asset link without private parameters".into();
            cx.notify();
            return;
        }
        self.l.q = q;
        self.l.kind.clear();
        if self.l.filters_visible {
            self.apply_filters(cx);
        }
        let web = self.l.tab == Tab::Discover;
        let history = if web {
            &mut self.l.history
        } else {
            &mut self.l.history_local
        };
        history.retain(|q| *q != self.l.q);
        if !self.l.q.is_empty() {
            history.insert(0, self.l.q.clone());
            history.truncate(24)
        }
        if web {
            self.l.last_discovery = self.l.q.clone();
            self.request(false, cx)
        }
        self.scroll = UniformListScrollHandle::new();
        self.rebuild(cx);
        self.save();
    }
    fn query(&mut self, q: String, w: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |i, cx| i.set_value(q, w, cx));
        self.submit(cx)
    }
    fn tab(&mut self, t: Tab, w: &mut Window, cx: &mut Context<Self>) {
        self.overlay = Overlay::None;
        self.desk.stop_play();
        if self.l.tab == Tab::Accounts {
            self.section(Section::Websites, w, cx);
        }
        self.snapshot_tab();
        let was = self.browser_showing();
        self.preview(false, cx);
        self.l.tab = t;
        if self.browser_showing() {
            self.web_visible(true);
            self.restore_web()
        } else if was {
            self.web_visible(false);
        }
        self.fetch_icons();
        self.l.kind.clear();
        self.scroll = UniformListScrollHandle::new();
        if matches!(
            self.l.tab,
            Tab::Library | Tab::Stars | Tab::Collection(_) | Tab::Downloads
        ) {
            self.l.q.clear();
            self.search.update(cx, |i, cx| i.set_value("", w, cx));
            self.reload(cx)
        }
        if self.l.tab == Tab::Discover {
            self.query(self.l.last_discovery.clone(), w, cx);
            return;
        }
        self.rebuild(cx);
        self.save()
    }
    fn request(&mut self, next: bool, cx: &mut Context<Self>) {
        if !next {
            self.remote.clear();
            self.links.refresh(&[]);
            self.offset = 0;
            self.more = false;
            self.provider_info.clear()
        }
        let offset = if next { self.offset + 36 } else { 0 };
        self.serial += 1;
        let serial = self.serial;
        let q = self.l.q.clone();
        let tx = self.tx.clone();
        let sites = if self.l.provider.is_empty() {
            vec![]
        } else {
            vec![self.l.provider.clone()]
        };
        self.busy = true;
        self.status = "Searching public catalogs…".into();
        cx.notify();
        std::thread::spawn(move || {
            let r = if q.starts_with("https://") {
                match online::from_url(&q) {
                    Ok(a) => online::SearchResult {
                        items: vec![a],
                        ..Default::default()
                    },
                    Err(e) => online::SearchResult {
                        errors: vec![e],
                        ..Default::default()
                    },
                }
            } else {
                online::search_page(&q, &sites, 36, offset)
            };
            post(&tx, move |s, cx| {
                if serial != s.serial {
                    return;
                }
                s.busy = false;
                s.offset = offset;
                s.more = r.providers.iter().any(|p| p.next_offset.is_some());
                s.provider_info = r
                    .providers
                    .iter()
                    .map(|p| {
                        format!(
                            "{} {}{}",
                            p.source,
                            p.total,
                            if p.stale { " (cached)" } else { "" }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("    ");
                s.status = if r.errors.is_empty() {
                    format!("{} results loaded", r.items.len())
                } else {
                    r.errors.join("    ")
                };
                let mut keys: BTreeSet<_> = s.remote.iter().map(Item::key).collect();
                for a in r.items {
                    let i = Item::Web(Arc::new(a));
                    if keys.insert(i.key()) {
                        s.remote.push(i)
                    }
                }
                s.links.refresh(&s.remote);
                s.rebuild(cx);
            });
        });
    }
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let q = self.l.q.to_lowercase();
        let filter = online::AssetFilter {
            free: (self.l.tab == Tab::Discover && self.l.free).then_some(true),
            ..self.l.filter.clone()
        };
        let mut unknown = 0;
        let matcher = Library::matcher(&q);
        let mut matches: Vec<_> = self
            .local
            .iter()
            .zip(&self.documents)
            .filter(|(i, _)| {
                let Item::Local(a) = i else { return false };
                let yes = match &self.l.tab {
                    Tab::Stars => a.favorite,
                    Tab::Collection(name) => a.collections.contains(name),
                    Tab::Downloads => !a.source.source_id.is_empty(),
                    Tab::Compare | Tab::Settings => false,
                    _ => true,
                };
                yes && (self.l.tab != Tab::Discover
                    || self.l.provider.is_empty()
                    || self.l.provider == a.source.site)
                    && mw_sdk::local_filter(a, &filter)
            })
            .filter_map(|(i, doc)| {
                let Item::Local(a) = i else { return None };
                let score = if q.starts_with("https://") {
                    a.source.url.eq_ignore_ascii_case(&q).then_some(1)
                } else {
                    matcher(a, doc)
                }?;
                Some((std::cmp::Reverse(score), i))
            })
            .collect();
        if !q.is_empty() && self.l.sort == 0 {
            matches.sort_by_key(|r| r.0)
        }
        self.rows = matches.into_iter().map(|(_, i)| i.clone()).collect();
        if self.l.tab == Tab::Discover {
            self.rows.extend(
                self.remote
                    .iter()
                    .filter(|i| match i {
                        Item::Web(a) => match self
                            .details
                            .get(&i.key())
                            .unwrap_or(a)
                            .matches_filter(&filter)
                        {
                            Some(yes) => yes,
                            None => {
                                unknown += 1;
                                false
                            }
                        },
                        _ => false,
                    })
                    .cloned(),
            );
        }
        if unknown > 0 {
            self.status = format!("{unknown} listing(s) omitted  ·  Missing filter details")
        }
        if self.l.tab == Tab::Compare {
            self.rows = self.pinned.clone()
        }
        if !self.l.kind.is_empty() {
            self.rows.retain(|i| i.kind() == self.l.kind)
        }
        self.links
            .combine(&mut self.rows, self.l.tab == Tab::Discover);
        self.sort_note.clear();
        self.order_gallery();
        let idx = self
            .rows
            .iter()
            .position(|i| i.key() == self.links.focus(&self.l.selected))
            .unwrap_or_default();
        if self.rows.is_empty() {
            self.preview(false, cx);
            self.selected = None
        } else {
            self.select(idx, cx)
        }
        cx.notify()
    }
    fn select(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(item) = self.rows.get(idx).cloned() else {
            return;
        };
        self.select_item(item, cx)
    }
    fn select_item(&mut self, item: Item, cx: &mut Context<Self>) {
        let key = item.key();
        let changed = key != self.l.selected;
        if changed {
            self.variant = 0;
            self.desk.reset(cx);
        }
        self.l.selected = key.clone();
        self.selected = Some(item.clone());
        if changed && self.zoom || !self.zoom && self.split().preview() {
            self.preview(true, cx)
        }
        if let Item::Web(a) = item {
            if let Some(d) = self.details.get(&key) {
                self.selected = Some(Item::Web(d.clone()));
            } else if (a.variants.is_empty() || a.source == "3dassets")
                && self.loading_details.insert(key.clone())
            {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let d = online::details(&a.source, &a.id);
                    post(&tx, move |s, _| {
                        s.loading_details.remove(&key);
                        match d {
                            Ok(a) => {
                                let a = Arc::new(a);
                                s.details.insert(key.clone(), a.clone());
                                if s.l.selected == key {
                                    s.selected = Some(Item::Web(a))
                                }
                            }
                            Err(e) => {
                                if s.l.selected == key {
                                    s.status = e
                                }
                            }
                        }
                    });
                });
            }
        }
        cx.notify()
    }
    fn fetch_icons(&mut self) {
        let account = self.l.tab == Tab::Accounts;
        let online = self.l.tab == Tab::Discover || account;
        let path = mw_sdk::config().join("artwork");
        let cached = path.join("site-icons-v1").is_dir();
        if !online && !cached {
            return;
        }
        let mut ids: Vec<(String, bool)> =
            online::sources().into_iter().map(|i| (i, false)).collect();
        if account {
            self.directory_art(String::new(), false);
            ids.extend(online::manual_sources().into_iter().map(|p| (p.id, false)));
            if matches!(self.saves.section, Section::Private | Section::Websites) {
                ids.extend(
                    self.accounts
                        .prefs
                        .enabled
                        .iter()
                        .map(|key| (key.clone(), true)),
                );
            }
        }
        ids.retain(|(key, _)| {
            (online || path.join("site-icons-v1").join(key).is_dir())
                && !self.icons.contains_key(key)
                && self.requested_icons.insert(key.clone())
        });
        if ids.is_empty() {
            return;
        }
        let queue = Arc::new(std::sync::Mutex::new(ids));
        for _ in 0..3 {
            let q = queue.clone();
            let tx = self.tx.clone();
            let path = path.clone();
            std::thread::spawn(move || {
                let next = || q.lock().ok().and_then(|mut q| q.pop());
                while let Some((key, private)) = next() {
                    let p = if private {
                        online::private_site_icon(&key, &path, true)
                    } else {
                        online::site_icon(&key, &path)
                    };
                    if let Ok(png) = p {
                        post(&tx, move |s, _| {
                            if !private || s.accounts.prefs.enabled.contains(&key) {
                                s.icons.insert(key, png);
                            }
                        });
                    }
                }
            });
        }
    }
    fn thumb(&mut self, item: &Item) -> Option<PathBuf> {
        let key = item.key();
        if !self.thumbs.contains_key(&key)
            && self
                .thumb_tx
                .try_send((self.epoch, self.root(), item.clone()))
                .is_ok()
        {
            self.thumbs.insert(key.clone(), None);
        }
        self.thumbs.get(&key).cloned().flatten()
    }
}

impl Studio {
    fn change(&mut self, root: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if self.detached {
            self.status = "Change the library in the main window".into();
            return;
        }
        if self
            .jobs
            .iter()
            .any(|j| j.pending() && !(j.recovered && j.started.is_none() && j.control.is_paused()))
        {
            self.status = "Wait for transfers to finish or cancel them first".into();
            return;
        }
        if let Err(e) = self.settings.select(root) {
            self.status = e.to_string();
            return;
        }
        self.preview(false, cx);
        self.desk = Desk::new(&self.root());
        self.accounts = Accounts::new(w, cx);
        self.saves = Saves::new(w, cx);
        self.epoch += 1;
        self.serial += 1;
        self.busy = false;
        self.links = Listings::default();
        self.local.clear();
        self.documents.clear();
        self.remote.clear();
        self.thumbs.clear();
        self.pinned.clear();
        self.jobs.clear();
        self.recover_jobs();
        self.web_visible(false);
        self.l.workspace = Workspace::default();
        self.l.tab = Tab::Library;
        self.l.selected.clear();
        self.selected = None;
        self.l.recent.clear();
        self.tab(Tab::Library, w, cx)
    }
    fn work(&mut self, what: &str, f: impl FnOnce(Library) -> Result<String> + Send + 'static) {
        let root = self.root();
        let epoch = self.epoch;
        let tx = self.tx.clone();
        self.status = what.into();
        std::thread::spawn(move || {
            let result = Library::open(&root).map_err(msg).and_then(f);
            post(&tx, move |s, cx| {
                if epoch == s.epoch {
                    s.status = result.unwrap_or_else(|e| format!("Failed · {e}"));
                    s.reload(cx)
                }
            });
        });
    }
    fn import(&mut self, paths: Vec<PathBuf>) {
        self.work("Reading files…", move |l| {
            let mut count = 0;
            let mut skipped = 0;
            for p in paths {
                if p.is_dir() {
                    let report = l.index(&p).map_err(msg)?;
                    count += report.indexed;
                    skipped += report.skipped + report.errors.len()
                } else {
                    l.import(&p, Default::default()).map_err(msg)?;
                    count += 1
                }
            }
            Ok(format!("{count} indexed    /    {skipped} skipped"))
        })
    }
    fn edit(&mut self, id: String, edit: Edit) {
        self.work("Saving…", move |l| {
            let a = l.update(&id, edit).map_err(msg)?;
            Ok(format!("Saved  ·  {}", a.name))
        })
    }
    fn show_local(&mut self, id: String, w: &mut Window, cx: &mut Context<Self>) {
        self.l.filter = Default::default();
        for input in &self.filter_inputs {
            input.update(cx, |v, cx| v.set_value("", w, cx))
        }
        self.l.selected = id.clone();
        self.desk.reset(cx);
        self.tab(Tab::Library, w, cx);
        if let Some(i) = self.rows.iter().position(|a| a.key() == id) {
            self.select(i, cx);
            self.scroll
                .scroll_to_item(i / self.cols, ScrollStrategy::Center)
        }
    }
    fn compare(&mut self, item: Item) {
        let key = item.key();
        if let Some(i) = self.pinned.iter().position(|a| a.key() == key) {
            self.pinned.remove(i);
        } else {
            self.pinned.push(item)
        }
        self.status = format!("{} pinned for comparison", self.pinned.len());
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if self.overlay != Overlay::None && k.key == "escape" {
            self.overlay = Overlay::None;
            self.focus.focus(w, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.web_key(k, true, e.is_held, w, cx) {
            cx.stop_propagation();
            return;
        }
        if k.modifiers.control || k.modifiers.platform {
            match k.key.as_str() {
                "f" | "k" => {
                    if self.zoom && !self.split().preview() {
                        self.leave_preview(cx)
                    }
                    self.search.update(cx, |i, cx| i.focus(w, cx))
                }
                "t" => self.new_catalog(false, w, cx),
                "w" if self.l.tab.catalog() => self.close_catalog(None, w, cx),
                "tab" => self.next_catalog(k.modifiers.shift, w, cx),
                "n" => self.detach_window(cx),
                "\\" => {
                    let mode = if self.split().preview() {
                        Split::Single
                    } else {
                        Split::Preview
                    };
                    self.set_split(mode, w, cx)
                }
                "1" => self.tab(Tab::Discover, w, cx),
                "2" => self.tab(Tab::Library, w, cx),
                "b" => self.toggle_nav(w),
                "i" => self.toggle_inspector(w),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.l.tab == Tab::Browser {
            return;
        }
        if (self.focus.is_focused(w) || k.key == "escape") && self.preview_key(&k.key, cx) {
            cx.stop_propagation();
            return;
        }
        if k.key == "escape" {
            self.preview(false, cx);
            self.focus.focus(w, cx);
            cx.notify();
            return;
        }
        if self.l.tab == Tab::Map && self.focus.is_focused(w) {
            self.map_key(&k.key, cx);
            return;
        }
        if !self.focus.is_focused(w) || self.rows.is_empty() {
            return;
        }
        let i = self
            .rows
            .iter()
            .position(|a| a.key() == self.links.focus(&self.l.selected))
            .unwrap_or_default();
        let n = match k.key.as_str() {
            "left" => i.saturating_sub(1),
            "right" => i + 1,
            "up" => i.saturating_sub(self.cols),
            "down" => i + self.cols,
            "space" | "enter" => {
                self.preview(!self.zoom, cx);
                i
            }
            _ => return,
        }
        .min(self.rows.len() - 1);
        self.select(n, cx);
        self.scroll
            .scroll_to_item(n / self.cols, ScrollStrategy::Center);
        self.save();
        cx.notify();
    }
}
fn viewer_check() -> bool {
    cfg!(feature = "render-check")
        && std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--check-viewer")
}
fn fixture_check() -> bool {
    viewer_check()
        || (cfg!(feature = "render-check")
            && std::env::args_os()
                .nth(1)
                .is_some_and(|s| s == "--check-ui")
            && std::env::args_os().any(|s| s == "--fixtures"))
}
fn main() {
    let settings = match if fixture_check() {
        assert_eq!(std::env::var("SDL_AUDIODRIVER").as_deref(), Ok("dummy"));
        let root = std::env::current_dir()
            .unwrap()
            .join("target/viewer-check/library");
        assert!(root.is_dir());
        Ok(Settings {
            root,
            ..Default::default()
        })
    } else {
        Settings::load()
    } {
        Ok(s) => s,
        Err(e) => {
            rfd::MessageDialog::new()
                .set_title("Mod Workshop")
                .set_description(format!("Cannot read library settings: {e}"))
                .show();
            return;
        }
    };
    let testing = std::env::args_os().nth(1).is_some_and(|v| {
        v == "--check-ui"
            || v == "--check-browser"
            || viewer_check()
            || (cfg!(feature = "render-check") && v == "--check-site")
    });
    let site_test = cfg!(feature = "render-check")
        && std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--check-site");
    // Resolve verified local artwork before the first visible frame. Never wait for a site.
    let ids = mw_sdk::directory::public()
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.id.clone())
        .collect::<Vec<_>>();
    let initial_icons = mw_sdk::directory::artwork(&ids, false)
        .unwrap_or_default()
        .into_iter()
        .collect();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let check_narrow =
                cfg!(feature = "render-check") && std::env::args_os().any(|v| v == "--narrow");
            let initial_size = if site_test {
                size(px(784.), px(550.))
            } else if check_narrow {
                size(px(800.), px(600.))
            } else {
                size(px(1440.), px(900.))
            };
            let bounds = Bounds::centered(None, initial_size, cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(760.), px(540.))),
                    show: !testing || site_test,
                    focus: !testing,
                    ..Default::default()
                },
                cx,
                move |w, cx| {
                    if testing && !site_test {
                        w.resize(initial_size);
                    }
                    w.set_window_title(if site_test {
                        "Mod Workshop   /   Local browser test"
                    } else {
                        "Mod Workshop   /   Asset Library"
                    });
                    cx.new(|cx| Studio::new(settings, initial_icons, false, w, cx))
                },
            )
            .detach_and_log_err(cx);
            if !testing {
                cx.activate(true);
            }
        });
}
