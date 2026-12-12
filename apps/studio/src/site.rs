use super::*;
use mw_sdk::{
    browser::dock::site::{self, Area, Page, Report},
    directory,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
const TOP: f32 = 51.;
const FOOT: f32 = 32.;

pub struct SitePane {
    id: String,
    label: String,
    alias: String,
    report: Report,
    host: site::Window,
    closing: bool,
    quitting: bool,
}
fn area(w: &Window) -> Area {
    let scale = w.scale_factor();
    let top = (TOP * scale).round() as u32;
    let full = w.viewport_size();
    Area {
        x: 0,
        y: top,
        w: (f32::from(full.width) * scale).round().max(80.) as u32,
        h: (((f32::from(full.height) - FOOT) * scale).round() as u32)
            .saturating_sub(top)
            .max(80),
    }
}
fn hwnd(w: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(w).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}
fn message(report: Report) -> &'static str {
    match report {
        Report::Attached => "Connected to browser",
        Report::Loading => "Loading site…",
        Report::Form => "Use the site form. Choose Remember Me when available.",
        Report::Page | Report::Paint | Report::Resized => {
            "Use the site's account menu to check your login or sign out."
        }
        Report::Blocked => {
            "Account pages require an HTTPS link without credentials in the address."
        }
        Report::Failed => "Could not load the site. Try Reload or open the external browser.",
        Report::Closed => "Browser closed",
        Report::Error(e) => e,
    }
}
impl Studio {
    pub(super) fn profile_menu(&self, cx: &mut C) -> AnyElement {
        use gpui_kit::component::{
            button::Button,
            menu::{DropdownMenu, PopupMenuItem},
        };
        let pane = cx.weak_entity();
        let alias = self.l.site_profile.clone();
        Button::new("site-profiles")
            .compact()
            .label(format!("Profile  ·  {alias}"))
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.label("Separate site sessions");
                for name in ["main", "work", "personal", "second"] {
                    let pane = pane.clone();
                    menu = menu.item(PopupMenuItem::new(name).checked(name == alias).on_click(
                        move |_, _, cx| {
                            let _ = pane.update(cx, |s, cx| {
                                s.l.site_profile = name.into();
                                s.status = format!("Using the {name} site profile");
                                s.accounts.notice = String::new();
                                s.save();
                                cx.notify()
                            });
                        },
                    ));
                }
                menu
            })
            .into_any_element()
    }
    pub fn guard_site(w: &mut Window, cx: &mut C) {
        let this = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            this.update(cx, |s, cx| {
                if s.site.is_none() {
                    return true;
                }
                s.close_site(true, w, cx);
                false
            })
            .unwrap_or(true)
        });
    }
    pub(super) fn start_site(&mut self, id: &str, page: Page<'_>, w: &mut Window, cx: &mut C) {
        let result = (|| -> Result<SitePane> {
            let route = directory::all()?
                .iter()
                .find(|r| r.id == id)
                .ok_or("Site route missing")?;
            if self.site.is_some() {
                return Err("Close the active site first".into());
            }
            let alias = self.l.site_profile.clone();
            let tx = self.tx.clone();
            let host = site::Window::open(
                id,
                page,
                &alias,
                hwnd(w).ok_or("Native browser requires a Windows window")?,
                area(w),
                move |msg| {
                    post(&tx, move |s, _| {
                        if let Some(pane) = &mut s.site
                            && !pane.closing
                            && !matches!(msg, Report::Resized | Report::Paint | Report::Attached)
                        {
                            pane.report = msg
                        }
                    });
                },
            )?;
            Ok(SitePane {
                id: id.to_owned(),
                label: route.name.clone(),
                alias,
                report: Report::Loading,
                host,
                closing: false,
                quitting: false,
            })
        })();
        match result {
            Ok(pane) => {
                self.site = Some(pane);
                self.focus.focus(w, cx);
            }
            Err(e) => {
                self.accounts.notice = e.clone();
                self.status = e;
            }
        }
        cx.notify()
    }
    fn close_site(&mut self, quit: bool, w: &mut Window, cx: &mut C) {
        let Some(pane) = &mut self.site else { return };
        pane.quitting |= quit;
        if pane.closing {
            return;
        }
        pane.closing = true;
        pane.host.begin_close();
        cx.spawn_in(w, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(60))
                    .await;
                if this
                    .update_in(cx, |s, w, cx| {
                        if s.site.as_ref().is_some_and(|site| !site.host.finished()) {
                            return false;
                        }
                        if let Some(closed) = s.site.take() {
                            s.accounts.notice = format!(
                                "{}  /  Window closed. Reopen with Visit to use this profile.",
                                closed.label
                            );
                            if closed.quitting {
                                w.remove_window()
                            } else {
                                s.focus.focus(w, cx)
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(true)
                {
                    break;
                }
            }
        })
        .detach();
        cx.notify()
    }
    pub(super) fn site_view(&mut self, w: &mut Window, cx: &mut C) -> AnyElement {
        let id = self.site.as_ref().unwrap().id.clone();
        let icon = self.source_icon(&id, 19.);
        let state = self.site.as_mut().unwrap();
        if !state.closing {
            state.host.resize(area(w))
        }
        let text = if state.closing {
            "Closing browser…"
        } else {
            message(state.report)
        };
        let mut header = row()
            .h(px(TOP))
            .flex_shrink_0()
            .px(px(14.))
            .bg(rgb(PANEL))
            .child(button(
                cx,
                "back-to-accounts",
                "arrow-left",
                "Accounts",
                false,
                |s, w, cx| s.close_site(false, w, cx),
            ))
            .child(icon)
            .child(line(state.label.clone()).font_weight(FontWeight::SEMIBOLD))
            .child(small(format!("Profile   /   {}", state.alias)))
            .child(spacer());
        if let Ok(routes) = directory::all()
            && let Some(route) = routes.iter().find(|r| r.id == id)
            && let Some(url) = &route.login
        {
            header = header.child(button(
                cx,
                "external-site",
                "external-link",
                "External browser",
                false,
                move |_, _, cx| cx.open_url(url),
            ))
        }
        header = header.child(
            button(cx, "close-site", "x", "Close", false, |s, w, cx| {
                s.close_site(false, w, cx)
            })
            .bg(rgb(SURFACE)),
        );
        col()
            .size_full()
            .bg(rgb(BLACK))
            .text_size(px(13.))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI")
            .child(header)
            .child(
                col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(px(12.))
                    .child(glyph("lock").size(px(28.)).text_color(rgb(MID)))
                    .child(line(text)),
            )
            .child(
                row()
                    .px(px(15.))
                    .h(px(FOOT))
                    .flex_shrink_0()
                    .bg(rgb(PANEL))
                    .child(glyph("lock").size(px(14.)).text_color(rgb(GOLD)))
                    .child(small("Site profile"))
                    .child(line(text).text_size(px(12.)).flex_1())
                    .child(small("Noxviola   /   Brave filters")),
            )
            .into_any_element()
    }
}

#[cfg(feature = "render-check")]
impl Studio {
    pub fn check_site(w: &Window, cx: &mut C) {
        use serde_json::json;
        use site::fixture::TestSite;
        use std::{sync::Mutex, time::Duration};
        let parent = hwnd(w).unwrap_or_default();
        let normal = area(w);
        cx.spawn(async move|_this,cx|{
            let clock=Instant::now();
            let test=cx.background_executor().spawn(async move{ TestSite::new() }).await;
            let data=match test{
              Err(e)=>json!({"ok":false,"error":e}),
              Ok(server)=>{
                let mut logs=vec![];
                let mut success=parent!=0;
                for round in 0..3 {
                    let notes=Arc::new(Mutex::new(vec![]));
                    let updates=notes.clone();
                    let mut host=server.open(round,parent,normal,move |note|{
                        let mut stream=updates.lock().unwrap();
                        if stream.len()<100{stream.push(note)}
                    });
                    let mut resized=false;
                    for _ in 0..120{
                        cx.background_executor().timer(Duration::from_millis(90)).await;
                        let ready={
                            let list=notes.lock().unwrap();
                            if list.contains(&Report::Attached)&&list.contains(&Report::Paint)&&!resized {
                                host.resize(Area{w:normal.w-90,h:normal.h-75,..normal});resized=true;
                            }
                            list.contains(&Report::Page)&&list.contains(&Report::Resized)&&server.facts().starts>round&& (round!=0||list.contains(&Report::Blocked))
                        };
                        if ready{ cx.background_executor().timer(Duration::from_millis(540)).await; break }
                        if host.finished(){break}
                    }
                    host.begin_close();
                    for _ in 0..95{
                        if host.finished(){break}
                        cx.background_executor().timer(Duration::from_millis(100)).await;
                    }
                    let list=notes.lock().unwrap().clone();
                    let passed=[Report::Paint,Report::Attached,Report::Page,Report::Resized,Report::Closed].iter().all(|event|list.contains(event))&&host.finished();
                    logs.push(json!({"success":passed,"events":format!("{list:?}"),"requests":server.facts().starts}));
                    success &= passed;
                    if !passed{break}
                }
                let facts=server.facts();
                success &= facts.previous==[false,true,false] && facts.first_party_posts==1 && facts.custom_form && facts.blocked_escape;
                json!({"ok":success,"ms":clock.elapsed().as_millis(),"hosts":logs,"server":facts})
              }
            };
            if let Ok(path)=std::env::current_dir(){let _=mw_sdk::save_json(&path.join("target/site-check.json"),&data);}
            cx.update(|cx|cx.quit());
        }).detach()
    }
}
