use super::*;
#[path = "catalog_controls.rs"]
mod catalog_controls;
pub(super) use catalog_controls::Overlay;
#[path = "identity.rs"]
mod identity;
#[path = "panels.rs"]
mod panels;
#[path = "saves.rs"]
mod saves;
#[path = "site.rs"]
mod site;
pub(super) use site::SitePane;
#[path = "sorting.rs"]
mod sorting;
#[path = "viewer.rs"]
mod viewer;
pub(super) use viewer::Viewer;
#[path = "workspace.rs"]
mod workspace;
pub(super) use workspace::{Resize, Split, Workspace};
#[path = "web.rs"]
mod web;
pub(super) use identity::Accounts;
pub(super) use saves::{Saves, Section};
pub(super) use web::{Web, WebLayout};
const BLACK: u32 = 0x0b0c0e;
const PANEL: u32 = 0x131518;
const SURFACE: u32 = 0x1c1f23;
const LINE: u32 = 0x2b2e33;
const MID: u32 = 0x949ba5;
const TEXT: u32 = 0xe3e6ea;
const WHITE: u32 = 0xf7f9fb;
const GOLD: u32 = 0xf1bd65;
const TINT: u32 = 0x332b20;
const GREEN: u32 = 0x86d3ae;
pub fn known<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if s.trim().is_empty() { fallback } else { s }
}
fn bytes(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.2} GB", n as f64 / 1073741824.)
    } else if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / 1048576.)
    } else {
        format!("{} KB", n.div_ceil(1024))
    }
}
fn row() -> Div {
    div().flex().flex_row().items_center().gap(px(8.))
}
fn col() -> Div {
    div().flex().flex_col().min_w_0().min_h_0()
}
fn spacer() -> Div {
    div().flex_1()
}
fn glyph(name: &str) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(16.))
        .text_color(rgb(0xb4bdca))
        .flex_shrink_0()
}
#[derive(IntoElement)]
struct ButtonIcon(String);
impl RenderOnce for ButtonIcon {
    fn render(self, w: &mut Window, _: &mut App) -> impl IntoElement {
        glyph(&self.0).text_color(w.text_style().color)
    }
}
fn line(t: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(t.into())
}
fn small(t: impl Into<SharedString>) -> Div {
    line(t).text_size(px(11.5)).text_color(rgb(MID))
}
fn label(t: impl Into<SharedString>) -> Div {
    small(t)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(10.5))
        .flex_shrink_0()
        .mt(px(11.))
        .mb(px(4.))
}
fn field(k: &str, v: &str) -> Div {
    row()
        .min_h(px(24.))
        .child(small(k.to_owned()).w(px(72.)).flex_shrink_0())
        .child(line(known(v, "Unknown").to_owned()).text_size(px(12.)))
}
type C<'a> = Context<'a, Studio>;
fn button(
    cx: &mut C,
    id: impl Into<SharedString>,
    icon: &str,
    text: impl Into<String>,
    active: bool,
    f: impl Fn(&mut Studio, &mut Window, &mut C) + 'static,
) -> Stateful<Div> {
    let text = text.into();
    row()
        .id(id.into())
        .h(px(30.))
        .flex_shrink_0()
        .px(px(8.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if active { GOLD } else { TEXT }))
        .bg(rgb(if active { TINT } else { PANEL }))
        .hover(|x| x.bg(rgb(0x292d32)).text_color(rgb(WHITE)))
        .active(|x| x.bg(rgb(0x393d43)))
        .when(!icon.is_empty(), |d| d.child(ButtonIcon(icon.to_owned())))
        .when(!text.is_empty(), |d| d.child(line(text)))
        .on_click(cx.listener(move |s, _, w, cx| {
            f(s, w, cx);
            cx.notify()
        }))
}
fn primary(btn: Stateful<Div>) -> Stateful<Div> {
    btn.justify_center().bg(rgb(GOLD)).text_color(rgb(0x211708))
}
fn panel() -> Div {
    col()
        .bg(rgb(PANEL))
        .h_full()
        .flex_shrink_0()
        .border_color(rgb(LINE))
}
fn src_name(k: &str) -> String {
    online::source_name(k).unwrap_or(k).to_owned()
}
impl Studio {
    fn source_icon(&self, key: &str, side: f32) -> AnyElement {
        let icon = div()
            .size(px(side))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center();
        if let Some(path) = self.icons.get(key) {
            let plate = matches!(
                key,
                "github"
                    | "github-icons"
                    | "free-sound-effects"
                    | "iconfinder"
                    | "fab"
                    | "unsplash"
                    | "framer"
                    | "radix"
                    | "adobe-fonts"
                    | "mixkit"
                    | "pond5"
                    | "modio"
            ) || path.components().any(|c| c.as_os_str() == "github-icons");
            return icon
                .when(plate, |x| x.bg(rgb(0xdadce0)).rounded(px(side * 0.5)))
                .child(
                    img(path.clone())
                        .size(px(if plate { side - 2. } else { side }))
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element();
        }
        icon.child(glyph("globe").size(px(side.min(19.))).text_color(rgb(MID)))
            .into_any_element()
    }
    fn site_line(&self, item: &Item) -> Div {
        row()
            .gap(px(5.))
            .min_w_0()
            .child(self.source_icon(item.site_id(), 14.))
            .child(small(item.site().to_owned()))
    }
    fn top(&self, cx: &mut C, width: f32) -> Div {
        let mut r = row()
            .h(px(49.))
            .px(px(12.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE));
        r = r
            .child(button(
                cx,
                "menu",
                "panel-left",
                "",
                self.overlay == Overlay::Nav,
                |s, w, _| s.toggle_nav(w),
            ))
            .child(
                row()
                    .w(px(if width < 1080. { 31. } else { 151. }))
                    .gap(px(9.))
                    .child(glyph("boxes").size(px(22.)).text_color(rgb(GOLD)))
                    .when(width >= 1080., |d| {
                        d.child(
                            line("Mod Workshop")
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                    }),
            );
        for (icon, title, t) in [
            ("compass", "Discover", Tab::Discover),
            ("library", "Library", Tab::Library),
            ("globe", "Browser", Tab::Browser),
            ("arrow-down-to-line", "Downloads", Tab::Downloads),
            ("map", "Map", Tab::Map),
            ("wrench", "Tools", Tab::Workstation),
            ("user-round", "Accounts", Tab::Accounts),
        ] {
            let active = self.l.tab == t;
            r = r.child(button(
                cx,
                title,
                if width < 1080. { "" } else { icon },
                title,
                active,
                move |s, w, cx| s.tab(t.clone(), w, cx),
            ));
        }
        r = r.child(spacer());
        if !self.pinned.is_empty() && width > 1130. {
            r = r.child(button(
                cx,
                "compare",
                "columns-2",
                format!("Compare  {}", self.pinned.len()),
                self.l.tab == Tab::Compare,
                |s, w, cx| s.tab(Tab::Compare, w, cx),
            ))
        }
        r.child(self.layout_menu(cx))
            .child(button(
                cx,
                "settings",
                "settings-2",
                "",
                self.l.tab == Tab::Settings,
                |s, w, cx| s.tab(Tab::Settings, w, cx),
            ))
            .child(primary(button(
                cx,
                "import",
                "plus",
                if width < 900. { "" } else { "Import" },
                false,
                |s, _, _| {
                    if let Some(v) = rfd::FileDialog::new()
                        .set_title("Import originals into the library")
                        .pick_files()
                    {
                        s.import(v)
                    }
                },
            )))
    }
    fn sidebar(&self, cx: &mut C) -> impl IntoElement {
        let mut p = panel()
            .w(px(202.))
            .border_r_1()
            .p(px(10.))
            .gap(px(2.))
            .id("nav")
            .overflow_y_scroll();
        p = p.child(label("WORKSPACE"));
        for (icon, title, t) in [
            ("hard-drive", "All assets", Tab::Library),
            ("star", "Favorites", Tab::Stars),
            ("columns-2", "Compare", Tab::Compare),
        ] {
            let count = match t {
                Tab::Library => self.local.len(),
                Tab::Stars => self
                    .local
                    .iter()
                    .filter(|a| matches!(a,Item::Local(i) if i.favorite))
                    .count(),
                _ => self.pinned.len(),
            };
            p = p.child(
                button(cx, title, icon, title, self.l.tab == t, move |s, w, cx| {
                    s.tab(t.clone(), w, cx)
                })
                .child(spacer())
                .child(small(count.to_string())),
            )
        }
        p = p.child(button(
            cx,
            "saved-links",
            "bookmark",
            "Saved online",
            self.l.tab == Tab::Accounts && self.saves.section == Section::Saved,
            |s, w, cx| {
                s.tab(Tab::Accounts, w, cx);
                s.section(Section::Saved, w, cx)
            },
        ));
        p = p.child(label("ONLINE SOURCES"));
        for k in std::iter::once(String::new()).chain(online::sources()) {
            let name = if k.is_empty() {
                "All sources".into()
            } else {
                src_name(&k)
            };
            let emblem = self.source_icon(&k, 17.);
            p = p.child(
                button(
                    cx,
                    format!("src-{k}"),
                    "",
                    "",
                    self.l.provider == k && self.l.tab == Tab::Discover,
                    move |s, w, cx| s.choose_provider(k.clone(), w, cx),
                )
                .child(emblem)
                .child(line(name)),
            );
        }
        p = p.child(label("COLLECTIONS"));
        let sets: BTreeSet<String> = self
            .local
            .iter()
            .filter_map(|i| {
                if let Item::Local(a) = i {
                    Some(a.collections.clone())
                } else {
                    None
                }
            })
            .flatten()
            .collect();
        for name in sets {
            let tab = Tab::Collection(name.clone());
            p = p.child(button(
                cx,
                format!("col-{name}"),
                "folder",
                name,
                self.l.tab == tab,
                move |s, w, cx| s.tab(tab.clone(), w, cx),
            ))
        }
        p = p.child(button(
            cx,
            "link",
            "folder-plus",
            "Link folder",
            false,
            |s, _, _| {
                if let Some(d) = rfd::FileDialog::new()
                    .set_title("Index a folder in place")
                    .pick_folder()
                {
                    s.import(vec![d])
                }
            },
        ));
        let web = self.l.tab == Tab::Discover;
        let (saved, history) = if web {
            (&self.l.saved, &self.l.history)
        } else {
            (&self.l.saved_local, &self.l.history_local)
        };
        if !saved.is_empty() {
            p = p.child(label("SAVED SEARCHES"))
        }
        for q in saved.clone() {
            p = p.child(button(
                cx,
                format!("saved-{q}"),
                "bookmark",
                q.clone(),
                false,
                move |s, w, cx| {
                    s.l.tab = if web { Tab::Discover } else { Tab::Library };
                    s.query(q.clone(), w, cx)
                },
            ))
        }
        p = p.child(label("RECENT"));
        for q in history.iter().take(6) {
            let q = q.to_owned();
            p = p.child(button(
                cx,
                format!("recent-{q}"),
                "clock",
                q.clone(),
                false,
                move |s, w, cx| {
                    s.l.tab = if web { Tab::Discover } else { Tab::Library };
                    s.query(q.clone(), w, cx)
                },
            ))
        }
        p
    }
    fn toolbar(&self, cx: &mut C, width: f32, dense: bool) -> Div {
        let mut a = row()
            .h(px(if dense { 41. } else { 54. }))
            .px(px(if dense { 8. } else { 14. }))
            .flex_shrink_0()
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.search)
                        .prefix(glyph("search").text_color(rgb(MID)))
                        .cleanable(true)
                        .aria_label("Search asset library"),
                ),
            )
            .child(
                button(
                    cx,
                    "go",
                    "arrow-right",
                    if width < 570. { "" } else { "Search" },
                    false,
                    |s, _, cx| s.submit(cx),
                )
                .bg(rgb(SURFACE)),
            );
        if width > 560. {
            a = a.child(button(
                cx,
                "save",
                "bookmark",
                "",
                (if self.l.tab == Tab::Discover {
                    &self.l.saved
                } else {
                    &self.l.saved_local
                })
                .contains(&self.l.q),
                |s, _, _| {
                    let saved = if s.l.tab == Tab::Discover {
                        &mut s.l.saved
                    } else {
                        &mut s.l.saved_local
                    };
                    if saved.contains(&s.l.q) {
                        saved.retain(|q| *q != s.l.q)
                    } else if !s.l.q.is_empty() {
                        saved.push(s.l.q.clone())
                    }
                    s.save()
                },
            ))
        }
        if self.l.tab == Tab::Discover {
            a = a.child(self.sources_menu(width, cx));
            a = a.child(button(
                cx,
                "free",
                if self.l.free {
                    "square-check"
                } else {
                    "square"
                },
                if width < 650. {
                    "Free"
                } else {
                    "Free assets only"
                },
                self.l.free,
                |s, _, cx| {
                    s.l.free = !s.l.free;
                    s.rebuild(cx);
                    s.save()
                },
            ))
        }
        let mut b = row()
            .px(px(if dense { 8. } else { 14. }))
            .h(px(if dense { 34. } else { 40. }))
            .flex_shrink_0()
            .gap(px(4.));
        let title = match &self.l.tab {
            Tab::Library => "Library",
            Tab::Discover => "Results",
            Tab::Stars => "Favorites",
            Tab::Compare => "Compare",
            Tab::Downloads => "Acquired",
            Tab::Collection(n) => n,
            Tab::Settings => "Preferences",
            Tab::Map => "Map",
            Tab::Workstation => "Tools",
            Tab::Accounts => "Accounts",
            Tab::Browser => "Browser",
        };
        b = b
            .when(width > 395., |d| {
                d.child(line(title.to_owned()).font_weight(FontWeight::SEMIBOLD))
            })
            .child(small(self.rows.len().to_string()))
            .child(spacer());
        if self.l.tab == Tab::Discover && self.more && !self.busy {
            b = b.child(button(
                cx,
                "more",
                "plus",
                if width < 570. { "" } else { "More" },
                false,
                |s, _, cx| s.request(true, cx),
            ))
        }
        if width > 405. || dense {
            b = b.child(self.type_menu(width, cx));
        }
        b = b.child(self.sort_picker(cx, width < 680.));
        if !dense {
            b = b
                .child(button(
                    cx,
                    "grid",
                    "layout-grid",
                    "",
                    !self.l.compact,
                    |s, _, _| {
                        if !s.l.compact {
                            s.l.large = !s.l.large
                        }
                        s.l.compact = false;
                        s.save()
                    },
                ))
                .child(button(cx, "list", "list", "", self.l.compact, |s, _, _| {
                    s.l.compact = true;
                    s.save()
                }));
        }
        b = b.child(button(
            cx,
            "inspector",
            "panel-right",
            "",
            self.overlay == Overlay::Inspect || self.l.inspector && self.split() == Split::Single,
            |s, w, _| s.toggle_inspector(w),
        ));
        b = b.child(button(
            cx,
            "toggle-constraints",
            "sliders-horizontal",
            "",
            self.l.filters_visible || self.l.filter != Default::default(),
            |s, _, _| {
                s.l.filters_visible = !s.l.filters_visible;
                s.save()
            },
        ));
        let mut bar = col().flex_shrink_0().child(a);
        if self.l.filters_visible {
            let mut fields = row().px(px(14.)).py(px(5.)).flex_wrap();
            for (i, state) in self.filter_inputs.iter().enumerate() {
                fields = fields.child(
                    div().flex_1().min_w(px(88.)).child(
                        Input::new(state)
                            .cleanable(true)
                            .aria_label(["Creator", "Format", "License"][i]),
                    ),
                )
            }
            let commercial = self.l.filter.commercial == Some(true);
            fields = fields
                .child(button(
                    cx,
                    "commercial",
                    "briefcase-business",
                    "Commercial",
                    commercial,
                    move |s, _, cx| {
                        s.l.filter.commercial = (!commercial).then_some(true);
                        s.apply_filters(cx)
                    },
                ))
                .child(button(
                    cx,
                    "apply-filter",
                    "check",
                    "Apply",
                    true,
                    |s, _, cx| s.apply_filters(cx),
                ))
                .child(button(
                    cx,
                    "reset-filter",
                    "x",
                    "Clear",
                    false,
                    |s, w, cx| {
                        s.l.filter = Default::default();
                        s.l.kind.clear();
                        for field in &s.filter_inputs {
                            field.update(cx, |state, cx| state.set_value("", w, cx))
                        }
                        s.rebuild(cx);
                        s.save()
                    },
                ));
            bar = bar.child(fields)
        }
        bar.child(b)
    }
    fn picture(&mut self, item: &Item) -> Div {
        let mut d = col()
            .size_full()
            .bg(rgb(0x202327))
            .items_center()
            .justify_center()
            .overflow_hidden();
        if let Some(path) = self.thumb(item) {
            d = d.child(img(path).size_full().object_fit(ObjectFit::Contain))
        } else {
            d = d.child(
                glyph(match item.kind().to_lowercase().as_str() {
                    "audio" => "audio-lines",
                    "texture" | "textures" => "images",
                    "fonts" => "type",
                    _ => "box",
                })
                .size(px(34.))
                .text_color(rgb(0x606873)),
            )
        }
        d
    }
    fn tile(&mut self, i: usize, dense: bool, cx: &mut C) -> impl IntoElement {
        let item = self.rows[i].clone();
        let active = item.key() == self.links.focus(&self.l.selected);
        let local = match &item {
            Item::Local(_) => true,
            Item::Web(a) => self.links.file(a, None).is_some(),
        };
        let mark = if local {
            "Local"
        } else if matches!(&item,Item::Web(a) if a.free) {
            "Free"
        } else {
            "View"
        };
        let metric = self.metric_label(&item, mw_sdk::ordering::Field::at(self.l.sort), true);
        let badge = metric.as_deref().unwrap_or(mark).to_string();
        let local_metric = local && metric.is_some();
        let mut tile = col()
            .flex_1()
            .h_full()
            .rounded(px(5.))
            .border_1()
            .overflow_hidden()
            .id(("asset", i))
            .bg(rgb(if active { 0x27241f } else { PANEL }))
            .border_color(rgb(if active { GOLD } else { LINE }))
            .cursor_pointer()
            .hover(|d| {
                d.border_color(rgb(if active { GOLD } else { 0x696e75 }))
                    .bg(rgb(0x212428))
            })
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                s.focus.focus(w, cx);
                s.select(i, cx);
                if e.click_count() > 1 {
                    s.want_preview(cx)
                }
                s.save()
            }));
        if self.l.compact || dense {
            tile = tile
                .flex_row()
                .items_center()
                .gap(px(12.))
                .pr(px(12.))
                .child(div().w(px(67.)).h_full().child(self.picture(&item)))
                .child(
                    col()
                        .flex_1()
                        .child(line(item.name().to_owned()).font_weight(FontWeight::MEDIUM))
                        .child(self.site_line(&item)),
                )
                .when(!dense, |d| d.child(small(item.kind().to_owned())))
                .when(local_metric, |d| {
                    d.child(glyph("hard-drive").size(px(14.)).text_color(rgb(GOLD)))
                })
                .child(small(badge.clone()).text_color(rgb(if local { GOLD } else { GREEN })));
        } else {
            tile = tile
                .child(div().flex_1().min_h_0().child(self.picture(&item)))
                .child(
                    col()
                        .flex_shrink_0()
                        .p(px(10.))
                        .gap(px(4.))
                        .child(
                            line(item.name().to_owned())
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(px(13.)),
                        )
                        .child(
                            row()
                                .gap(px(5.))
                                .child(self.site_line(&item).flex_1())
                                .when(local_metric, |d| {
                                    d.child(glyph("hard-drive").size(px(13.)).text_color(rgb(GOLD)))
                                })
                                .child(small(badge).text_color(rgb(if local {
                                    GOLD
                                } else {
                                    GREEN
                                }))),
                        ),
                );
        }
        tile
    }
    fn gallery(&mut self, cx: &mut C, dense: bool) -> AnyElement {
        if self.rows.is_empty() {
            return col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .child(
                    glyph(if self.busy {
                        "loader"
                    } else {
                        "package-search"
                    })
                    .size(px(42.))
                    .text_color(rgb(MID)),
                )
                .child(line(if self.busy {
                    "Searching catalogs…"
                } else if self.l.tab == Tab::Compare {
                    "Pin assets from the inspector to compare"
                } else {
                    "No matching assets"
                }))
                .child(small(if self.l.tab == Tab::Discover {
                    "Try a different search or source"
                } else {
                    "Drop files here or link a folder"
                }))
                .into_any_element();
        }
        let n = self.cols;
        let height = if self.l.compact || dense {
            66.
        } else if self.l.large || self.l.tab == Tab::Compare {
            326.
        } else {
            226.
        };
        uniform_list(
            "asset-grid",
            self.rows.len().div_ceil(n),
            cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|r| {
                        let mut d = row()
                            .w_full()
                            .h(px(height))
                            .pb(px(10.))
                            .gap(px(10.))
                            .px(px(14.));
                        for i in r * n..(r + 1) * n {
                            d = if i < s.rows.len() {
                                d.child(s.tile(i, dense, cx))
                            } else {
                                d.child(spacer())
                            }
                        }
                        d
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0()
        .w_full()
        .into_any_element()
    }

    fn inspector(&mut self, cx: &mut C, width: f32) -> AnyElement {
        let mut p = col()
            .w_full()
            .flex_shrink_0()
            .px(px(14.))
            .pb(px(18.))
            .gap(px(4.));
        let scroll = panel()
            .w(px(width))
            .border_l_1()
            .id("inspector-scroll")
            .overflow_y_scroll();
        p = p.child(
            row()
                .h(px(44.))
                .flex_shrink_0()
                .child(line("Inspector").font_weight(FontWeight::SEMIBOLD))
                .child(spacer())
                .child(button(
                    cx,
                    "expand",
                    "maximize-2",
                    "",
                    self.zoom,
                    |s, w, cx| {
                        s.focus.focus(w, cx);
                        if s.zoom {
                            s.leave_preview(cx)
                        } else {
                            s.preview(true, cx)
                        }
                    },
                )),
        );
        let Some(item) = self.selected.clone() else {
            return scroll
                .child(p.child(small("Select an asset to inspect")))
                .into_any_element();
        };
        p = p.child(
            div()
                .id("detail-view")
                .h(px(190.))
                .flex_shrink_0()
                .cursor_pointer()
                .rounded(px(5.))
                .overflow_hidden()
                .child(self.picture(&item))
                .on_click(cx.listener(|s, _, w, cx| {
                    s.focus.focus(w, cx);
                    s.want_preview(cx);
                    cx.notify()
                })),
        );
        p = p
            .child(
                div()
                    .mt(px(7.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(item.name().to_owned()),
            )
            .child(small(known(item.creator(), "Creator unknown").to_owned()));
        let mut actions = row().mt(px(8.)).gap(px(4.));
        let compare = item.clone();
        actions = actions.child(
            button(
                cx,
                "pin",
                "columns-2",
                "Compare",
                self.pinned.iter().any(|i| i.key() == item.key()),
                move |s, _, _| s.compare(compare.clone()),
            )
            .bg(rgb(SURFACE)),
        );
        let url = item.url().to_owned();
        if !url.is_empty() && self.desk.tools.tools.contains_key("noxviola") {
            let link = url.clone();
            p = p.child(button(
                cx,
                "browser",
                "globe",
                "View in Workshop",
                false,
                move |s, w, cx| s.show_page(&link, w, cx),
            ));
        }
        if item.kind() == "Sound Effect"
            || item.site_id() == "freesound-loops"
            || matches!(&item,Item::Web(a) if matches!(a.source.as_str(),"oga-kenney"|"kenney"|"superpowers"|"commons") && a.variants.get(self.variant).is_some_and(|v|v.format=="ogg"))
            || matches!(&item,Item::Local(a) if mw_sdk::preview::Media::audio(&a.format))
        {
            let sound = item.clone();
            p = p.child(
                row()
                    .child(button(
                        cx,
                        "listen",
                        "play",
                        "Audition",
                        false,
                        move |s, _, cx| {
                            if s.zoom && matches!(sound, Item::Local(_)) {
                                if !s.desk.viewer.is_playing() {
                                    s.preview_play(cx)
                                }
                            } else {
                                s.audition(sound.clone())
                            }
                        },
                    ))
                    .child(button(cx, "mute", "square", "Stop", false, |s, _, _| {
                        s.preview_pause()
                    })),
            )
        }
        if url.starts_with("https://") {
            actions = actions.child(
                button(
                    cx,
                    "source",
                    "external-link",
                    "Source",
                    false,
                    move |_, _, cx| cx.open_url(&url),
                )
                .bg(rgb(SURFACE)),
            )
        }
        if let Item::Local(a) = &item {
            let id = a.id.clone();
            let fav = a.favorite;
            actions = actions.child(button(cx, "star", "star", "", fav, move |s, _, _| {
                s.edit(
                    id.clone(),
                    Edit {
                        favorite: Some(!fav),
                        ..Default::default()
                    },
                )
            }))
        }
        p = p.child(actions);
        if let Item::Local(a) = &item {
            p = p.child(self.rate(a, cx));
            if let Some(live) = self.links.offer(a).cloned() {
                let text = if !a.source.version.is_empty()
                    && live
                        .version
                        .as_ref()
                        .is_some_and(|v| !v.is_empty() && *v != a.source.version)
                {
                    "Review different version"
                } else {
                    "Online files and variants"
                };
                p = p.child(button(
                    cx,
                    "linked-listing",
                    "layers",
                    text,
                    true,
                    move |s, _, cx| s.select_item(Item::Web(live.clone()), cx),
                ));
            }
        }
        if let Item::Web(a) = &item {
            if let Some(v) = a.variants.get(self.variant) {
                let n = a.variants.len();
                if n > 1 {
                    p = p.child(button(
                        cx,
                        "files",
                        "list-filter",
                        format!("Choose file   ·   {n} variants"),
                        self.desk.variants,
                        |s, _, _| s.desk.variants = !s.desk.variants,
                    ));
                    if self.desk.variants {
                        let mut picker = col()
                            .bg(rgb(BLACK))
                            .h(px(196.))
                            .flex_shrink_0()
                            .id("picker")
                            .overflow_y_scroll();
                        for (i, file) in a.variants.iter().enumerate() {
                            picker = picker.child(
                                button(
                                    cx,
                                    format!("variant-{i}"),
                                    "",
                                    file.id.clone(),
                                    self.variant == i,
                                    move |s, _, _| {
                                        s.variant = i;
                                        s.desk.variants = false
                                    },
                                )
                                .child(spacer())
                                .child(small(file.total_bytes().map(bytes).unwrap_or_default())),
                            )
                        }
                        p = p.child(picker)
                    }
                }
                p = p
                    .child(label("FILE VARIANT"))
                    .child(
                        row()
                            .child(button(
                                cx,
                                "prev-file",
                                "chevron-left",
                                "",
                                false,
                                move |s, _, _| s.variant = (s.variant + n - 1) % n,
                            ))
                            .child(
                                line(format!("{} / {}    {}", self.variant + 1, n, v.id)).flex_1(),
                            )
                            .child(button(
                                cx,
                                "next-file",
                                "chevron-right",
                                "",
                                false,
                                move |s, _, _| s.variant = (s.variant + 1) % n,
                            )),
                    )
                    .child(field("File", &v.filename))
                    .child(field(
                        "Transfer",
                        &v.total_bytes()
                            .map(bytes)
                            .unwrap_or_else(|| "Size unknown".into()),
                    ));
                let source = a.source.clone();
                let id = a.id.clone();
                let variant = v.id.clone();
                let title = a.name.clone();
                let existing = self
                    .links
                    .file(a, Some(&variant))
                    .map(|file| file.id.clone());
                if let Some(key) = existing {
                    p = p.child(primary(button(
                        cx,
                        "show",
                        "folder-open",
                        "Show in library",
                        false,
                        move |s, w, cx| s.show_local(key.clone(), w, cx),
                    )))
                } else if a.free && a.license == "CC0-1.0" {
                    p = p.child(primary(button(
                        cx,
                        "get",
                        "download",
                        "Download to library",
                        false,
                        move |s, _, _| {
                            s.download(source.clone(), id.clone(), variant.clone(), title.clone())
                        },
                    )))
                } else {
                    p = p.child(small("Review the license at source"))
                }
            } else {
                p = p.child(small("No file details loaded"))
            }
        }
        p = p
            .child(label("PROVENANCE"))
            .child(
                row()
                    .min_h(px(24.))
                    .child(small("Source").w(px(72.)).flex_shrink_0())
                    .child(self.source_icon(item.site_id(), 16.))
                    .child(line(item.site().to_owned()).text_size(px(12.))),
            )
            .child(field("License", item.license()))
            .child(field("Type", item.kind()));
        let metrics = match &item {
            Item::Local(a) => self
                .links
                .offer(a)
                .map(|offer| &offer.metadata)
                .unwrap_or(&a.source.extra["metadata"]),
            Item::Web(a) => &a.metadata,
        };
        use mw_sdk::ordering::Field;
        for (caption, f) in [
            ("Published", Field::Published),
            ("Updated", Field::Updated),
            ("Rating", Field::Rating),
            ("Downloads", Field::Downloads),
            ("Likes", Field::Likes),
            ("Views", Field::Views),
        ] {
            if let Some(mut v) = self.metric_label(&item, f, false) {
                if f == Field::Rating
                    && let Some(n) = metrics["rating_count"].as_u64()
                {
                    v.push_str(&format!("  ·  {} votes", mw_sdk::ordering::grouped(n)));
                }
                p = p.child(field(caption, &v))
            }
        }
        if let Some(v) = metrics["metrics_release_date"].as_str() {
            p = p.child(field("Stats as of", v))
        }
        match item {
            Item::Web(a) => {
                let offer = a.clone();
                let maker = a.clone();
                let mut actions = row().child(button(
                    cx,
                    "keep-link",
                    "bookmark",
                    "Save",
                    false,
                    move |s, _, cx| {
                        let name = s.saves.collection.read(cx).value().trim().to_string();
                        s.save_offer(&offer, false, name)
                    },
                ));
                if !a.creator.is_empty() {
                    actions = actions.child(button(
                        cx,
                        "keep-creator",
                        "user-plus",
                        "Save creator",
                        false,
                        move |s, _, _| s.save_offer(&maker, true, String::new()),
                    ));
                }
                p = p
                    .child(label("SAVE IN WORKSHOP"))
                    .child(Input::new(&self.saves.collection).cleanable(true))
                    .child(actions);
                if !a.description.is_empty() {
                    p = p.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MID))
                            .child(a.description.chars().take(270).collect::<String>()),
                    )
                }

                if !a.tags.is_empty() {
                    p = p.child(label("TAGS")).child(
                        div()
                            .text_color(rgb(MID))
                            .text_size(px(12.))
                            .child(a.tags.join("   ·   ")),
                    )
                }
            }
            Item::Local(a) => {
                p = p
                    .child(field("Format", &a.format.to_uppercase()))
                    .child(field("Size", &bytes(a.bytes)))
                    .child(field(
                        "Storage",
                        if a.linked { "Linked" } else { "Managed" },
                    ))
                    .child(field("Original", &a.source.filename))
                    .child(field("SHA-256", &a.sha256));
                let id = a.id.clone();
                let pathid = id.clone();
                p = p.child(
                    row()
                        .child(
                            button(
                                cx,
                                "locate",
                                "folder-open",
                                "Reveal",
                                false,
                                move |s, _, cx| {
                                    if let Ok(path) = Library::open(s.root())
                                        .and_then(|l| l.get(&pathid).and_then(|a| l.path(&a)))
                                    {
                                        cx.reveal_path(&path)
                                    }
                                },
                            )
                            .bg(rgb(SURFACE)),
                        )
                        .child(
                            button(
                                cx,
                                "verify",
                                "shield-check",
                                "Verify",
                                false,
                                move |s, _, _| {
                                    let id = id.clone();
                                    s.work("Verifying…", move |l| {
                                        let a = l.verify(&id).map_err(msg)?;
                                        Ok(format!("Verified  ·  {}", a.name))
                                    })
                                },
                            )
                            .bg(rgb(SURFACE)),
                        ),
                );
                let id = a.id.clone();
                let obj = a.clone();
                p = p.child(button(
                    cx,
                    "place",
                    "map",
                    "Place in map",
                    false,
                    move |s, w, cx| {
                        s.place(&obj);
                        s.tab(Tab::Map, w, cx);
                        s.focus.focus(w, cx)
                    },
                ));
                if Viewer::supports(&a.format) && !self.zoom {
                    p = p.child(button(
                        cx,
                        "inspect-media",
                        "scan-eye",
                        "Interactive preview",
                        false,
                        |s, w, cx| {
                            s.focus.focus(w, cx);
                            s.want_preview(cx)
                        },
                    ));
                }
                let editors = self
                    .desk
                    .tools
                    .tools
                    .values()
                    .filter(|t| t.accepts(&a.format) && !t.id.ends_with("-alpha"))
                    .collect::<Vec<_>>();
                if !editors.is_empty() {
                    let mut buttons = row().gap(px(4.)).flex_wrap();
                    for tool in editors {
                        let key = a.id.clone();
                        let name = tool.id.clone();
                        buttons = buttons.child(button(
                            cx,
                            format!("edit-{name}"),
                            "external-link",
                            name.clone(),
                            false,
                            move |s, _, _| s.launch(name.clone(), Some(key.clone())),
                        ));
                    }
                    p = p.child(label("EDIT A COPY")).child(buttons)
                }
                let targets = mw_sdk::recipes::supported(&a);
                if !targets.is_empty() {
                    let mut choices = row().gap(px(4.)).flex_wrap();
                    let mut found = 0;
                    for &format in targets {
                        if let Some(tool) = mw_sdk::recipes::provider(format)
                            && mw_sdk::recipes::installed(&self.desk.tools, format)
                        {
                            let id = a.id.clone();
                            found += 1;
                            choices = choices.child(button(
                                cx,
                                format!("out-{format}"),
                                "",
                                format.to_ascii_uppercase(),
                                false,
                                move |s, _, _| {
                                    let key = id.clone();
                                    let tools = s.desk.tools.clone();
                                    s.work(
                                        &format!("{tool}   /   Creating {format}…"),
                                        move |l| {
                                            let out = tools.convert(&l, &key, format)?;
                                            Ok(format!("Saved derivative   /   {}", out.name))
                                        },
                                    )
                                },
                            ));
                        }
                    }
                    if found > 0 {
                        p = p
                            .child(label("CREATE DERIVATIVE"))
                            .child(choices)
                            .child(small(
                                "Keeps the original. Review the result before export.",
                            ))
                    }
                } else if let Some(d) = &a.derivative {
                    let master = d.original_id.clone();
                    p = p
                        .child(label("PROCESSING"))
                        .child(field("Target", &d.target))
                        .child(field("Recipe", &d.recipe))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(MID))
                                .child(d.quality_changes.clone()),
                        )
                        .child(button(
                            cx,
                            "master",
                            "corner-up-left",
                            "Show original",
                            false,
                            move |s, w, cx| s.show_local(master.clone(), w, cx),
                        ));
                }
                if let Some((key, app, path)) = self.desk.edit_path.clone()
                    && key == id
                {
                    p = p.child(button(
                        cx,
                        "collect",
                        "import",
                        "Collect edited output",
                        false,
                        move |s, _, _| {
                            let tool = app.clone();
                            let key = key.clone();
                            if let Some(out) = rfd::FileDialog::new()
                                .set_directory(path.parent().unwrap())
                                .pick_file()
                            {
                                s.work("Collecting…", move |l| {
                                    let a = l.verify(&key).map_err(msg)?;
                                    let t =
                                        mw_sdk::tools::Workstation::load()?.tool(&tool)?.clone();
                                    let d = l
                                        .attach_derivative(
                                            &out,
                                            mw_sdk::library::Derivative {
                                                original_id: key,
                                                original_sha256: a.sha256,
                                                target: tool,
                                                target_version: t.sha256,
                                                recipe: "Editor handoff".into(),
                                                quality_changes: "User edit · review fidelity"
                                                    .into(),
                                            },
                                        )
                                        .map_err(msg)?;
                                    Ok(d.name)
                                })
                            }
                        },
                    ))
                }
                let mut list = a.collections.clone();
                list.sort();
                p = p
                    .child(label("COLLECTIONS"))
                    .child(small(list.join("  /  ")))
                    .child(
                        row()
                            .child(div().flex_1().child(Input::new(&self.collection)))
                            .child(button(cx, "add", "plus", "", false, move |s, w, cx| {
                                let n = s.collection.read(cx).value().trim().to_owned();
                                if n.is_empty() {
                                    return;
                                }
                                let mut collections = list.clone();
                                if !collections.contains(&n) {
                                    collections.push(n)
                                }
                                s.edit(
                                    id.clone(),
                                    Edit {
                                        collections: Some(collections),
                                        ..Default::default()
                                    },
                                );
                                s.collection.update(cx, |i, cx| i.set_value("", w, cx))
                            })),
                    );
                let id = a.id.clone();

                let note = a.notes.clone();
                p = p
                    .child(label("NOTES"))
                    .child(div().text_size(px(12.)).child(note.clone()))
                    .child(
                        row()
                            .child(div().flex_1().child(Input::new(&self.notes)))
                            .child(button(cx, "note", "plus", "", false, move |s, w, cx| {
                                let text = s.notes.read(cx).value();
                                if text.is_empty() {
                                    return;
                                }
                                s.edit(
                                    id.clone(),
                                    Edit {
                                        notes: Some(format!("{note}\n{text}").trim().into()),
                                        ..Default::default()
                                    },
                                );
                                s.notes.update(cx, |i, cx| i.set_value("", w, cx))
                            })),
                    );
                let id = a.id.clone();
                p = p.child(label("PROJECT")).child(button(
                    cx,
                    "reference",
                    "link",
                    "Link to project",
                    false,
                    move |s, _, _| {
                        if let Some(d) = rfd::FileDialog::new()
                            .set_title("Choose parent for a new project reference")
                            .pick_folder()
                        {
                            let id = id.clone();
                            s.work("Creating reference…", move |l| {
                                l.reference(
                                    &[id],
                                    &d.join("Workshop Reference"),
                                    "Workshop Reference",
                                )
                                .map(|p| p.display().to_string())
                                .map_err(msg)
                            })
                        }
                    },
                ));
                let id = a.id.clone();
                if a.source.export_allowed() {
                    p = p.child(button(
                        cx,
                        "export",
                        "package",
                        "Export with credits",
                        false,
                        move |s, _, _| {
                            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                let id = id.clone();
                                s.work("Exporting…", move |l| {
                                    l.export(&[id], &d.join("Workshop Export"), "Workshop Export")
                                        .map(|p| p.display().to_string())
                                        .map_err(msg)
                                })
                            }
                        },
                    ))
                }
                p = p.child(label("TECHNICAL"));
                if let Some(obj) = a.technical.as_object() {
                    for (k, v) in obj {
                        p = p.child(field(k, &v.to_string()))
                    }
                }
            }
        }
        scroll.child(p).into_any_element()
    }
    fn preferences(&self, cx: &mut C) -> AnyElement {
        let mut p = col()
            .flex_1()
            .p(px(24.))
            .gap(px(8.))
            .id("settings-view")
            .overflow_y_scroll()
            .child(
                line("Preferences")
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(label("LIBRARIES"));
        let mut roots = self.settings.libraries.clone();
        if !roots.contains(&self.root()) {
            roots.push(self.root())
        }
        for (i, root) in roots.into_iter().enumerate() {
            p = p.child(button(
                cx,
                format!("root{i}"),
                "hard-drive",
                root.display().to_string(),
                root == self.root(),
                move |s, w, cx| s.change(root.clone(), w, cx),
            ))
        }
        let mut packs = row().flex_wrap();
        for (key, _, _) in online::github_packs() {
            packs = packs.child(button(
                cx,
                format!("pack-{key}"),
                "git-branch",
                key,
                false,
                move |s, _, _| s.check_account(Some(key.to_string())),
            ));
        }
        p.child(button(cx,"open-root","folder-plus","Open or create library",false,|s,w,cx|if let Some(root)=rfd::FileDialog::new().pick_folder(){s.change(root,w,cx)}))
 .child(button(cx,"rebuild","database","Rebuild index from manifests",false,|s,_,_|s.work("Rebuilding…",|l|l.rebuild().map(|n|format!("{n} records rebuilt")).map_err(msg))))
 .child(label("GITHUB ACCOUNT"))
 .child(row().child(button(cx,"github-account","user-round","Check sign-in",false,|s,_,_|s.check_account(None)))
 .child(line(self.account_label.clone()).flex_1()))
 .child(small("Use GitHub CLI in your terminal for sign-in or account changes. Select a pack to check its current revision and star."))
 .child(packs)
 .child(label("SHORTCUTS")).child(line("Ctrl F   Search      Ctrl 1   Discover      Ctrl 2   Library      Ctrl B   Sidebar      Ctrl I   Inspector"))
 .child(line("Arrow keys   Select      Space   Enlarge preview      Esc   Return"))
 .child(label("SOURCES")).child(small("Public API access   /   No account required   /   Only CC0 transfers enabled"))
 .into_any_element()
    }
    fn transfers(&self, cx: &mut C) -> AnyElement {
        if self.jobs.is_empty() {
            return div().into_any_element();
        }
        let mut p = col()
            .px(px(12.))
            .py(px(4.))
            .gap(px(3.))
            .flex_shrink_0()
            .max_h(px(212.))
            .id("queue")
            .overflow_y_scroll();
        let mut jobs: Vec<_> = self.jobs.iter().enumerate().collect();
        jobs.sort_by_key(|(i, j)| (!j.pending(), j.started.is_none(), std::cmp::Reverse(*i)));
        for (idx, j) in jobs {
            let mut r = row()
                .px(px(8.))
                .h(px(39.))
                .bg(rgb(PANEL))
                .child(glyph(if let Some(result) = &j.done {
                    if result.is_ok() {
                        "check"
                    } else {
                        "triangle-alert"
                    }
                } else {
                    "download"
                }))
                .child(
                    col().flex_1().child(line(j.name.clone())).child(
                        row()
                            .gap(px(5.))
                            .child(self.source_icon(&j.source, 13.))
                            .child(small(format!("{}  /  {}", src_name(&j.source), j.variant))),
                    ),
                );
            if let Some(d) = &j.done {
                match d {
                    Ok(_) => r = r.child(small("In library").text_color(rgb(GREEN))),
                    Err(e) => {
                        r = r.child(small(e.clone()).flex_1()).child(button(
                            cx,
                            format!("retry{idx}"),
                            "rotate-cw",
                            "Retry",
                            false,
                            move |s, _, _| s.retry(idx),
                        ))
                    }
                }
            } else {
                let paused = j.control.is_paused();
                let queued = j.started.is_none();
                let progress = if j.control.is_cancelled() {
                    "Cancelling…".into()
                } else if paused {
                    format!("Paused   {}", bytes(j.bytes))
                } else if queued {
                    "Queued".into()
                } else {
                    format!(
                        "{} / {}   {}/s",
                        bytes(j.bytes),
                        j.total.map(bytes).unwrap_or_else(|| "…".into()),
                        bytes(j.speed())
                    )
                };
                r = r.child(small(progress));
                if !j.control.is_cancelled() {
                    if queued {
                        r = r.child(button(
                            cx,
                            format!("next{idx}"),
                            "chevrons-up",
                            "Next",
                            false,
                            move |s, _, _| s.first(idx),
                        ))
                    }
                    r = r
                        .child(button(
                            cx,
                            format!("pause{idx}"),
                            if paused { "play" } else { "pause" },
                            if paused { "Resume" } else { "Pause" },
                            paused,
                            move |s, _, _| s.pause(idx),
                        ))
                        .child(button(
                            cx,
                            format!("cancel{idx}"),
                            "x",
                            "",
                            false,
                            move |s, _, _| s.cancel(idx),
                        ));
                }
            }
            let frac = if j.done.as_ref().is_some_and(Result::is_ok) {
                1.0
            } else if j.pending() {
                j.total
                    .filter(|n| *n > 0)
                    .map_or(0., |n| (j.bytes as f32 / n as f32).min(1.))
            } else {
                0.
            };
            p = p.child(
                col().flex_shrink_0().child(r).child(
                    div().bg(rgb(LINE)).h(px(2.)).child(
                        div()
                            .h_full()
                            .w(relative(frac))
                            .bg(rgb(if j.done.is_some() { GREEN } else { GOLD })),
                    ),
                ),
            );
        }
        p.into_any_element()
    }
}
impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut C) -> impl IntoElement {
        self.frames += 1;
        #[cfg(feature = "render-check")]
        if std::env::args_os()
            .nth(1)
            .is_some_and(|a| a == "--check-site")
        {
            return col()
                .size_full()
                .bg(rgb(PANEL))
                .text_color(rgb(TEXT))
                .child(
                    row()
                        .h(px(51.))
                        .px(px(16.))
                        .child(glyph("globe"))
                        .child(line("Mod Workshop     /     Local browser check")),
                )
                .child(spacer())
                .child(row().h(px(32.)).px(px(16.)).child(small(
                    "Disposable test profile     ·     This window will close automatically.",
                )))
                .into_any_element();
        }
        if self.site.is_some() {
            return self.site_view(w, cx);
        }
        let width: f32 = w.viewport_size().width.into();
        let expanded = self.zoom && self.desk.viewer.expanded;
        let split = self.split();
        let tabs = !expanded
            && self.l.tab.catalog()
            && (self.l.workspace.panels.tabs || split != Split::Single);
        let height = f32::from(w.viewport_size().height)
            - if expanded {
                0.
            } else {
                76. + if tabs { 35. } else { 0. }
            };
        let nav = !expanded && self.sidebar && self.room_for_nav(width);
        let iw = self.l.workspace.panels.inspector.min(if width >= 1280. {
            (width * 0.33).min(620.)
        } else {
            270.
        });
        let inspect = !expanded && self.l.inspector && self.room_for_inspector(width);
        if expanded
            || self.overlay == Overlay::Nav && nav
            || self.overlay == Overlay::Inspect && (inspect || !self.l.tab.catalog())
        {
            self.overlay = Overlay::None
        }
        let available = width - if nav { 202. } else { 0. } - if inspect { iw + 5. } else { 0. };
        let mut body = row().flex_1().min_h_0().items_stretch().gap_0();
        if nav {
            body = body.child(self.sidebar(cx))
        }
        if self.l.tab == Tab::Accounts {
            body = body.child(self.account_panel(cx))
        } else if self.l.tab == Tab::Browser {
            body = body.child(self.web_panel(w, cx, width))
        } else if self.l.tab == Tab::Workstation {
            body = body.child(self.workstation(cx))
        } else if self.l.tab == Tab::Map {
            body = body.child(self.map_panel(cx, width))
        } else if self.l.tab == Tab::Settings {
            body = body.child(self.preferences(cx))
        } else {
            body = body.child(self.workspace_view(available, height, w, cx));
            if inspect {
                body = body
                    .child(self.inspector_divider(cx))
                    .child(self.inspector(cx, iw))
            }
        }
        let mut footer = row()
            .h(px(27.))
            .flex_shrink_0()
            .px(px(12.))
            .border_t_1()
            .border_color(rgb(LINE))
            .bg(rgb(PANEL))
            .child(
                glyph(if self.busy { "loader" } else { "database" })
                    .size(px(13.))
                    .text_color(rgb(if self.busy { GOLD } else { GREEN })),
            )
            .child(small(format!("{} local", self.local.len())))
            .child(small(self.status.clone()).flex_1());
        if !self.sort_note.is_empty()
            && !matches!(
                self.l.tab,
                Tab::Map | Tab::Settings | Tab::Accounts | Tab::Workstation | Tab::Browser
            )
        {
            footer = footer.child(small(self.sort_note.clone()).text_color(rgb(GOLD)));
        } else if self.l.tab == Tab::Discover && width > 1120. {
            footer = footer.child(small(self.provider_info.clone()))
        }
        let count = self.jobs.iter().filter(|j| j.done.is_none()).count();
        if count > 0 {
            footer = footer.child(small(format!("{count} downloading")).text_color(rgb(GOLD)))
        }
        col()
            .size_full()
            .id("workshop")
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| s.resizing(e, cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.resize_end()))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.resize_end()))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(Self::key_up))
            .on_drop(cx.listener(|s, paths: &ExternalPaths, _, cx| {
                s.import(paths.paths().to_vec());
                cx.notify()
            }))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .text_color(rgb(TEXT))
            .bg(rgb(BLACK))
            .when(!expanded, |d| d.child(self.top(cx, width)))
            .when(tabs, |d| d.child(self.catalog_bar(cx)))
            .child(body)
            .when(!expanded, |d| d.child(footer))
            .when(self.overlay != Overlay::None, |d| {
                d.child(self.side_overlay(if tabs { 84. } else { 49. }, cx))
            })
            .into_any_element()
    }
}
