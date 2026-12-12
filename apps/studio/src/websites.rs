//! Group public catalog links around the account that actually signs them in.
use super::*;
use directory::{Route, SiteGroup};
use mw_sdk::lab::{SITES, Site};
// Only a local directory shortcut. Nothing from a private profile, library or
// browsing history is queried here or passed to a public provider.
fn match_network(query: &str, preferred: Site) -> Option<Site> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(preferred);
    }
    let key = q
        .trim_start_matches("https://")
        .trim_start_matches("www.")
        .trim_end_matches('/')
        .replace([' ', '.', '-', '_'], "");
    if key.is_empty() {
        return None;
    }
    let mut matched = SITES.iter().copied().filter(|s| {
        [
            s.id.to_string(),
            s.domain.replace('.', ""),
            s.login().trim_start_matches("https://").replace('.', ""),
        ]
        .iter()
        .any(|name| name.contains(&key))
    });
    if let Some(first) = matched.next() {
        return Some(if matched.any(|other| other == preferred) {
            preferred
        } else {
            first
        });
    }
    ["open3dlabnetwork", "privatesources", "18+", "adult"]
        .iter()
        .any(|name| name.contains(&key))
        .then_some(preferred)
}
impl Studio {
    fn network_row(&self, selected: Site, cx: &mut C) -> Div {
        let enabled = self.accounts.prefs.allows(selected);
        let mut choices = row().gap(px(3.));
        for site in SITES {
            let has_icon = self.icons.contains_key(site.id);
            let mut label = button(
                cx,
                format!("web-choice-{}", site.id),
                "",
                "",
                site == selected,
                move |s, _, _| {
                    s.saves.websites.chosen = Some(site);
                    s.accounts.network_site = site;
                    s.accounts.notice.clear();
                },
            )
            .gap(px(5.))
            .px(px(7.));
            if has_icon {
                label = label.child(self.source_icon(site.id, 16.))
            }
            choices = choices.child(label.child(line(site.name)));
        }
        let mut actions = row()
            .gap(px(5.))
            .child(line("Open3DLab Network").font_weight(FontWeight::SEMIBOLD))
            .child(spacer())
            .child(choices)
            .child(button(
                cx,
                "web-private-controls",
                "settings-2",
                "",
                false,
                move |s, w, cx| {
                    s.accounts.network_site = selected;
                    s.section(Section::Private, w, cx)
                },
            ));
        actions = actions.child(button(
            cx,
            "web-network-login",
            "log-in",
            format!("Sign in · {}", selected.name),
            true,
            move |s, w, cx| s.open_network(selected, Page::SignIn, w, cx),
        ));
        if enabled {
            actions = actions.child(button(
                cx,
                "web-network-visit",
                "globe",
                "Visit",
                false,
                move |s, w, cx| s.open_network(selected, Page::Home, w, cx),
            ))
        }
        let tip = if enabled {
            format!(
                "Private  ·  {}  ·  Use your network username and Remember Me. Choose Visit to return.",
                selected.domain
            )
        } else {
            format!(
                "Private  ·  18+  ·  Sign in enables only {}. Use your network username and Remember Me.",
                selected.domain
            )
        };
        row()
            .w_full()
            .h(px(70.))
            .flex_shrink_0()
            .px(px(18.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(if self.icons.contains_key(selected.id) {
                self.source_icon(selected.id, 22.)
            } else {
                glyph("lock")
                    .size(px(20.))
                    .text_color(rgb(GOLD))
                    .into_any_element()
            })
            .child(col().flex_1().gap(px(2.)).child(actions).child(small(tip)))
    }
}

#[derive(Default)]
pub(super) struct Websites {
    pub(super) only_accounts: bool,
    chosen: Option<Site>,
    groups: Vec<SiteGroup>,
    rows: Vec<(usize, Option<usize>)>,
    toggles: BTreeSet<&'static str>,
    query: String,
    error: Option<String>,
}
impl Websites {
    pub(super) fn filter(&mut self, query: &str) {
        if query != self.query {
            self.query = query.to_owned();
            self.chosen = None;
            self.toggles.clear()
        }
        self.error = None;
        self.groups = directory::groups(query, self.only_accounts).unwrap_or_else(|e| {
            self.error = Some(e);
            vec![]
        });
        self.flatten()
    }
    fn open(&self, g: &SiteGroup) -> bool {
        g.reveal ^ self.toggles.contains(g.primary.id.as_str())
    }
    fn flatten(&mut self) {
        self.rows.clear();
        for (i, g) in self.groups.iter().enumerate() {
            self.rows.push((i, None));
            if self.open(g) {
                self.rows
                    .extend((0..g.related.len()).map(|child| (i, Some(child))))
            }
        }
    }
    fn toggle(&mut self, primary: &'static str) {
        if !self.toggles.remove(primary) {
            self.toggles.insert(primary);
        }
        self.flatten()
    }
}
fn count_label(g: &SiteGroup) -> String {
    let n = g.related.len();
    let what = match (g.primary.id.as_str(), n) {
        ("github", 1) => "repository",
        ("github", _) => "repositories",
        ("itch", 1) => "page",
        ("itch", _) => "creator pages",
        (_, 1) => "site",
        _ => "sites",
    };
    format!("{n} {what}")
}
impl Studio {
    pub(super) fn websites_panel(&self, panel: Div, linebar: Div, cx: &mut C) -> AnyElement {
        let view = &self.saves.websites;
        if let Some(e) = &view.error {
            return panel.child(line(e.clone())).into_any_element();
        }
        let network = view
            .chosen
            .or_else(|| match_network(&view.query, self.accounts.network_site));
        let count = view.groups.len() + usize::from(network.is_some());
        let accounts = view
            .groups
            .iter()
            .filter(|g| g.primary.login.is_some())
            .count()
            + usize::from(network.is_some());
        let noun = if accounts == 1 { "sign-in" } else { "sign-ins" };
        let heading = if view.only_accounts {
            format!("{accounts} {noun}")
        } else {
            let unit = if count == 1 { "site" } else { "sites" };
            format!("{count} {unit}  ·  {accounts} {noun}")
        };
        let linebar = linebar
            .child(small(heading))
            .child(button(
                cx,
                "only-account-sites",
                "log-in",
                "Sign-ins only",
                view.only_accounts,
                |s, _, _| {
                    s.saves.websites.only_accounts = !s.saves.websites.only_accounts;
                    s.saves.reindex();
                },
            ))
            .child(button(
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
            "Expand a site for its creators and projects. External opens your usual browser. Loading icons contacts the listed sites.".to_owned()
        } else {
            self.saves.art_status.clone()
        };
        let panel = panel
            .child(linebar)
            .child(small(notice).px(px(19.)).mb(px(7.)))
            .when_some(network, |p, site| p.child(self.network_row(site, cx)));
        if view.rows.is_empty() && network.is_some() {
            return panel.into_any_element();
        }
        if view.rows.is_empty() {
            return panel
                .child(
                    col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(px(10.))
                        .child(glyph("search").size(px(24.)))
                        .child(line("No matching sites"))
                        .child(button(
                            cx,
                            "clear-sites",
                            "x",
                            "Reset filters",
                            false,
                            |s, w, cx| {
                                s.saves.websites.only_accounts = false;
                                s.saves
                                    .filter
                                    .update(cx, |field, cx| field.set_value("", w, cx));
                                s.saves.search.clear();
                                s.saves.reindex()
                            },
                        )),
                )
                .into_any_element();
        }
        panel
            .child(
                uniform_list(
                    "account-directory",
                    view.rows.len(),
                    cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                        let view = &s.saves.websites;
                        range
                            .filter_map(|index| {
                                let (group, item) = *view.rows.get(index)?;
                                let g = view.groups.get(group)?;
                                Some(if let Some(i) = item {
                                    s.related_site(g.related[i], cx)
                                } else {
                                    s.account_group(g, view.open(g), cx)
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
    fn visit_link(&self, site: &'static Route, cx: &mut C) -> Stateful<Div> {
        let internal = eligible(site, Page::Home);
        let preview = site.login.is_none() && mw_sdk::browser::public_page(&site.home).is_ok();
        button(
            cx,
            format!("home-{}", site.id),
            if internal || preview {
                "globe"
            } else {
                "external-link"
            },
            "Visit",
            false,
            move |s, w, cx| {
                if internal {
                    s.start_site(&site.id, Page::Home, w, cx)
                } else if preview {
                    s.show_page(&site.home, w, cx)
                } else {
                    cx.open_url(&site.home)
                }
            },
        )
    }
    fn related_site(&self, site: &'static Route, cx: &mut C) -> Div {
        row()
            .w_full()
            .h(px(62.))
            .bg(rgb(0x101214))
            .pl(px(36.))
            .pr(px(18.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                glyph("corner-down-right")
                    .text_color(rgb(MID))
                    .size(px(14.)),
            )
            .child(self.source_icon(&site.id, 18.))
            .child(
                col()
                    .flex_1()
                    .child(line(site.name.clone()).font_weight(FontWeight::MEDIUM))
                    .child(small(
                        site.home
                            .trim_end_matches('/')
                            .trim_start_matches("https://")
                            .to_string(),
                    )),
            )
            .child(button(
                cx,
                format!("visit-external-{}", site.id),
                "external-link",
                "External",
                false,
                move |_, _, cx| cx.open_url(&site.home),
            ))
            .child(self.visit_link(site, cx))
    }
    fn account_group(&self, g: &SiteGroup, open: bool, cx: &mut C) -> Div {
        let site = g.primary;
        let tip = match site.login.as_deref() {
            Some("https://github.com/login") => {
                "Use one GitHub account for all listed repositories."
            }
            Some("https://itch.io/login") => "One account for creators, packs and purchases.",
            Some("https://account.adobe.com/") => {
                "Use your Adobe account for Mixamo, Substance 3D Assets and Adobe Fonts."
            }
            Some("https://www.reallusion.com/member/") => {
                "Content Store, Marketplace and ActorCore share a Reallusion account."
            }
            _ => site.note.as_str(),
        };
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
                    .child(line(g.name).font_weight(FontWeight::SEMIBOLD))
                    .child(small(tip.to_owned())),
            );
        let internal = eligible(site, Page::SignIn);
        if !g.related.is_empty() {
            r = r.child(button(
                cx,
                format!("account-expand-{}", site.id),
                if open {
                    "chevron-down"
                } else {
                    "chevron-right"
                },
                count_label(g),
                open,
                move |s, _, _| s.saves.websites.toggle(&site.id),
            ));
        }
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
        if g.has_home() {
            r = r.child(self.visit_link(site, cx))
        }
        r
    }
}
#[cfg(test)]
mod tests {
    use super::{SITES, Websites, match_network};
    #[test]
    fn private_account_by_name_or_domain_in_both_login_filters() {
        let [open, smut, sfm] = SITES;
        let mut d = Websites::default();
        for logins in [true, false] {
            d.only_accounts = logins;
            for (q, site) in [
                ("smut", smut),
                ("SMUTBASE", smut),
                ("smutba.se", smut),
                ("https://smutba.se/", smut),
                ("sfm lab", sfm),
                ("open3dlab", open),
                ("sfmlab.com", sfm),
            ] {
                d.filter(q);
                assert_eq!(match_network(&d.query, open), Some(site));
                assert!(d.groups.iter().all(|g| !g.primary.private));
            }
        }
        assert_eq!(match_network("", smut), Some(smut));
        assert_eq!(match_network("network", sfm), Some(sfm));
        assert_eq!(match_network("LimeZu", smut), None);
        assert_eq!(match_network("github", sfm), None);
        assert_eq!(match_network("example.org", smut), None);
    }
    use std::collections::BTreeSet;
    #[test]
    fn expand_once_match_creator_then_reset() {
        let mut d = Websites::default();
        d.filter("");
        let n = d.groups.len();
        assert_eq!(d.rows.len(), n);
        d.toggle("itch");
        assert_eq!(d.rows.len(), n + 17);
        d.toggle("github");
        assert_eq!(d.rows.len(), n + 38);
        d.toggle("itch");
        assert_eq!(d.rows.len(), n + 21);
        d.filter("LimeZu");
        assert_eq!(d.rows, vec![(0, None), (0, Some(0))]);
        d.toggle("itch");
        assert_eq!(d.rows, vec![(0, None)]);
        d.filter("");
        assert_eq!(d.rows.len(), n);
        d.only_accounts = true;
        d.filter("");
        assert!(d.groups.iter().all(|r| r.primary.login.is_some()));
        assert_eq!(
            d.rows.len(),
            d.groups
                .iter()
                .map(|g| &g.primary.login)
                .collect::<BTreeSet<_>>()
                .len()
        );
    }
}
