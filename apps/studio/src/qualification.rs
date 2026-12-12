//! Opt-in finite desktop lifecycle test invoked by the build CLI. Never sends OS input.
use super::*;
use serde_json::json;
use std::time::Duration;
impl Studio {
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
 for tab in [Tab::Discover,Tab::Library,Tab::Stars,Tab::Downloads,Tab::Compare,Tab::Workstation,Tab::Accounts,Tab::Settings,Tab::Map]{
 let name=format!("{tab:?}");
 let _=this.update(cx,|s,cx|{
 s.l.tab=tab;s.l.kind.clear();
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
