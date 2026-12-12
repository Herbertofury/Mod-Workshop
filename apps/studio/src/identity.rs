use super::*;
use mw_sdk::browser::dock::site::Page;
use mw_sdk::lab::{self, Preferences, SITES, Site};
pub struct Accounts {
    pub prefs: Preferences,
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
        let prefs = Preferences::load();
        let notice = prefs.as_ref().err().cloned().unwrap_or_default();
        Self {
            prefs: prefs.unwrap_or_default(),
            notice,
            results: Vec::new(),
            filter: None,
            listing: input(w, cx, "Project permalink", String::new()),
            query: input(w, cx, "Search private files", String::new()),
            creator: input(w, cx, "Creator", String::new()),
            license: input(w, cx, "License label", String::new()),
        }
    }
}
impl Studio {
    pub fn filter_private(&mut self, site: Option<Site>, cx: &mut Context<Self>) {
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
        self.accounts.notice = "Inspecting original…".into();
        std::thread::spawn(move || {
            let result = lab::intake(&root, &file, &url, meta, link);
            post(&tx, move |s, cx| {
                if epoch == s.epoch && s.l.tab == Tab::Accounts && s.accounts.prefs.allows(site) {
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
        let mut pane=col().flex_1().id("account-view").overflow_y_scroll().p(px(23.)).gap(px(8.))
            .child(line("Accounts").font_weight(FontWeight::SEMIBOLD).text_size(px(19.)))
            .child(label("OPEN3DLAB NETWORK   /   PRIVATE SOURCES"))
            .child(line("One network account   ·   Choose Remember Me on each site that asks."))
            .child(small("Sign in opens the site inside Workshop. Use Visit to return with the same Windows-encrypted profile."))
            .child(small("The embedded browser is experimental. Use the external option for sign-in on your usual browser."))
            .child(small("Use your case-sensitive username. The sites require adult access. Private files stay out of public searches and exports."));
        for site in SITES {
            let enabled = a.prefs.allows(site);
            let mut item = row()
                .h(px(59.))
                .flex_shrink_0()
                .bg(rgb(PANEL))
                .border_b_1()
                .border_color(rgb(LINE))
                .px(px(12.))
                .child(if enabled {
                    self.source_icon(site.id, 22.)
                } else {
                    glyph("lock")
                        .size(px(18.))
                        .text_color(rgb(MID))
                        .into_any_element()
                })
                .child(
                    col()
                        .flex_1()
                        .child(line(site.name).font_weight(FontWeight::SEMIBOLD))
                        .child(small(site.domain)),
                );
            if enabled {
                item = item.child(button(
                    cx,
                    format!("visit-{}", site.id),
                    "globe",
                    "Visit",
                    false,
                    move |s, w, cx| s.start_site(site.id, Page::Home, w, cx),
                ));
            }
            item = item.child(button(
                cx,
                format!("enable-{}", site.id),
                if enabled { "square-check" } else { "square" },
                if enabled { "Enabled" } else { "Enable" },
                enabled,
                move |s, _, _| match s.accounts.prefs.set(site, !enabled) {
                    Ok(()) => {
                        s.accounts.results.clear();
                        s.accounts.filter = None;
                        if enabled {
                            s.icons.remove(site.id);
                            s.requested_icons.remove(site.id);
                        } else {
                            s.fetch_icons()
                        }
                        s.accounts.notice = format!(
                            "{}  /  Access {}",
                            site.name,
                            if enabled { "off" } else { "on" }
                        );
                    }
                    Err(e) => s.accounts.notice = e,
                },
            ));
            item = item.child(button(
                cx,
                format!("outside-{}", site.id),
                "external-link",
                "External",
                false,
                move |_, _, cx| cx.open_url(&site.login()),
            ));
            item = item.child(primary(button(
                cx,
                format!("login-{}", site.id),
                "log-in",
                "Sign in",
                false,
                move |s, w, cx| {
                    if let Err(e) = s.accounts.prefs.set(site, true) {
                        s.accounts.notice = e;
                        return;
                    }
                    s.fetch_icons();
                    s.start_site(site.id, Page::SignIn, w, cx)
                },
            )));
            pane = pane.child(item);
        }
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
                            "external-link",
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
        pane.child(label("GITHUB"))
            .child(
                row()
                    .child(button(
                        cx,
                        "account-check",
                        "user-round",
                        "Check sign-in",
                        false,
                        |s, _, _| s.check_account(None),
                    ))
                    .child(small(self.account_label.clone()).flex_1()),
            )
            .into_any_element()
    }
}
