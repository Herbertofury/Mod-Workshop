//! Menus use reviewed directory identities. Browsing a publisher's search
//! is explicit and never feeds the page back to the catalog adapter.
use super::*;
use gpui_kit::component::{
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};
fn short(label: &str, n: usize) -> String {
    if label.chars().count() > n {
        format!(
            "{}…",
            label.chars().take(n.saturating_sub(1)).collect::<String>()
        )
    } else {
        label.to_owned()
    }
}
impl Studio {
    pub(super) fn choose_provider(&mut self, id: String, w: &mut Window, cx: &mut C) {
        self.overlay = Overlay::None;
        self.l.provider = id;
        if self.l.tab == Tab::Discover {
            self.submit(cx)
        } else {
            self.tab(Tab::Discover, w, cx)
        }
    }
    fn publisher(&mut self, id: &str, w: &mut Window, cx: &mut C) {
        let query = self.search.read(cx).value();
        let target =
            online::manual_search(id, &query).and_then(|url| mw_sdk::browser::public_page(&url));
        match target {
            Ok(url) => {
                if !self.split().browser() {
                    let mode = if self.split().preview() {
                        Split::Studio
                    } else {
                        Split::Browser
                    };
                    self.set_split(mode, w, cx);
                }
                self.show_page(&url, w, cx);
            }
            Err(e) => self.status = e,
        }
        cx.notify()
    }
    pub(super) fn sources_menu(&self, width: f32, cx: &mut C) -> AnyElement {
        let owner = cx.weak_entity();
        let current = self.l.provider.clone();
        let label = if width < 700. {
            "Sites".to_owned()
        } else if current.is_empty() {
            "All sources".to_owned()
        } else {
            short(&src_name(&current), 17)
        };
        Button::new("catalog-sources")
            .compact()
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, w, _| {
                menu = menu
                    .min_w(px(250.))
                    .scrollable(true)
                    .max_h((w.viewport_size().height - px(175.)).clamp(px(230.), px(690.)));
                let entry = |id: String, name: String, manual: bool| {
                    let target = owner.clone();
                    let icon = owner.clone();
                    let caption = name.clone();
                    let key = id.clone();
                    let checked = !manual && id == current;
                    PopupMenuItem::element(move |_, cx| {
                        let emblem = icon
                            .upgrade()
                            .map(|entity| entity.read(cx).source_icon(&key, 16.));
                        row()
                            .min_w_0()
                            .child(div().size(px(18.)).children(emblem))
                            .child(line(caption.clone()))
                    })
                    .accessibility_label(name)
                    .checked(checked)
                    .on_click(move |_, w, cx| {
                        let _ = target.update(cx, |s, cx| {
                            if manual {
                                s.publisher(&id, w, cx)
                            } else {
                                s.choose_provider(id.clone(), w, cx)
                            }
                        });
                    })
                };
                menu = menu.label("Search in Workshop").item(entry(
                    String::new(),
                    "All sources".into(),
                    false,
                ));
                for key in online::sources() {
                    let name = src_name(&key);
                    menu = menu.item(entry(key, name, false))
                }
                menu = menu.label("Search on the website");
                for site in online::manual_sources()
                    .into_iter()
                    .filter(|s| s.search_supported && !s.mature)
                {
                    menu = menu.item(entry(site.id, site.name, true))
                }
                menu
            })
            .into_any_element()
    }
    pub(super) fn type_menu(&self, width: f32, cx: &mut C) -> AnyElement {
        let owner = cx.weak_entity();
        let selected = self.l.kind.clone();
        let label = if width < 580. {
            "Type".to_owned()
        } else {
            short(
                known(&selected, "All types"),
                if width < 800. { 12 } else { 20 },
            )
        };
        Button::new("filter-kind")
            .compact()
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, w, cx| {
                let kinds = owner
                    .upgrade()
                    .map(|entity| {
                        let s = entity.read(cx);
                        let public = s.l.tab == Tab::Discover;
                        let mut values: BTreeSet<_> = s
                            .local
                            .iter()
                            .chain(s.remote.iter().filter(|_| public))
                            .map(|item| item.kind().to_string())
                            .filter(|v| !v.is_empty())
                            .collect();
                        if !selected.is_empty() {
                            values.insert(selected.clone());
                        }
                        values
                    })
                    .unwrap_or_default();
                menu = menu
                    .min_w(px(160.))
                    .scrollable(true)
                    .max_h((w.viewport_size().height - px(210.)).clamp(px(200.), px(560.)))
                    .label("Asset type");
                for kind in std::iter::once(String::new()).chain(kinds) {
                    let target = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(known(&kind, "All types").to_owned())
                            .checked(kind == selected)
                            .on_click(move |_, _, cx| {
                                let _ = target.update(cx, |s, cx| {
                                    s.l.kind = kind.clone();
                                    s.scroll = UniformListScrollHandle::new();
                                    s.rebuild(cx);
                                    s.save();
                                });
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }
}
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Overlay {
    #[default]
    None,
    Nav,
    Inspect,
}
impl Studio {
    pub fn room_for_nav(&self, width: f32) -> bool {
        width >= 1020.
            && !matches!(self.l.tab, Tab::Map | Tab::Browser)
            && (self.split() == Split::Single || width >= 1320.)
    }
    pub fn room_for_inspector(&self, width: f32) -> bool {
        self.l.tab.catalog() && (self.split() == Split::Single || width >= 1600.)
    }
    pub fn toggle_inspector(&mut self, w: &mut Window) {
        if !self.l.tab.catalog() {
            return;
        }
        if self.room_for_inspector(w.viewport_size().width.into()) {
            self.l.inspector ^= true;
            self.overlay = Overlay::None;
        } else {
            self.overlay = if self.overlay == Overlay::Inspect {
                Overlay::None
            } else {
                Overlay::Inspect
            }
        }
        self.save()
    }
    pub fn toggle_nav(&mut self, w: &mut Window) {
        if self.room_for_nav(w.viewport_size().width.into()) {
            self.sidebar ^= true;
            self.overlay = Overlay::None
        } else {
            self.overlay = if self.overlay == Overlay::Nav {
                Overlay::None
            } else {
                Overlay::Nav
            }
        }
        self.save()
    }
    pub(super) fn side_overlay(&mut self, offset: f32, cx: &mut C) -> AnyElement {
        let content = if self.overlay == Overlay::Inspect {
            self.inspector(cx, self.l.workspace.panels.inspector.min(400.))
        } else {
            self.sidebar(cx).into_any_element()
        };
        row()
            .absolute()
            .top(px(offset))
            .left_0()
            .right_0()
            .bottom(px(27.))
            .gap_0()
            .items_stretch()
            .when(self.overlay == Overlay::Nav, |d| d.flex_row_reverse())
            .child(
                div()
                    .id("backdrop")
                    .occlude()
                    .flex_1()
                    .bg(rgba(0x00000077))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.overlay = Overlay::None;
                        cx.notify()
                    })),
            )
            .child(div().occlude().h_full().child(content))
            .into_any_element()
    }
}
