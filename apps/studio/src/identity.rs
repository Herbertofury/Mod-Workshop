use super::*;
use mw_sdk::browser::dock::site::Page;
use mw_sdk::lab::{self, Preferences, SITES, Site};
pub struct Accounts {
    pub prefs: Preferences,
    pub network_site: Site,
    operation: u64,
    pub listing: Entity<InputState>,
    pub query: Entity<InputState>,
    pub creator: Entity<InputState>,
    pub license: Entity<InputState>,
    pub results: Vec<Asset>,
    pub filter: Option<Site>,
    pub notice: String,
}
impl Accounts {
    pub fn new(w: &mut Window, cx: &mut Context<Studio>) -> Self {
        let prefs = if fixture_check() {
            Ok(Preferences::default())
        } else {
            Preferences::load()
        };
        let notice = prefs.as_ref().err().cloned().unwrap_or_default();
        let prefs = prefs.unwrap_or_default();
        let network_site = SITES
            .into_iter()
            .find(|site| prefs.allows(*site))
            .unwrap_or(SITES[0]);
        let query = input(w, cx, "Search private files", String::new());
        cx.subscribe_in(&query, w, |s, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) && s.saves.section == Section::Private
            {
                s.filter_private(s.accounts.filter, cx)
            }
        })
        .detach();
        Self {
            prefs,
            network_site,
            operation: 0,
            notice,
            results: Vec::new(),
            filter: None,
            listing: input(w, cx, "Project permalink", String::new()),
            query,
            creator: input(w, cx, "Creator", String::new()),
            license: input(w, cx, "License label", String::new()),
        }
    }
}
impl Studio {
    pub(super) fn open_network(&mut self, site: Site, page: Page<'_>, w: &mut Window, cx: &mut C) {
        self.accounts.network_site = site;
        if !self.accounts.prefs.allows(site)
            && let Err(e) = self.accounts.prefs.set(site, true)
        {
            self.accounts.notice = e.clone();
            self.status = e;
            return;
        }
        self.fetch_icons();
        self.start_site(site.id, page, w, cx)
    }
    pub fn filter_private(&mut self, site: Option<Site>, cx: &mut Context<Self>) {
        self.accounts.operation += 1;
        let operation = self.accounts.operation;
        let generation = self.saves.generation;
        self.accounts.filter = site;
        self.accounts.results.clear();
        let query = self.accounts.query.read(cx).value().trim().to_owned();
        let root = self.root();
        let tx = self.tx.clone();
        let epoch = self.epoch;
        let prefs = self.accounts.prefs.clone();
        self.accounts.notice = "Reading local files…".into();
        std::thread::spawn(move || {
            let result = lab::private_search(&root, &prefs, site, &query);
            post(&tx, move |s, _| {
                if epoch != s.epoch
                    || s.accounts.operation != operation
                    || s.saves.generation != generation
                    || s.saves.section != Section::Private
                    || s.accounts.filter != site
                    || s.accounts.prefs.enabled != prefs.enabled
                    || s.l.tab != Tab::Accounts
                {
                    return;
                }
                match result {
                    Ok(assets) => {
                        s.accounts.notice =
                            format!("{} private results  /  First 100", assets.len());
                        s.accounts.results = assets;
                    }
                    Err(e) => s.accounts.notice = e,
                }
            });
        });
    }
    pub fn import_private(&mut self, link: bool, cx: &mut Context<Self>) {
        let url = self.accounts.listing.read(cx).value().trim().to_owned();
        let site = match lab::identify(&url) {
            Ok((site, ..)) if self.accounts.prefs.allows(site) => site,
            Ok(_) => {
                self.accounts.notice = "Enable this source first".into();
                return;
            }
            Err(e) => {
                self.accounts.notice = e;
                return;
            }
        };
        let Some(file) = rfd::FileDialog::new()
            .set_title("Select your authorized original")
            .pick_file()
        else {
            return;
        };
        let meta = mw_sdk::provenance::Provenance {
            creator: Some(self.accounts.creator.read(cx).value().to_string()),
            license: Some(self.accounts.license.read(cx).value().to_string()),
            ..Default::default()
        };
        let epoch = self.epoch;
        let tx = self.tx.clone();
        let root = self.root();
        let generation = self.saves.generation;
        self.accounts.notice = "Inspecting original…".into();
        std::thread::spawn(move || {
            let result = lab::intake(&root, &file, &url, meta, link);
            post(&tx, move |s, cx| {
                if epoch == s.epoch
                    && s.l.tab == Tab::Accounts
                    && s.saves.generation == generation
                    && s.saves.section == Section::Private
                    && s.accounts.prefs.allows(site)
                {
                    match result {
                        Ok(_) => s.filter_private(Some(site), cx),
                        Err(e) => s.accounts.notice = e,
                    }
                }
            });
        });
    }
    pub(super) fn accounts_view(&self, cx: &mut C) -> AnyElement {
        let a = &self.accounts;
        let site = a.network_site;
        let enabled = a.prefs.allows(site);
        let mut destinations = row().gap(px(5.)).flex_wrap();
        for choice in SITES {
            let selected = choice == site;
            let icon = if a.prefs.allows(choice) {
                self.source_icon(choice.id, 17.)
            } else {
                glyph("lock").size(px(14.)).into_any_element()
            };
            destinations = destinations.child(
                button(
                    cx,
                    format!("network-{}", choice.id),
                    "",
                    "",
                    selected,
                    move |s, _, _| {
                        s.accounts.network_site = choice;
                        s.accounts.notice.clear();
                    },
                )
                .child(icon)
                .child(line(choice.name)),
            );
        }
        let mut actions = row()
            .flex_shrink_0()
            .gap(px(5.))
            .child(button(
                cx,
                "network-enabled",
                if enabled { "square-check" } else { "square" },
                if enabled { "Enabled" } else { "Enable" },
                enabled,
                move |s, _, _| match s.accounts.prefs.set(site, !enabled) {
                    Ok(()) => {
                        s.accounts.operation += 1;
                        s.accounts.results.clear();
                        s.accounts.filter = None;
                        if enabled {
                            s.icons.remove(site.id);
                            s.requested_icons.remove(site.id);
                        } else {
                            s.fetch_icons()
                        }
                        s.accounts.notice = format!(
                            "{}    /    Access {}",
                            site.name,
                            if enabled { "off" } else { "on" }
                        );
                    }
                    Err(e) => s.accounts.notice = e,
                },
            ))
            .child(div().mx(px(3.)).h(px(16.)).w(px(1.)).bg(rgb(LINE)));
        if enabled {
            actions = actions.child(button(
                cx,
                "network-visit",
                "globe",
                "Visit",
                false,
                move |s, w, cx| s.start_site(site.id, Page::Home, w, cx),
            ))
        }
        actions = actions
            .child(button(
                cx,
                "network-external",
                "external-link",
                "External",
                false,
                move |_, _, cx| cx.open_url(&site.login()),
            ))
            .child(primary(button(
                cx,
                "network-auth",
                "log-in",
                format!("Sign in at {}", site.domain),
                false,
                move |s, w, cx| s.open_network(site, Page::SignIn, w, cx),
            )));
        let mut pane=col().flex_1().id("account-view").overflow_y_scroll().p(px(20.)).gap(px(9.))
            .child(row().child(glyph("lock").text_color(rgb(GOLD))).child(line("Open3DLab Network").font_weight(FontWeight::SEMIBOLD).text_size(px(16.))))
            .child(line("One account for three sites. Choose where to sign in."))
            .child(destinations)
            .child(actions)
            .child(small("Sign in enables the selected adult site. Use your case-sensitive username and choose Remember Me."))
            .child(small("Return with Visit in the same profile. Each domain can request its own sign-in. External uses your usual browser."))
            .child(small("The embedded browser is experimental. Private files stay out of public searches and exports."));
        if !a.notice.is_empty() {
            pane = pane.child(line(a.notice.clone()).text_color(rgb(GOLD)))
        }
        if !a.prefs.enabled.is_empty() {
            pane=pane.child(label("PRIVATE LIBRARY"))
                .child(row().child(div().flex_1().child(Input::new(&a.listing).cleanable(true)))
                    .child(button(cx,"private-copy","plus","Import",false,|s,_,cx|s.import_private(false,cx)))
                    .child(button(cx,"private-link","link","Link file",false,|s,_,cx|s.import_private(true,cx))))
                .child(row().child(div().flex_1().child(Input::new(&a.creator))).child(div().flex_1().child(Input::new(&a.license))))
                .child(small("Choose a file you obtained directly from its publisher. License labels remain unverified."));
            let mut filters = row()
                .child(div().flex_1().child(Input::new(&a.query).cleanable(true)))
                .child(button(
                    cx,
                    "private-all",
                    "search",
                    "All enabled",
                    a.filter.is_none(),
                    |s, _, cx| s.filter_private(None, cx),
                ));
            for site in SITES {
                if a.prefs.allows(site) {
                    filters = filters.child(button(
                        cx,
                        format!("filter-{}", site.id),
                        "",
                        site.name,
                        a.filter == Some(site),
                        move |s, _, cx| s.filter_private(Some(site), cx),
                    ));
                }
            }
            pane = pane.child(filters);
            for asset in &a.results {
                let path = asset.source.url.clone();
                let id = asset.id.clone();
                pane = pane.child(
                    row()
                        .h(px(39.))
                        .bg(rgb(PANEL))
                        .px(px(8.))
                        .flex_shrink_0()
                        .child(line(asset.name.clone()).flex_1())
                        .child(self.source_icon(&asset.source.site, 16.))
                        .child(small(
                            Site::from_id(&asset.source.site)
                                .map(|s| s.name)
                                .unwrap_or("Local"),
                        ))
                        .child(small(asset.format.clone()))
                        .child(small(bytes(asset.bytes)))
                        .child(button(
                            cx,
                            format!("view-{id}"),
                            "globe",
                            "Listing",
                            false,
                            move |s, w, cx| {
                                if let Ok((site, page, _)) = lab::identify(&path) {
                                    s.start_site(site.id, Page::Listing(&page), w, cx)
                                }
                            },
                        )),
                );
            }
        }
        pane.into_any_element()
    }
}
