use super::*;
use mw_sdk::browser::dock::site::{Page, eligible};
use mw_sdk::{
    directory, github_saves,
    library::follows::{Decision, Entry, Kind, Record, Store},
};
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Websites,
    Private,
    Saved,
    GitHub,
    Hub,
}
pub struct Saves {
    pub section: Section,
    pub filter: Entity<InputState>,
    pub search: String,
    pub kind: Option<Kind>,
    pub entries: Vec<Record>,
    pub items: Vec<usize>,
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
        Self {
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
        self.items = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                (r.saved || r.conflict)
                    && self.kind.is_none_or(|k| r.entry.kind == k)
                    && (self.search.is_empty()
                        || r.entry.title.to_lowercase().contains(&self.search)
                        || r.entry.id.to_lowercase().contains(&self.search)
                        || r.entry
                            .collections
                            .iter()
                            .any(|c| c.to_lowercase().contains(&self.search)))
            })
            .map(|(i, _)| i)
            .collect();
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
        self.saves.section = section;
        self.saves.kind = None;
        self.saves.status.clear();
        self.saves.loaded.clear();
        self.saves.entries.clear();
        self.saves.search.clear();
        self.saves.filter.update(cx, |i, cx| i.set_value("", w, cx));
        self.saves.generation += 1;
        self.saves.reindex();
        if matches!(section, Section::Saved | Section::GitHub | Section::Hub) {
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
                    github_saves::store(&root)?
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
                github_saves::store(&root)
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
            if let Some(before) = store
                .list()
                .map_err(msg)?
                .into_iter()
                .find(|r| r.entry.kind == entry.kind && r.entry.id == entry.id)
            {
                entry.collections = before.entry.collections;
            }
            if !collection.trim().is_empty() && !entry.collections.contains(&collection) {
                entry.collections.push(collection);
            }
            let r = store.save(entry).map_err(msg)?;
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
        let panel = col().flex_1().child(tabs);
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
            let sites = match directory::search(&self.saves.search) {
                Ok(sites) => sites,
                Err(e) => return panel.child(line(e)).into_any_element(),
            };
            let count = sites.len();
            linebar = linebar.child(small(format!("{count} sites"))).child(button(
                cx,
                "fetch-icons",
                "image",
                if self.saves.fetching {
                    "Loading icons…"
                } else {
                    "Get site icons"
                },
                false,
                |s, _, _| s.directory_art(s.saves.search.clone(), true),
            ));
            let notice = if self.saves.art_status.is_empty() {
                "Workshop uses a separate site profile. External opens your usual browser. Site icons contact the listed sites."
                    .to_owned()
            } else {
                self.saves.art_status.clone()
            };
            return panel
                .child(linebar)
                .child(small(notice).px(px(19.)).mb(px(12.)))
                .child(
                    uniform_list(
                        "account-directory",
                        count,
                        cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|i| s.website_row(sites[i], cx))
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&self.saves.scroll)
                    .flex_1()
                    .min_h_0()
                    .w_full(),
                )
                .into_any_element();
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
                        "external-link",
                        "Sign in",
                        false,
                        |_, _, cx| cx.open_url("https://huggingface.co/login"),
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
        let mut filters = row().px(px(18.)).pb(px(8.)).flex_shrink_0();
        for (label, kind) in [
            ("All", None),
            ("Favorites", Some(Kind::Favorite)),
            ("Creators", Some(Kind::Creator)),
            ("Collections", Some(Kind::Collection)),
        ] {
            filters = filters.child(button(
                cx,
                format!("saved-filter-{label}"),
                "",
                label,
                self.saves.kind == kind,
                move |s, _, _| {
                    s.saves.kind = kind;
                    s.saves.reindex();
                },
            ));
        }
        filters = filters.child(small(format!("{} shown", self.saves.items.len())));
        panel
            .child(linebar)
            .child(filters)
            .child(small(self.saves.status.clone()).px(px(18.)).pb(px(8.)))
            .child(
                uniform_list(
                    "account-saves",
                    self.saves.items.len(),
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| s.saved_row(&s.saves.entries[s.saves.items[index]], cx))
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
    fn website_row(&self, site: &'static directory::Route, cx: &mut C) -> Div {
        let mut r = row()
            .w_full()
            .h(px(62.))
            .px(px(18.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(self.source_icon(&site.id, 22.))
            .child(
                col()
                    .flex_1()
                    .child(line(site.name.clone()).font_weight(FontWeight::SEMIBOLD))
                    .child(small(site.note.clone())),
            );
        let internal = eligible(site, Page::SignIn);
        if let Some(link) = &site.library {
            r = r.child(button(
                cx,
                format!("owned-{}", site.id),
                "library",
                "My library",
                false,
                move |s, w, cx| {
                    if eligible(site, Page::Library) {
                        s.start_site(&site.id, Page::Library, w, cx)
                    } else {
                        cx.open_url(link)
                    }
                },
            ));
        }
        if let Some(link) = &site.login {
            r = r.child(button(
                cx,
                format!("auth-{}", site.id),
                if internal { "log-in" } else { "external-link" },
                "Sign in",
                true,
                move |s, w, cx| {
                    if internal {
                        s.start_site(&site.id, Page::SignIn, w, cx)
                    } else {
                        cx.open_url(link)
                    }
                },
            ));
            if internal {
                r = r.child(button(
                    cx,
                    format!("auth-ext-{}", site.id),
                    "external-link",
                    "External",
                    false,
                    move |_, _, cx| cx.open_url(link),
                ));
            }
        }
        r.child(button(
            cx,
            format!("home-{}", site.id),
            if internal { "globe" } else { "external-link" },
            "Visit",
            false,
            move |s, w, cx| {
                if internal {
                    s.start_site(&site.id, Page::Home, w, cx)
                } else {
                    cx.open_url(&site.home)
                }
            },
        ))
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
            e.id.split('/').next().unwrap_or("")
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
