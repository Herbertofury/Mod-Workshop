use super::*;
#[path = "websites.rs"]
mod websites;
use mw_sdk::browser::dock::site::{Page, eligible};
use mw_sdk::{
    directory, github_saves,
    library::follows::{Decision, Entry, Kind, Record, Store},
};
use websites::Websites;
#[path = "saved_actions.rs"]
mod actions;
use actions::{Review, Row};
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Websites,
    Private,
    Saved,
    GitHub,
    Hub,
    Agent,
}
pub struct Saves {
    websites: Websites,
    pub section: Section,
    pub filter: Entity<InputState>,
    pub search: String,
    pub kind: Option<Kind>,
    pub entries: Vec<Record>,
    items: Vec<Row>,
    group: Option<String>,
    edit: Option<Record>,
    target: Entity<InputState>,
    review: Review,
    pub status: String,
    pub generation: u64,
    pub scroll: UniformListScrollHandle,
    pub collection: Entity<InputState>,
    pub handle: Entity<InputState>,
    pub profile: String,
    pub loaded: String,
    pub fetching: bool,
    pub art_status: String,
}
impl Saves {
    pub fn new(w: &mut Window, cx: &mut Context<Studio>) -> Self {
        let filter = input(
            w,
            cx,
            "Filter sites, saved items, creators or collections",
            String::new(),
        );
        cx.subscribe_in(&filter, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                s.saves.search = field.read(cx).value().trim().to_lowercase();
                s.saves.reindex();
                cx.notify();
            }
        })
        .detach();
        let handle = input(w, cx, "Public handle or active hf profile", String::new());
        cx.subscribe_in(&handle, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change | InputEvent::PressEnter { .. }) {
                let new_handle = field.read(cx).value().trim().to_string();
                if new_handle != s.saves.profile {
                    s.saves.profile = new_handle;
                    s.saves.entries.clear();
                    s.saves.loaded.clear();
                    s.saves.status =
                        "Press Enter to load this profile’s saves. Sync imports public lists."
                            .into();
                    s.saves.reindex();
                    s.saves.generation += 1;
                }
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    s.read_saves(false);
                }
                cx.notify();
            }
        })
        .detach();
        let mut websites = Websites::default();
        websites.filter("");
        Self {
            websites,
            target: input(w, cx, "GitHub username or owner/repository", String::new()),
            review: Review::default(),
            group: None,
            edit: None,
            handle,
            profile: String::new(),
            loaded: String::new(),
            fetching: false,
            art_status: String::new(),
            section: Section::default(),
            search: String::new(),
            kind: None,
            entries: vec![],
            items: vec![],
            status: String::new(),
            generation: 0,
            filter,
            scroll: UniformListScrollHandle::new(),
            collection: input(w, cx, "Collection name", String::new()),
        }
    }
    pub fn reindex(&mut self) {
        self.scroll = UniformListScrollHandle::new();
        if self.section == Section::Websites {
            self.websites.filter(&self.search);
        }
        self.items = actions::rows(
            &self.entries,
            &self.search,
            self.kind,
            self.group.as_deref(),
        );
    }
}
impl Studio {
    pub(crate) fn directory_art(&mut self, filter: String, fetch: bool) {
        if self.saves.fetching {
            return;
        }
        if fetch {
            self.saves.fetching = true;
            self.saves.art_status = "Fetching official icons for displayed sites…".into();
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ids = directory::search(&filter)
                .unwrap_or_default()
                .into_iter()
                .map(|i| i.id.clone())
                .collect::<Vec<_>>();
            let icons = directory::artwork(&ids, fetch);
            post(&tx, move |s, _| {
                if fetch {
                    s.saves.fetching = false;
                    s.saves.art_status = match &icons {
                        Ok(map) => format!(
                            "{} of {} icons available  ·  A globe marks sites without artwork",
                            map.len(),
                            ids.len()
                        ),
                        Err(e) => e.clone(),
                    };
                }
                if let Ok(map) = icons {
                    s.icons.extend(map);
                }
            })
        });
    }
    pub fn section(&mut self, section: Section, w: &mut Window, cx: &mut C) {
        if self.saves.section == Section::Private && section != Section::Private {
            self.accounts = Accounts::new(w, cx);
        }
        self.saves.section = section;
        self.saves.kind = None;
        self.saves.group = None;
        self.saves.edit = None;
        self.saves.review.cancel();
        self.saves.target.update(cx, |i, cx| i.set_value("", w, cx));
        self.saves.status.clear();
        self.saves.loaded.clear();
        self.saves.entries.clear();
        self.saves.search.clear();
        self.saves.filter.update(cx, |i, cx| i.set_value("", w, cx));
        self.saves.generation += 1;
        self.saves.reindex();
        if matches!(
            section,
            Section::Saved | Section::GitHub | Section::Hub | Section::Agent
        ) {
            self.read_saves(false)
        }
        if section == Section::Private {
            self.fetch_icons()
        }
    }
    pub fn read_saves(&mut self, pull: bool) {
        let epoch = self.epoch;
        let root = self.root();
        let tx = self.tx.clone();
        let section = self.saves.section;
        self.saves.generation += 1;
        let serial = self.saves.generation;
        self.saves.edit = None;
        self.saves.review.plan = None;
        let profile = self.saves.profile.clone();
        self.saves.status = if section == Section::Hub && pull {
            "Reading public likes, collections and creators…"
        } else if pull {
            "Reading public stars and follows…"
        } else {
            "Reading saves…"
        }
        .into();
        std::thread::spawn(move || {
            let result = (|| -> Result<(Vec<Record>, String, String)> {
                let mut loaded = String::new();
                let mut status = String::new();
                if section == Section::Agent {
                    let items = mw_sdk::broker::bookmarks::list(&root)?
                        .into_iter()
                        .map(|entry| Record {
                            entry,
                            saved: true,
                            remote: None,
                            pending: false,
                            conflict: false,
                            revision: 0,
                        })
                        .collect();
                    return Ok((items,"Public links saved by agents. Choose File locally to keep a copy under Saved.".into(),String::new()));
                }
                let store = if section == Section::Hub {
                    let user = mw_sdk::hf::handle(&profile).map_err(msg)?;
                    loaded = user.to_ascii_lowercase();
                    if pull {
                        let report = mw_sdk::hf::sync(&root, &loaded, &user).map_err(msg)?;
                        let note = if report.complete {
                            String::new()
                        } else {
                            format!("  ·  Partial update. {}", report.notes.join(" "))
                        };
                        status = format!(
                            "{} likes  ·  {} collections  ·  {} people  ·  {} conflicts{}",
                            report.favorites,
                            report.collections,
                            report.creators,
                            report.report.conflicts,
                            note
                        );
                    }
                    Store::open(&root, "hugging-face", &loaded).map_err(msg)?
                } else if section == Section::GitHub {
                    loaded = github_saves::active()?;
                    if pull {
                        let report = github_saves::pull(&root)?;
                        status = format!(
                            "{} public stars  ·  {} people  ·  {} added  ·  {} conflicts",
                            report.stars,
                            report.creators,
                            report.report.added,
                            report.report.conflicts
                        );
                    }
                    if !github_saves::active()?.eq_ignore_ascii_case(&loaded) {
                        return Err("GitHub profile changed. Reload to continue.".into());
                    }
                    Store::open(&root, "github", &loaded.to_ascii_lowercase()).map_err(msg)?
                } else {
                    Store::open(&root, "local", "default").map_err(msg)?
                };
                let mut list = store.list().map_err(msg)?;
                list.sort_by_cached_key(|r| (!r.conflict, r.entry.title.to_lowercase()));
                if status.is_empty() {
                    status = format!(
                        "{} saved  ·  {} need review",
                        list.iter().filter(|r| r.saved).count(),
                        list.iter().filter(|r| r.conflict).count()
                    )
                }
                if !loaded.is_empty() {
                    status = format!("@{loaded}  ·  {status}")
                }
                Ok((list, status, loaded))
            })();
            post(&tx, move |s, _| {
                if s.epoch != epoch || s.saves.generation != serial || s.saves.section != section {
                    return;
                }
                match result {
                    Ok((items, status, loaded)) => {
                        s.saves.loaded = loaded;
                        s.saves.entries = items;
                        s.saves.reindex();
                        s.saves.status = status;
                    }
                    Err(e) => s.saves.status = e,
                }
            });
        });
    }
    fn revise_save(&mut self, action: impl FnOnce(Store) -> Result<()> + Send + 'static) {
        let epoch = self.epoch;
        let root = self.root();
        let tx = self.tx.clone();
        let section = self.saves.section;
        let loaded = self.saves.loaded.clone();
        let serial = self.saves.generation;
        std::thread::spawn(move || {
            let store = if section == Section::Hub {
                Store::open(&root, "hugging-face", &loaded).map_err(msg)
            } else if section == Section::GitHub {
                Store::open(&root, "github", &loaded.to_ascii_lowercase()).map_err(msg)
            } else {
                Store::open(&root, "local", "default").map_err(msg)
            };
            let result = store.and_then(action);
            post(&tx, move |s, _| {
                if s.epoch != epoch || s.saves.section != section || s.saves.generation != serial {
                    return;
                }
                match result {
                    Ok(()) => s.read_saves(false),
                    Err(e) => s.saves.status = e,
                }
            })
        });
    }
    pub(super) fn save_offer(&mut self, a: &RemoteAsset, creator: bool, collection: String) {
        let entry = if creator {
            if a.creator.is_empty() {
                self.status = "No creator credited by this source".into();
                return;
            }
            let url = a.metadata["creator_url"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            let label = if url.is_empty() {
                a.creator.clone()
            } else {
                url
            };
            let id = if label.starts_with("https://") {
                label.clone()
            } else {
                format!("{}/{}", a.source, label)
            };
            Entry {
                kind: Kind::Creator,
                id,
                title: a.creator.clone(),
                url: a.metadata["creator_url"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                collections: vec![],
            }
        } else {
            Entry {
                kind: Kind::Favorite,
                id: format!("{}/{}", a.source, a.id),
                title: a.name.clone(),
                url: a.url.clone(),
                collections: vec![],
            }
        };
        self.work("Saving to Workshop…", move |l| {
            let store = Store::open(l.root(), "local", "default").map_err(msg)?;
            let mut entry = entry;
            if !collection.trim().is_empty() {
                entry.collections.push(collection)
            }
            let r = store.save_merged(entry).map_err(msg)?;
            Ok(format!("Saved in Workshop  ·  {}", r.entry.title))
        });
    }
    pub(super) fn account_panel(&self, cx: &mut C) -> AnyElement {
        let section = self.saves.section;
        let mut tabs = row()
            .px(px(17.))
            .h(px(50.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(LINE));
        for (name, icon, key) in [
            ("Websites", "globe", Section::Websites),
            ("Saved", "bookmark", Section::Saved),
            ("GitHub", "github", Section::GitHub),
            ("Hugging Face", "box", Section::Hub),
            ("Agent picks", "inbox", Section::Agent),
            ("Private sources", "lock", Section::Private),
        ] {
            tabs = tabs.child(button(
                cx,
                format!("account-{name}"),
                icon,
                name,
                section == key,
                move |s, w, cx| s.section(key, w, cx),
            ));
        }
        if matches!(section, Section::Websites | Section::Private) {
            tabs = tabs.child(spacer()).child(self.profile_menu(cx));
        }
        let panel = col()
            .flex_1()
            .child(tabs.id("account-sections").overflow_x_scroll());
        if section == Section::Private {
            return panel.child(self.accounts_view(cx)).into_any_element();
        }
        let mut linebar = row().px(px(18.)).h(px(55.)).flex_shrink_0().child(
            div().flex_1().min_w_0().child(
                Input::new(&self.saves.filter)
                    .cleanable(true)
                    .prefix(glyph("search")),
            ),
        );
        if section == Section::Websites {
            return self.websites_panel(panel, linebar, cx);
        }
        let panel = if section == Section::Hub {
            panel.child(
                row()
                    .h(px(48.))
                    .flex_shrink_0()
                    .px(px(18.))
                    .child(small("Profile"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.saves.handle).cleanable(true)),
                    )
                    .child(primary(button(
                        cx,
                        "hf-pull",
                        "refresh-cw",
                        "Sync from Hugging Face",
                        false,
                        |s, _, _| s.read_saves(true),
                    )))
                    .child(button(
                        cx,
                        "hf-account",
                        "log-in",
                        "Sign in",
                        false,
                        |s, w, cx| s.start_site("huggingface", Page::SignIn, w, cx),
                    )),
            )
        } else {
            panel
        };
        if section == Section::GitHub {
            linebar = linebar.child(primary(button(
                cx,
                "gh-pull",
                "refresh-cw",
                "Sync from GitHub",
                false,
                |s, _, _| s.read_saves(true),
            )));
        }
        linebar = linebar.child(button(
            cx,
            "account-refresh",
            "rotate-cw",
            "Reload",
            false,
            |s, _, _| s.read_saves(false),
        ));
        let mut panel = panel.child(linebar);
        if section == Section::GitHub {
            panel = panel
                .child(
                    row()
                        .px(px(18.))
                        .pb(px(7.))
                        .child(self.source_icon("github", 17.))
                        .child(small(self.account_label.clone()).flex_1())
                        .child(button(
                            cx,
                            "account-check",
                            "user-round",
                            "Check CLI sign-in",
                            false,
                            |s, _, _| s.check_account(None),
                        )),
                )
                .child(self.github_controls(cx));
        }
        if section == Section::Saved
            && let Some(control) = self.membership_controls(cx)
        {
            panel = panel.child(control)
        }
        let mut filters = row().px(px(18.)).pb(px(8.)).flex_shrink_0();
        if let Some(name) = &self.saves.group {
            filters = filters.child(
                button(
                    cx,
                    "collection-back",
                    "arrow-left",
                    name.clone(),
                    true,
                    |s, _, _| {
                        s.saves.group = None;
                        s.saves.kind = Some(Kind::Collection);
                        s.saves.reindex()
                    },
                )
                .max_w(px(200.)),
            )
        }
        for (label, kind) in [
            ("All", None),
            ("Favorites", Some(Kind::Favorite)),
            ("Creators", Some(Kind::Creator)),
            ("Collections", Some(Kind::Collection)),
        ] {
            if section == Section::Agent && kind.is_some() {
                continue;
            }
            if section == Section::GitHub && kind == Some(Kind::Collection) {
                continue;
            }
            filters = filters.child(button(
                cx,
                format!("saved-filter-{label}"),
                "",
                label,
                self.saves.kind == kind,
                move |s, _, _| {
                    s.saves.kind = kind;
                    if kind == Some(Kind::Collection) {
                        s.saves.group = None
                    }
                    s.saves.reindex();
                },
            ));
        }
        filters = filters.child(small(format!("{} shown", self.saves.items.len())));
        let panel = panel
            .child(filters.id("saved-slices").overflow_x_scroll())
            .child(small(self.saves.status.clone()).px(px(18.)).pb(px(8.)));
        if self.saves.items.is_empty() {
            let caption = match section {
                _ if !self.saves.search.is_empty() => "No matches. Try a different filter.",
                _ if self.saves.group.is_some() => "This collection is empty.",
                Section::GitHub => "Sync your public repository stars and creator follows.",
                Section::Hub => "Enter a public handle to sync likes, creators and collections.",
                Section::Agent => "Agent bookmarks will appear here for review.",
                _ => "Save an item or creator in Discover to start a collection.",
            };
            return panel
                .child(
                    col()
                        .flex_1()
                        .justify_center()
                        .items_center()
                        .gap(px(12.))
                        .child(glyph("bookmark").size(px(27.)))
                        .child(line(caption)),
                )
                .into_any_element();
        }
        panel
            .child(
                uniform_list(
                    "account-saves",
                    self.saves.items.len(),
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range
                            .filter_map(|index| {
                                Some(match s.saves.items.get(index)? {
                                    Row::Group(name, count) => s.group_row(name, *count, cx),
                                    Row::Item(i) => s.saved_row(s.saves.entries.get(*i)?, cx),
                                })
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.saves.scroll)
                .flex_1()
                .min_h_0()
                .w_full(),
            )
            .into_any_element()
    }
    fn saved_row(&self, record: &Record, cx: &mut C) -> Div {
        let e = &record.entry;
        let key = format!("{:?}-{}", e.kind, e.id);
        let label = match e.kind {
            Kind::Creator => "Creator",
            Kind::Favorite => "Favorite",
            Kind::Collection => "Collection",
        };
        let site = if self.saves.section == Section::Hub {
            "huggingface"
        } else if self.saves.section == Section::GitHub {
            "github"
        } else {
            actions::source_key(e)
        };
        let detail = if e.collections.is_empty() {
            e.url.clone()
        } else {
            e.collections.join("  /  ")
        };
        let mut r = row()
            .w_full()
            .h(px(55.))
            .px(px(18.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(self.source_icon(site, 19.))
            .child(
                col()
                    .flex_1()
                    .child(line(e.title.clone()).font_weight(FontWeight::SEMIBOLD))
                    .child(small(detail)),
            )
            .child(small(label));
        if record.conflict {
            for (name, choice) in [
                ("Keep mine", Decision::KeepLocal),
                ("Use site", Decision::AcceptRemote),
                ("Keep both", Decision::PreserveBoth),
            ] {
                let id = e.id.clone();
                let kind = e.kind;
                let rev = record.revision;
                r = r.child(button(
                    cx,
                    format!("{name}-{key}"),
                    "",
                    name,
                    false,
                    move |s, _, _| {
                        let id = id.clone();
                        s.revise_save(move |store| {
                            store
                                .resolve_if(kind, &id, choice, Some(rev))
                                .map(|_| ())
                                .map_err(msg)
                        })
                    },
                ));
            }
        } else if self.saves.section == Section::Saved {
            let kind = e.kind;
            let id = e.id.clone();
            let item = record.clone();
            r = r.child(button(
                cx,
                format!("group-{key}"),
                "folder-plus",
                "Collections",
                false,
                move |s, _, _| s.saves.edit = Some(item.clone()),
            ));
            r = r.child(button(
                cx,
                format!("unsave-{key}"),
                "bookmark-minus",
                "Unsave",
                false,
                move |s, _, _| {
                    let id = id.clone();
                    s.revise_save(move |store| store.unsave(kind, &id).map(|_| ()).map_err(msg))
                },
            ));
        } else {
            if self.saves.section == Section::GitHub
                && matches!(e.kind, Kind::Creator | Kind::Favorite)
            {
                use mw_sdk::account_sync::Action;
                let action = match (e.kind, record.remote) {
                    (Kind::Creator, Some(true)) => Action::Unfollow,
                    (Kind::Creator, _) => Action::Follow,
                    (_, Some(true)) => Action::Unstar,
                    _ => Action::Star,
                };
                let target = e.id.clone();
                r = r.child(button(
                    cx,
                    format!("review-{key}"),
                    "eye",
                    format!("Review {action}"),
                    false,
                    move |s, _, _| s.preview_account(action, target.clone()),
                ));
            }
            let mut file = e.clone();
            if !e.url.is_empty() {
                file.id = e.url.clone();
                r = r.child(button(
                    cx,
                    format!("file-{key}"),
                    "bookmark",
                    "File locally",
                    false,
                    move |s, _, _| s.file_local(file.clone()),
                ));
            }
        }
        if mw_sdk::browser::public_page(&e.url).is_ok() {
            let url = e.url.clone();
            r = r.child(button(
                cx,
                format!("saved-preview-{key}"),
                "globe",
                "View",
                false,
                move |s, w, cx| s.show_page(&url, w, cx),
            ));
        }
        if e.url.starts_with("https://") {
            let url = e.url.clone();
            r = r.child(button(
                cx,
                format!("saved-go-{key}"),
                "external-link",
                "Open",
                false,
                move |_, _, cx| cx.open_url(&url),
            ));
        }
        r
    }
}
