//! Independent catalog tabs keep the editable search state, never page contents.
//! Split workspaces reuse the same managed preview and public browser panes.
use super::*;
use gpui_kit::component::{
    button::Button,
    menu::{DropdownMenu, PopupMenuItem},
};

const TAB_LIMIT: usize = 24;
#[derive(Clone, Copy, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
pub enum Split {
    #[default]
    Single,
    Preview,
    Browser,
    Studio,
}
impl Split {
    pub fn browser(self) -> bool {
        matches!(self, Self::Browser | Self::Studio)
    }
    pub fn preview(self) -> bool {
        matches!(self, Self::Preview | Self::Studio)
    }
    fn title(self) -> &'static str {
        match self {
            Self::Single => "Gallery",
            Self::Preview => "Gallery and preview",
            Self::Browser => "Gallery and browser",
            Self::Studio => "Browser, gallery and preview",
        }
    }
}
impl Tab {
    pub fn catalog(&self) -> bool {
        matches!(
            self,
            Self::Discover
                | Self::Library
                | Self::Stars
                | Self::Compare
                | Self::Collection(_)
                | Self::Downloads
        )
    }
    fn heading(&self) -> &str {
        match self {
            Self::Library => "Library",
            Self::Stars => "Favorites",
            Self::Downloads => "Downloads",
            Self::Collection(name) => name,
            Self::Compare => "Compare",
            Self::Discover => "Discover",
            _ => "Library",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
struct Catalog {
    page: Tab,
    query: String,
    provider: String,
    kind: String,
    free: bool,
    sort: usize,
    flip: bool,
    selected: String,
    filter: online::AssetFilter,
    pinned: bool,
    #[serde(default)]
    group: u8,
}
impl Catalog {
    fn snapshot(l: &Layout) -> Self {
        Self {
            page: l.tab.clone(),
            query: l.q.clone(),
            provider: l.provider.clone(),
            kind: l.kind.clone(),
            free: l.free,
            sort: l.sort,
            flip: l.flip,
            selected: l.selected.clone(),
            filter: l.filter.clone(),
            pinned: false,
            group: 0,
        }
    }
    fn title(&self) -> String {
        let root = if self.page == Tab::Discover && !self.provider.is_empty() {
            src_name(&self.provider)
        } else {
            self.page.heading().to_owned()
        };
        if self.query.is_empty() {
            root
        } else if self.query.starts_with("https://") {
            format!("{root}   /   Listing")
        } else {
            format!(
                "{root}   /   {}",
                self.query.chars().take(26).collect::<String>()
            )
        }
    }
    fn valid(&self) -> bool {
        self.page.catalog()
            && self.query.len() <= 1024
            && self.selected.len() <= 512
            && self.provider.len() <= 128
            && (!self.query.contains("://") || online::identify_url(&self.query).is_ok())
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Panels {
    pub mode: Split,
    pub stacked: bool,
    pub share: f32,
    pub nested: f32,
    pub sidebar: bool,
    pub inspector: f32,
    pub tabs: bool,
}
impl Default for Panels {
    fn default() -> Self {
        Self {
            mode: Split::Single,
            stacked: false,
            share: 0.45,
            nested: 0.45,
            sidebar: true,
            inspector: 310.,
            tabs: false,
        }
    }
}
impl Panels {
    fn validate(&mut self) {
        self.share = self.share.clamp(0.22, 0.78);
        self.nested = self.nested.clamp(0.22, 0.78);
        self.inspector = self.inspector.clamp(245., 620.);
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
struct Saved {
    panels: Panels,
    inspect: bool,
    large: bool,
    compact: bool,
    split: bool,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Workspace {
    tabs: Vec<Catalog>,
    active: usize,
    pub panels: Panels,
    slots: [Option<Saved>; 3],
}
impl Workspace {
    pub fn sanitize(&mut self) {
        self.tabs.retain(Catalog::valid);
        self.tabs.truncate(TAB_LIMIT);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        self.panels.validate();
        for s in self.slots.iter_mut().flatten() {
            s.panels.validate()
        }
    }
    fn capture(&mut self, mut c: Catalog) {
        if !c.valid() {
            return;
        }
        if let Some(current) = self.tabs.get_mut(self.active) {
            c.pinned = current.pinned;
            c.group = current.group;
            *current = c
        } else {
            self.active = self.tabs.len();
            self.tabs.push(c)
        }
    }
    fn reorder(&mut self, source: usize, dest: usize) {
        if source >= self.tabs.len() || dest >= self.tabs.len() || dest == source {
            return;
        }
        let old = self.active;
        let c = self.tabs.remove(source);
        self.tabs.insert(dest, c);
        self.active = if old == source {
            dest
        } else if source < old && old <= dest {
            old - 1
        } else if dest <= old && old < source {
            old + 1
        } else {
            old
        };
    }
    fn remove(&mut self, i: usize) -> bool {
        if self.tabs.len() <= 1 || self.tabs.get(i).is_none_or(|c| c.pinned) {
            return false;
        }
        let was = self.active == i;
        self.tabs.remove(i);
        if i < self.active || self.active == self.tabs.len() {
            self.active -= 1
        }
        was
    }
}
pub struct Resize {
    kind: Divider,
    start: f32,
    origin: f32,
    span: f32,
    vertical: bool,
}
#[derive(Clone, Copy)]
enum Divider {
    Main,
    Nested,
    Inspector,
}
#[derive(Clone)]
struct DragTab {
    index: usize,
    title: String,
}
impl Render for DragTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row()
            .bg(rgb(TINT))
            .border_1()
            .border_color(rgb(GOLD))
            .px(px(10.))
            .h(px(30.))
            .rounded(px(4.))
            .text_color(rgb(GOLD))
            .child(line(self.title.clone()))
    }
}
impl Studio {
    pub fn split(&self) -> Split {
        if self.l.tab.catalog() && !self.desk.viewer.expanded {
            self.l.workspace.panels.mode
        } else {
            Split::Single
        }
    }
    pub fn browser_showing(&self) -> bool {
        self.l.tab == Tab::Browser || self.split().browser()
    }
    pub fn snapshot_tab(&mut self) {
        if self.l.tab.catalog() {
            let next = Catalog::snapshot(&self.l);
            self.l.workspace.capture(next)
        }
        self.l.workspace.panels.sidebar = self.sidebar;
    }
    fn switch_catalog(&mut self, i: usize, w: &mut Window, cx: &mut C) {
        self.snapshot_tab();
        self.restore_catalog(i, w, cx)
    }
    fn restore_catalog(&mut self, i: usize, w: &mut Window, cx: &mut C) {
        let Some(tab) = self.l.workspace.tabs.get(i).cloned() else {
            return;
        };
        self.preview(false, cx);
        self.desk.stop_play();
        if self.l.tab == Tab::Accounts {
            self.section(Section::Websites, w, cx)
        }
        self.overlay = Overlay::None;
        self.l.workspace.active = i;
        self.l.tab = tab.page;
        self.l.q = tab.query;
        self.l.provider = tab.provider;
        self.l.kind = tab.kind;
        self.l.free = tab.free;
        self.l.sort = tab.sort;
        self.l.flip = tab.flip;
        self.l.selected = tab.selected;
        self.l.filter = tab.filter;
        self.search
            .update(cx, |field, cx| field.set_value(self.l.q.clone(), w, cx));
        for (field, value) in self.filter_inputs.iter().zip([
            &self.l.filter.creator,
            &self.l.filter.format,
            &self.l.filter.license,
        ]) {
            field.update(cx, |f, cx| {
                f.set_value(value.clone().unwrap_or_default(), w, cx)
            })
        }
        self.scroll = UniformListScrollHandle::new();
        self.serial += 1;
        self.busy = false;
        self.variant = 0;
        self.desk.variants = false;
        self.web_visible(self.browser_showing());
        if self.browser_showing() {
            self.restore_web()
        }
        if self.l.tab == Tab::Discover {
            self.l.last_discovery = self.l.q.clone();
            self.request(false, cx)
        }
        self.rebuild(cx);
        self.reload(cx);
        self.focus.focus(w, cx);
        self.save();
        cx.notify();
    }
    pub fn new_catalog(&mut self, duplicate: bool, w: &mut Window, cx: &mut C) {
        self.snapshot_tab();
        let ws = &mut self.l.workspace;
        if ws.tabs.len() >= TAB_LIMIT {
            self.status = format!("Close a tab before opening more than {TAB_LIMIT}");
            return;
        }
        let mut c = if duplicate {
            ws.tabs.get(ws.active).cloned()
        } else {
            None
        }
        .unwrap_or_else(|| {
            Catalog::snapshot(&Layout {
                tab: Tab::Library,
                q: String::new(),
                ..Default::default()
            })
        });
        c.pinned = false;
        ws.tabs.push(c);
        ws.panels.tabs = true;
        let i = ws.tabs.len() - 1;
        self.restore_catalog(i, w, cx)
    }
    pub fn next_catalog(&mut self, reverse: bool, w: &mut Window, cx: &mut C) {
        let n = self.l.workspace.tabs.len();
        if n == 0 {
            return;
        }
        let i = (self.l.workspace.active + if reverse { n - 1 } else { 1 }) % n;
        self.switch_catalog(i, w, cx)
    }
    pub fn close_catalog(&mut self, which: Option<usize>, w: &mut Window, cx: &mut C) {
        self.snapshot_tab();
        let ws = &mut self.l.workspace;
        let i = which.unwrap_or(ws.active);
        if ws.tabs.get(i).is_some_and(|t| t.pinned) {
            self.status = "Unpin the tab to close it".into();
            return;
        }
        if ws.tabs.len() <= 1 {
            ws.panels.tabs = false;
            self.preview(false, cx);
        } else if ws.remove(i) {
            let active = ws.active;
            self.restore_catalog(active, w, cx);
            return;
        }
        self.save();
        cx.notify();
    }
    pub fn set_split(&mut self, mode: Split, w: &mut Window, cx: &mut C) {
        if !self.l.tab.catalog() {
            let current = self.l.workspace.active;
            if self.l.workspace.tabs.is_empty() {
                self.tab(Tab::Library, w, cx)
            } else {
                self.restore_catalog(current, w, cx)
            }
        }
        self.overlay = Overlay::None;
        self.l.workspace.panels.mode = mode;
        self.preview(mode.preview(), cx);
        self.web_visible(mode.browser());
        if mode.browser() {
            self.restore_web()
        }
        self.focus.focus(w, cx);
        self.save();
        cx.notify()
    }
    fn store_layout(&mut self, i: usize) {
        self.snapshot_tab();
        self.l.workspace.slots[i] = Some(Saved {
            panels: self.l.workspace.panels.clone(),
            inspect: self.l.inspector,
            compact: self.l.compact,
            large: self.l.large,
            split: self.l.web.split,
        });
        self.status = format!("Saved layout {}", i + 1);
        self.save()
    }
    fn restore_layout(&mut self, i: usize, w: &mut Window, cx: &mut C) {
        let Some(saved) = self.l.workspace.slots[i].clone() else {
            return;
        };
        self.sidebar = saved.panels.sidebar;
        self.l.workspace.panels = saved.panels;
        self.l.inspector = saved.inspect;
        self.l.compact = saved.compact;
        self.l.large = saved.large;
        self.l.web.split = saved.split;
        self.set_split(self.l.workspace.panels.mode, w, cx);
    }
}

#[derive(Clone, Copy)]
enum Choice {
    Set(Split),
    Stack,
    Tabs,
    Duplicate,
    New,
    Pin,
    Group,
    Detach,
    Store(usize),
    Recall(usize),
}
impl Studio {
    fn pick(&mut self, item: Choice, w: &mut Window, cx: &mut C) {
        match item {
            Choice::Set(mode) => self.set_split(mode, w, cx),
            Choice::Stack => self.l.workspace.panels.stacked ^= true,
            Choice::Tabs => self.l.workspace.panels.tabs ^= true,
            Choice::New => self.new_catalog(false, w, cx),
            Choice::Duplicate => self.new_catalog(true, w, cx),
            Choice::Store(i) => self.store_layout(i),
            Choice::Recall(i) => self.restore_layout(i, w, cx),
            Choice::Pin | Choice::Group => {
                self.snapshot_tab();
                let ws = &mut self.l.workspace;
                if let Some(t) = ws.tabs.get_mut(ws.active) {
                    match item {
                        Choice::Pin => t.pinned ^= true,
                        _ => t.group = (t.group + 1) % 4,
                    }
                    ws.panels.tabs = true;
                }
            }
            Choice::Detach => self.detach_window(cx),
        }
        self.save();
        cx.notify()
    }
    pub(super) fn layout_menu(&self, cx: &mut C) -> AnyElement {
        let weak = cx.weak_entity();
        let split = self.split();
        let panels = self.l.workspace.panels.clone();
        let slots = self.l.workspace.slots.clone();
        let pinned = self
            .l
            .workspace
            .tabs
            .get(self.l.workspace.active)
            .is_some_and(|t| t.pinned);
        Button::new("workspace-choices")
            .compact()
            .label("Layout")
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, _| {
                let entry = |label: String, option: Choice, on: bool| {
                    let target = weak.clone();
                    PopupMenuItem::new(label)
                        .checked(on)
                        .on_click(move |_, w, cx| {
                            let _ = target.update(cx, |s, cx| s.pick(option, w, cx));
                        })
                };
                let mut menu = menu
                    .min_w(px(245.))
                    .scrollable(true)
                    .max_h((window.viewport_size().height - px(90.)).clamp(px(295.), px(720.)))
                    .label("Workspace");
                for mode in [Split::Single, Split::Preview, Split::Browser, Split::Studio] {
                    menu = menu.item(entry(mode.title().into(), Choice::Set(mode), mode == split));
                }
                menu = menu
                    .item(entry("Stack panels".into(), Choice::Stack, panels.stacked))
                    .label("Catalog tabs")
                    .item(entry("Show tab strip".into(), Choice::Tabs, panels.tabs))
                    .item(entry(
                        "New library tab     Ctrl+T".into(),
                        Choice::New,
                        false,
                    ))
                    .item(entry(
                        "Duplicate active tab".into(),
                        Choice::Duplicate,
                        false,
                    ))
                    .item(entry(
                        if pinned {
                            "Unpin active tab"
                        } else {
                            "Pin active tab"
                        }
                        .into(),
                        Choice::Pin,
                        pinned,
                    ))
                    .item(entry("Cycle group color".into(), Choice::Group, false))
                    .item(entry("Open in new window".into(), Choice::Detach, false))
                    .label("Saved layouts");
                for (i, slot) in slots.iter().enumerate() {
                    if let Some(s) = slot {
                        menu = menu.item(entry(
                            format!("{}    {}", i + 1, s.panels.mode.title()),
                            Choice::Recall(i),
                            s.panels == panels,
                        ));
                    }
                    let op = if slot.is_some() { "Replace" } else { "Save to" };
                    menu = menu.item(entry(
                        format!("{op} layout {}", i + 1),
                        Choice::Store(i),
                        false,
                    ));
                }
                menu
            })
            .into_any_element()
    }
    pub(super) fn catalog_bar(&self, cx: &mut C) -> AnyElement {
        let ws = &self.l.workspace;
        let active = ws.active;
        let mut strip = row()
            .id("catalog-tabs")
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .gap(px(3.));
        for (i, t) in ws.tabs.iter().enumerate() {
            let title = t.title();
            let drag = DragTab {
                index: i,
                title: title.clone(),
            };
            let selected = i == active && self.l.tab.catalog();
            let mut slot = row()
                .id(("catalog-tab", i))
                .h(px(31.))
                .px(px(9.))
                .max_w(px(230.))
                .flex_shrink_0()
                .cursor_pointer()
                .bg(rgb(if selected { SURFACE } else { PANEL }))
                .border_b_2()
                .border_color(rgb(if selected {
                    GOLD
                } else {
                    match t.group {
                        1 => 0x559edc,
                        2 => 0x69b495,
                        3 => 0xd48f71,
                        _ => PANEL,
                    }
                }))
                .hover(|r| r.bg(rgb(0x292d32)))
                .on_click(cx.listener(move |s, _, w, cx| s.switch_catalog(i, w, cx)))
                .on_drag(drag, |tab, _, _, cx| cx.new(|_| tab.clone()))
                .drag_over::<DragTab>(|d, _, _, _| d.bg(rgb(TINT)).border_color(rgb(GOLD)))
                .on_drop(cx.listener(move |s, tab: &DragTab, _, cx| {
                    s.l.workspace.reorder(tab.index, i);
                    s.save();
                    cx.notify();
                }));
            if t.page == Tab::Discover && !t.provider.is_empty() {
                slot = slot.child(self.source_icon(&t.provider, 15.))
            } else {
                slot = slot.child(
                    glyph(if t.page == Tab::Discover {
                        "compass"
                    } else {
                        "library"
                    })
                    .size(px(14.)),
                )
            }
            let pinned = t.pinned;
            let close = div()
                .id(("close-catalog", i))
                .rounded(px(3.))
                .p(px(2.))
                .hover(|d| d.bg(rgb(0x444a51)))
                .child(
                    glyph(if pinned { "pin" } else { "x" })
                        .size(px(13.))
                        .text_color(rgb(if pinned { GOLD } else { MID })),
                )
                .on_click(cx.listener(move |s, _, w, cx| {
                    cx.stop_propagation();
                    if pinned {
                        if let Some(tab) = s.l.workspace.tabs.get_mut(i) {
                            tab.pinned = false;
                            s.save();
                            cx.notify()
                        }
                    } else {
                        s.close_catalog(Some(i), w, cx)
                    }
                }));
            strip = strip.child(slot.child(line(title).text_size(px(12.))).child(close));
        }
        row()
            .h(px(35.))
            .gap(px(3.))
            .px(px(8.))
            .bg(rgb(BLACK))
            .border_b_1()
            .border_color(rgb(LINE))
            .flex_shrink_0()
            .child(strip)
            .child(button(cx, "new-catalog", "plus", "", false, |s, w, cx| {
                s.new_catalog(false, w, cx)
            }))
            .child(button(
                cx,
                "dual-preview",
                "columns-2",
                "Preview",
                self.split().preview(),
                |s, w, cx| {
                    let mode = match s.split() {
                        Split::Studio => Split::Browser,
                        Split::Browser => Split::Studio,
                        Split::Preview => Split::Single,
                        _ => Split::Preview,
                    };
                    s.set_split(mode, w, cx)
                },
            ))
            .child(button(
                cx,
                "dual-browser",
                "globe",
                "Browser",
                self.split().browser(),
                |s, w, cx| {
                    let mode = match s.split() {
                        Split::Studio => Split::Preview,
                        Split::Preview => Split::Studio,
                        Split::Browser => Split::Single,
                        _ => Split::Browser,
                    };
                    s.set_split(mode, w, cx)
                },
            ))
            .child(button(
                cx,
                "dock-stack",
                "rows-2",
                "",
                ws.panels.stacked,
                |s, _, _| {
                    s.l.workspace.panels.stacked ^= true;
                    s.save()
                },
            ))
            .child(button(
                cx,
                "pop-pane",
                "external-link",
                "",
                false,
                |s, _, cx| s.detach_window(cx),
            ))
            .into_any_element()
    }
    fn divider(&self, kind: Divider, stack: bool, span: f32, cx: &mut C) -> AnyElement {
        let key = match kind {
            Divider::Main => "main-split",
            Divider::Nested => "nested-split",
            Divider::Inspector => "resize-inspector",
        };
        div()
            .id(key)
            .bg(rgb(LINE))
            .hover(|d| d.bg(rgb(GOLD)))
            .flex_shrink_0()
            .when(stack, |d| {
                d.h(px(5.)).w_full().cursor(CursorStyle::ResizeUpDown)
            })
            .when(!stack, |d| {
                d.w(px(5.)).h_full().cursor(CursorStyle::ResizeLeftRight)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    let panels = &s.l.workspace.panels;
                    let start = match kind {
                        Divider::Main => panels.share,
                        Divider::Nested => panels.nested,
                        Divider::Inspector => panels.inspector,
                    };
                    s.resize = Some(Resize {
                        kind,
                        start,
                        span,
                        origin: f32::from(if stack { e.position.y } else { e.position.x }),
                        vertical: stack,
                    });
                    cx.stop_propagation()
                }),
            )
            .into_any_element()
    }
    pub(super) fn resizing(&mut self, e: &MouseMoveEvent, cx: &mut C) {
        let Some(drag) = &self.resize else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.resize_end();
            return;
        }
        let delta = f32::from(if drag.vertical {
            e.position.y
        } else {
            e.position.x
        }) - drag.origin;
        let p = &mut self.l.workspace.panels;
        let v = (drag.start + delta / drag.span.max(1.)).clamp(0.22, 0.78);
        match drag.kind {
            Divider::Main => p.share = v,
            Divider::Nested => p.nested = v,
            Divider::Inspector => p.inspector = (drag.start - delta).clamp(245., 620.),
        }
        cx.notify()
    }
    pub(super) fn resize_end(&mut self) {
        if self.resize.take().is_some() {
            self.save()
        }
    }
    pub(super) fn inspector_divider(&self, cx: &mut C) -> AnyElement {
        self.divider(Divider::Inspector, false, 1., cx)
    }
}

#[derive(Clone, Copy)]
struct Sizes {
    first: f32,
    second: f32,
    stacked: bool,
    span: f32,
}
impl Sizes {
    // Keep the compact gallery and its toolbars usable before allowing side-by-side views.
    fn split(width: f32, height: f32, prefer_stack: bool, ratio: f32, minimum: f32) -> Self {
        let stacked = prefer_stack || width < minimum * 2. + 5.;
        let span = if stacked { height } else { width };
        let usable = (span - 5.).max(1.);
        let limit = if stacked {
            205_f32.min(usable * 0.5)
        } else {
            minimum
        };
        let first = (usable * ratio).clamp(limit, usable - limit);
        Self {
            first,
            second: usable - first,
            stacked,
            span,
        }
    }
    fn wrap(&self, left: AnyElement, divider: AnyElement, right: AnyElement) -> AnyElement {
        let panel = if self.stacked {
            col()
        } else {
            row().items_stretch().gap_0().min_h_0().min_w_0()
        };
        let first = col()
            .flex_shrink_0()
            .overflow_hidden()
            .when(self.stacked, |c| c.h(px(self.first)).w_full())
            .when(!self.stacked, |c| c.w(px(self.first)).h_full())
            .child(left);
        panel
            .flex_1()
            .overflow_hidden()
            .child(first)
            .child(divider)
            .child(col().flex_1().overflow_hidden().child(right))
            .into_any_element()
    }
}
impl Studio {
    pub fn detach_window(&mut self, cx: &mut C) {
        self.snapshot_tab();
        let mut l = self.l.clone();
        if !l.tab.catalog() {
            l.tab = Tab::Library;
            l.q.clear();
            l.provider.clear();
            l.kind.clear()
        }
        l.workspace = Workspace::default();
        l.web = WebLayout::default();
        let mut settings = self.settings.clone();
        settings.workspace = serde_json::to_value(l).unwrap_or_default();
        let icons = self.icons.clone();
        let selected = self.zoom.then_some(self.selected.clone()).flatten();
        let compare = self.pinned.clone();
        let hidden = fixture_check();
        cx.defer(move |cx| {
            let bounds = Bounds::centered(None, size(px(1050.), px(760.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(760.), px(540.))),
                    show: !hidden,
                    focus: !hidden,
                    ..Default::default()
                },
                cx,
                move |w, cx| {
                    w.set_window_title("Mod Workshop   /   Detached catalog");
                    cx.new(|cx| {
                        let mut studio = Studio::new(settings, icons, true, w, cx);
                        studio.pinned = compare;
                        if let Some(item) = selected {
                            studio.select_item(item, cx);
                            studio.preview(true, cx);
                        }
                        studio
                    })
                },
            )
            .detach_and_log_err(cx)
        });
    }
    fn gallery_view(&mut self, width: f32, height: f32, cx: &mut C) -> AnyElement {
        let dense = height < 307.;
        self.cols = if self.l.compact || dense {
            1
        } else if self.l.tab == Tab::Compare {
            2
        } else {
            ((width - 18.) / if self.l.large { 274. } else { 188. })
                .floor()
                .max(1.) as usize
        };
        let mut d = col().flex_1().child(self.toolbar(cx, width, dense));
        if self.l.tab == Tab::Downloads {
            d = d.child(self.transfers(cx))
        }
        d.child(self.gallery(cx, dense)).into_any_element()
    }
    fn preview_column(&mut self, width: f32, cx: &mut C) -> AnyElement {
        if let Some(item) = self.selected.clone() {
            self.viewer_panel(&item, width, cx)
        } else {
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(glyph("scan-eye").size(px(30.)))
                .child(small("Select an asset to preview"))
                .into_any_element()
        }
    }
    fn library_panes(&mut self, width: f32, height: f32, nested: bool, cx: &mut C) -> AnyElement {
        if self.split().preview() {
            let p = &self.l.workspace.panels;
            let sizes = Sizes::split(
                width,
                height,
                p.stacked,
                if nested { p.nested } else { p.share },
                455.,
            );
            let gallery = self.gallery_view(
                if sizes.stacked { width } else { sizes.first },
                if sizes.stacked { sizes.first } else { height },
                cx,
            );
            let preview = self.preview_column(if sizes.stacked { width } else { sizes.second }, cx);
            let divider = self.divider(
                if nested {
                    Divider::Nested
                } else {
                    Divider::Main
                },
                sizes.stacked,
                sizes.span,
                cx,
            );
            sizes.wrap(gallery, divider, preview)
        } else if self.zoom && self.selected.is_some() {
            self.preview_column(width, cx)
        } else {
            self.gallery_view(width, height, cx)
        }
    }
    pub(super) fn workspace_view(
        &mut self,
        width: f32,
        height: f32,
        w: &mut Window,
        cx: &mut C,
    ) -> AnyElement {
        let p = &self.l.workspace.panels;
        if self.split().browser() {
            let sizes = Sizes::split(
                width,
                height,
                p.stacked && self.split() != Split::Studio && (!self.l.web.split || height >= 760.),
                p.share,
                if self.split() == Split::Studio || self.l.web.split {
                    368.
                } else {
                    478.
                },
            );
            let gallery = self.library_panes(
                if sizes.stacked { width } else { sizes.first },
                if sizes.stacked { sizes.first } else { height },
                true,
                cx,
            );
            let browser = self.web_panel(w, cx, if sizes.stacked { width } else { sizes.second });
            let divider = self.divider(Divider::Main, sizes.stacked, sizes.span, cx);
            sizes.wrap(gallery, divider, browser)
        } else {
            self.library_panes(width, height, false, cx)
        }
    }
    pub fn leave_preview(&mut self, cx: &mut C) {
        if self.l.workspace.panels.mode.preview() {
            self.l.workspace.panels.mode = if self.l.workspace.panels.mode.browser() {
                Split::Browser
            } else {
                Split::Single
            };
        }
        self.preview(false, cx);
        self.web_visible(self.browser_showing());
        self.save()
    }
    pub fn expand_preview(&mut self) {
        self.desk.viewer.expanded ^= true;
        self.web_visible(self.browser_showing())
    }
    pub fn want_preview(&mut self, cx: &mut C) {
        if self.split().preview() && self.zoom {
            self.expand_preview()
        } else {
            self.preview(true, cx)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Catalog, Layout, Sizes, Split, Tab};
    #[test]
    fn roundtrip_reorder_and_pin() {
        let mut l = Layout::default();
        for (i, q) in ["forest", "rock", "ocean"].iter().enumerate() {
            l.q = q.to_string();
            l.workspace.tabs.push(Catalog::snapshot(&l));
            l.workspace.active = i;
        }
        l.workspace.tabs[0].pinned = true;
        l.workspace.panels.mode = Split::Studio;
        let mut l: Layout = serde_json::from_value(serde_json::to_value(l).unwrap()).unwrap();
        l.workspace.sanitize();
        let w = &mut l.workspace;
        assert!(!w.remove(0));
        assert_eq!(w.tabs.len(), 3);
        w.reorder(0, 2);
        assert_eq!(w.tabs[w.active].query, "ocean");
        w.reorder(1, 0);
        assert_eq!(w.tabs[w.active].query, "ocean");
        assert!(w.remove(w.active));
        assert_eq!(w.tabs[w.active].query, "rock");
        assert_eq!(w.panels.mode, Split::Studio);
    }
    #[test]
    fn narrower_panes_stack_and_tabs_reject_private_links() {
        let d = Sizes::split(1440., 770., false, 0.1, 455.);
        assert!(!d.stacked && d.first >= 455. && d.second >= 455.);
        let d = Sizes::split(800., 505., false, 0.48, 455.);
        assert!(d.stacked && d.first > 200. && d.second > 200.);
        let mut l = Layout {
            q: "https://example.org/personal?key=private".into(),
            ..Default::default()
        };
        l.workspace.capture(Catalog::snapshot(&l));
        assert!(l.workspace.tabs.is_empty());
        l.q = "rock".into();
        l.tab = Tab::Accounts;
        assert!(!Catalog::snapshot(&l).valid());
    }
}
