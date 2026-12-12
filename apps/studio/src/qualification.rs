//! Opt-in finite desktop lifecycle test invoked by the build CLI. Never sends OS input.
use super::*;
use serde_json::json;
use std::time::Duration;
#[cfg(feature = "render-check")]
pub(crate) fn record_scene(window: &mut Window, name: &str) {
    if let Ok(pixels) = window.render_to_image() {
        let _ = pixels.save(format!("target/scene-{name}.png"));
    }
}
impl Studio {
    pub fn qualify_browser(cx: &mut Context<Self>) {
        cx.spawn(async move|this,cx|{
            let start=Instant::now();
            let _=this.update(cx,|s,cx|{
                s.open_page(0,"https://example.org/",false,false);
                s.open_page(1,"https://example.com/",false,false);
                cx.notify()
            });
            let mut first=0;
            let mut second=false;
            let mut ready=false;
            for _ in 0..150{
                cx.background_executor().timer(Duration::from_millis(200)).await;
                let is_ready=this.update(cx,|s,_|{
                    let (a,n,l)=s.browser.check(0);
                    let (b,_,r)=s.browser.check(1);
                    a>0 && b>0 && l && r && (!second || n==2)
                }).unwrap_or(false);
                if is_ready{
                    if second{ready=true;break}
                    first=start.elapsed().as_millis();
                    let _=this.update(cx,|s,cx|{s.open_page(0,"https://example.com/",true,false);cx.notify()});
                    second=true;
                }
            }
            cx.background_executor().timer(Duration::from_millis(500)).await;
            #[cfg(feature="render-check")]
            let _=this.update_in(cx,|_,w,_|record_scene(w,"Split"));
            let check=this.update(cx,|s,cx|{
                let data=json!({"success":ready,"first_views_ms":first,"views":[s.browser.check(0),s.browser.check(1)],"renders":s.frames});
                s.close_test_panes(cx);
                data
            });
            for _ in 0..50{
                cx.background_executor().timer(Duration::from_millis(200)).await;
                if !this.update(cx,|s,_|s.busy_closing()).unwrap_or(false){break}
            }
            let _=this.update(cx,move|s,cx|{
                if let Ok(mut data)=check && let Ok(base)=std::env::current_dir(){
                    data["closed"]=json!(!s.busy_closing());
                    data["elapsed_ms"]=json!(start.elapsed().as_millis());
                    let _=mw_sdk::save_json(&base.join("target/browser-check.json"),&data);
                }
                cx.quit()
            });
        }).detach()
    }
    pub fn qualification(cx: &mut Context<Self>, out: PathBuf) {
        cx.spawn(async move|this,cx|{
 let clock=Instant::now();
 let mut checks=vec![];
 for tick in 0..90{
 cx.background_executor().timer(Duration::from_millis(200)).await;
 let ready=this.update(cx,|s,_|!s.busy&&!s.rows.is_empty()&&s.thumbs.values().any(Option::is_some)).unwrap_or(false);
 if ready||tick==89{break}
 }
 let ready=clock.elapsed().as_millis();
 for tab in [Tab::Discover,Tab::Library,Tab::Stars,Tab::Downloads,Tab::Compare,Tab::Workstation,Tab::Browser,Tab::Accounts,Tab::Settings,Tab::Map]{
 let name=format!("{tab:?}");
 let _=this.update(cx,|s,cx|{
 s.l.tab=tab;s.l.kind.clear();
 if s.l.tab==Tab::Accounts{s.directory_art(String::new(),false);}
 if s.l.tab==Tab::Discover{s.l.sort=mw_sdk::ordering::Field::Downloads as usize}
 if s.l.tab!=Tab::Discover{s.l.q.clear()}
 if s.l.tab==Tab::Compare{s.pinned=s.local.iter().take(2).cloned().collect()}
 if s.l.tab==Tab::Map{
 let mut editor=mw_scene::Editor::new(mw_scene::Scene::new("Preview")).unwrap();
 let _=editor.add(mw_scene::Kind::Box,"Box",[0.,2.,0.]);
 s.desk.editor=editor;s.desk.selected=1;s.toggle_play(cx)
 }
 s.rebuild(cx);cx.notify();
 });
 cx.background_executor().timer(Duration::from_millis(360)).await;
 #[cfg(feature="render-check")]
 if name=="Library" && fixture_check() {
    this.update_in(cx,|s,w,cx|{
        s.l.sort=0;
        s.search.update(cx,|field,cx|field.set_value("",w,cx));
        s.new_catalog(true,w,cx);
        let index=s.rows.iter().position(|a|a.name()=="Mage").expect("Mage fixture");
        s.select(index,cx);
        s.set_split(Split::Preview,w,cx);
        assert!(s.zoom&&s.split()==Split::Preview);
    }).unwrap();
    cx.background_executor().timer(Duration::from_millis(1050)).await;
    this.update_in(cx,|s,w,cx|{
        record_scene(w,"Workspace");
        s.l.web.split=true;
        s.set_split(Split::Studio,w,cx);
        assert!(s.zoom && s.browser_showing() && s.split()==Split::Studio);
        s.detach_window(cx);
    }).unwrap();
    cx.background_executor().timer(Duration::from_millis(1000)).await;
    this.update_in(cx,|s,w,cx|{
        record_scene(w,"Dock");
        assert!(cx.windows().len()>1,"detached window absent");
        s.l.web.split=false;
        s.set_split(Split::Single,w,cx);
        s.close_catalog(None,w,cx);
        s.l.workspace=Workspace::default();
        s.save();
        assert!(!s.zoom&&!s.browser_showing()&&!s.detached);
    }).unwrap();
 }
 #[cfg(feature="render-check")]
 if matches!(name.as_str(),"Discover"|"Accounts"|"Browser"|"Map"){
    let _=this.update_in(cx,|_,w,_|record_scene(w,&name));
    if name=="Accounts"{
        // Local catalog only. Never open or record a sign-in window.
        for (query,scene) in [("LimeZu","Creator"),("mapbox/maki","Repository"),("smut","FindNetwork"),("sfmlab.com","FindSfm"),("","")] {
            let _=this.update_in(cx,|s,w,cx|{
                s.saves.filter.update(cx,|field,cx|field.set_value(query,w,cx));
                s.saves.search=query.to_lowercase();
                s.saves.reindex();
                cx.notify();
            });
            cx.background_executor().timer(Duration::from_millis(220)).await;
            if !scene.is_empty(){let _=this.update_in(cx,|s,w,_|if s.site.is_none(){record_scene(w,scene)});}
        }
        // Empty, in-memory state only. Do not enable or contact any private site.
        let _=this.update(cx,|s,cx|{
            s.saves.section=Section::Private;
            s.accounts.prefs=Default::default();s.accounts.network_site=mw_sdk::lab::SITES[0];
            s.accounts.notice.clear();s.accounts.results.clear();
            cx.notify()
        });
        cx.background_executor().timer(Duration::from_millis(250)).await;
        let _=this.update_in(cx,|s,w,cx|{
            if s.site.is_none(){record_scene(w,"Network")}
            s.saves.section=Section::Websites;cx.notify()
        });
    }
 }
 if let Ok(row)=this.update(cx,|s,_|json!({"tab":name,"visible_records":s.rows.len(),"preview_count":s.thumbs.values().filter(|x|x.is_some()).count(),"play_ticks":s.desk.play.as_ref().map(|sim|sim.tick()),"renders":s.frames,"icons":online::sources().iter().filter(|key|s.icons.contains_key(*key)).count(),"tools":s.desk.tools.tools.len(),"local":s.local.len()})){checks.push(row)}
 }
 let _=this.update(cx,|s,cx|{
 s.desk.stop_play();
 let _=mw_sdk::save_json(&out,&json!({"ready_ms":ready,"elapsed_ms":clock.elapsed().as_millis(),"views":checks}));
 cx.quit()
 });
 }).detach()
    }
}
