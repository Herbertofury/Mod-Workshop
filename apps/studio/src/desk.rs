use super::*;
use mw_scene::{Editor, Input as Player, Kind, Scene, Simulation};
use mw_sdk::worker::{Worker, supervise};
use mw_sdk::{
    browser::Browser,
    mesh::Model,
    tools::{Workstation, app_command},
};
use std::process::Stdio;
use std::time::Duration;
pub struct Desk {
    pub tools: Workstation,
    pub browser: Browser,
    pub audio: Option<Worker>,
    pub editor: Editor,
    pub file: PathBuf,
    pub selected: u64,
    pub play: Option<Simulation>,
    pub epoch: u64,
    pub movement: Player,
    pub frame: Option<Arc<RenderImage>>,
    pub camera: [f32; 3],
    pub wire: bool,
    pub model: Option<Arc<Model>>,
    render: u64,
    pub variants: bool,
    pub error: Option<String>,
    pub scale: f32,
    pub edit_path: Option<(String, String, PathBuf)>,
}
impl Desk {
    pub fn new(root: &std::path::Path) -> Self {
        let file = root.join(".modworkshop").join("studio.scene.json");
        let mut error = None;
        let editor = if file.exists() {
            std::fs::read_to_string(&file)
                .map_err(msg)
                .and_then(|raw| Scene::from_json(&raw))
                .and_then(Editor::new)
                .unwrap_or_else(|e| {
                    error = Some(e);
                    Editor::new(Scene::new("Recovery")).unwrap()
                })
        } else {
            Editor::new(Scene::new("Untitled map")).unwrap()
        };
        Self {
            tools: Workstation::load().unwrap_or_default(),
            browser: Browser::default(),
            audio: None,
            editor,
            file,
            selected: 0,
            play: None,
            epoch: 0,
            movement: Player::default(),
            frame: None,
            camera: [0.52, 0.32, 1.55],
            wire: false,
            model: None,
            render: 0,
            variants: false,
            error,
            scale: 28.,
            edit_path: None,
        }
    }
    pub fn reset(&mut self) {
        self.frame = None;
        self.model = None;
        self.camera = [0.52, 0.32, 1.55];
        self.wire = false;
        self.render += 1;
        self.variants = false;
        self.stop_audio()
    }
    pub fn stop_play(&mut self) {
        self.play = None;
        self.epoch += 1;
        self.movement = Player::default()
    }
    pub fn stop_audio(&mut self) {
        if let Some(mut child) = self.audio.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    pub fn store(&self) -> Result<()> {
        if self.error.is_some() {
            return Err("Original scene could not be loaded. Save to a new path first.".into());
        }
        mw_sdk::save_json(&self.file, self.editor.scene()).map_err(msg)
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        self.stop_audio()
    }
}
impl Studio {
    pub fn browse(&mut self, url: &str) {
        self.status = match self.desk.browser.navigate(url) {
            Ok(_) => "Opened Noxviola preview   /   Public sites only · avoid signing in".into(),
            Err(e) => e,
        };
    }
    pub fn launch(&mut self, app: String, asset: Option<String>) {
        let root = self.root();
        let tx = self.tx.clone();
        let tools = self.desk.tools.clone();
        let epoch = self.epoch;
        self.status = format!("Verifying {app}…");
        std::thread::spawn(move || {
            let res = Library::open(&root).map_err(msg).and_then(|l| {
                tools.open(
                    &app,
                    asset.as_deref().map(|key| (&l, key)),
                    &root.join("Working Files"),
                )
            });
            post(&tx, move |s, _| {
                if s.epoch == epoch {
                    match res {
                        Ok(v) => {
                            s.status = format!(
                                "Opened {app}   /   {}",
                                v["working_copy"].as_str().unwrap_or("Editor launched")
                            );
                            if let (Some(id), Some(path)) = (asset, v["working_copy"].as_str()) {
                                s.desk.edit_path = Some((id, app, PathBuf::from(path)))
                            }
                        }
                        Err(e) => s.status = e,
                    }
                }
            });
        });
    }
    pub fn audition(&mut self, item: Item) {
        self.desk.stop_audio();
        let tools = self.desk.tools.clone();
        let tx = self.tx.clone();
        let root = self.root();
        let key = item.key();
        let epoch = self.epoch;
        self.status = "Preparing audio…".into();
        std::thread::spawn(move || {
            let res = (|| -> Result<(PathBuf, Vec<u8>)> {
                let exe = tools.tool("ffplay")?.checked(false)?;
                let data = match item {
                    Item::Local(a) => {
                        if a.bytes > 64 << 20 {
                            return Err("Use the external editor for files over 64 MiB".into());
                        }
                        let lib = Library::open(&root).map_err(msg)?;
                        let a = lib.verify(&a.id).map_err(msg)?;
                        std::fs::read(lib.path(&a).map_err(msg)?).map_err(msg)?
                    }
                    Item::Web(a) => online::audio_preview(&a)?,
                };
                Ok((exe, data))
            })();
            post(&tx, move |s, _| {
                if epoch != s.epoch || s.l.selected != key {
                    return;
                }
                s.status = match res.and_then(|(exe, data)| {
                    let mut child = app_command(&exe)
                        .args([
                            "-loglevel",
                            "error",
                            "-nodisp",
                            "-autoexit",
                            "-protocol_whitelist",
                            "pipe",
                            "-i",
                            "pipe:0",
                        ])
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .and_then(supervise)
                        .map_err(msg)?;
                    let mut pipe = child.stdin.take().unwrap();
                    std::thread::spawn(move || {
                        use std::io::Write;
                        let _ = pipe.write_all(&data);
                    });
                    s.desk.stop_audio();
                    s.desk.audio = Some(child);
                    Ok("Audio preview started".into())
                }) {
                    Ok(v) => v,
                    Err(e) => e,
                };
            });
        });
    }
    pub fn orbit(&mut self, a: Arc<Asset>, dx: f32, dy: f32, scale: f32) {
        self.zoom = true;
        self.desk.camera[0] += dx;
        self.desk.camera[1] = (self.desk.camera[1] + dy).clamp(-1.55, 1.55);
        self.desk.camera[2] = (self.desk.camera[2] * scale).clamp(0.25, 12.);
        self.desk.render += 1;
        let serial = self.desk.render;
        let epoch = self.epoch;
        let [x, y, z] = self.desk.camera;
        let wire = self.desk.wire;
        let model = self.desk.model.clone();
        let tx = self.tx.clone();
        let root = self.root();
        std::thread::spawn(move || {
            let res = (|| -> Result<_> {
                let m = match model {
                    Some(m) => m,
                    None => Arc::new(Model::load(&Library::open(&root).map_err(msg)?, &a)?),
                };
                let mut frame = m.render(x, y, z, wire)?;
                for p in frame.pixels_mut() {
                    p.0.swap(0, 2)
                }
                Ok((
                    m,
                    Arc::new(RenderImage::new(vec![image::Frame::new(frame)])),
                ))
            })();
            post(&tx, move |s, _| {
                if epoch == s.epoch && serial == s.desk.render {
                    match res {
                        Ok((model, frame)) => {
                            s.status = format!(
                                "DX12   /   {} triangles   /   Static material colors",
                                model.triangles
                            );
                            s.desk.model = Some(model);
                            s.desk.frame = Some(frame)
                        }
                        Err(e) => s.status = e,
                    }
                }
            })
        });
    }
    pub fn map_edit(&mut self, op: impl FnOnce(&mut Editor, u64) -> Result<u64>) {
        self.desk.stop_play();
        let result = op(&mut self.desk.editor, self.desk.selected).and_then(|id| {
            self.desk.selected = id;
            self.desk.store()
        });
        self.status = match result {
            Ok(()) => format!(
                "Map saved   /   {} objects",
                self.desk.editor.scene().nodes.len()
            ),
            Err(e) => e,
        };
    }
    pub fn map_add(&mut self, k: Kind) {
        let x = self.desk.editor.scene().nodes.len() as f32;
        let pos = match k {
            Kind::Terrain => [0., -0.1, 0.],
            Kind::Spawn => [0., 1., 0.],
            Kind::Objective => [3., 1., 0.],
            _ => [(x % 5.) * 1.5 - 3., 2., (x / 5.).floor()],
        };
        self.map_edit(move |e, _| e.add(k, &format!("{k:?}"), pos));
    }
    pub fn place(&mut self, a: &Asset) {
        let p = self.desk.editor.scene().nodes.len() as f32;
        self.map_edit(|e, _| {
            e.place(
                &a.name,
                &a.id,
                &a.sha256,
                [(p % 5.) * 1.5 - 3., 0.5, (p / 5.).floor()],
            )
        });
    }
    pub fn map_key(&mut self, k: &str, cx: &mut Context<Self>) {
        if self.desk.play.is_some() {
            match k {
                "w" | "up" => self.desk.movement.movement[1] = -1.,
                "s" | "down" => self.desk.movement.movement[1] = 1.,
                "a" | "left" => self.desk.movement.movement[0] = -1.,
                "d" | "right" => self.desk.movement.movement[0] = 1.,
                "space" => self.desk.movement.jump = true,
                _ => {}
            }
            return;
        }
        match k {
            "left" | "right" | "up" | "down" | "pageup" | "pagedown" | "r" => {
                self.map_edit(|e, id| {
                    let mut t = e.scene().node(id).ok_or("Select a node first")?.transform;
                    match k {
                        "left" => t.position[0] -= 0.25,
                        "right" => t.position[0] += 0.25,
                        "up" => t.position[2] -= 0.25,
                        "down" => t.position[2] += 0.25,
                        "pageup" => t.position[1] += 0.25,
                        "pagedown" => t.position[1] -= 0.25,
                        "r" => t.rotation[1] += 15.,
                        _ => {}
                    }
                    e.transform(id, t)?;
                    Ok(id)
                })
            }
            "delete" => self.map_edit(|e, id| {
                e.remove(id)?;
                Ok(0)
            }),
            _ => return,
        }
        cx.notify()
    }
    pub fn key_up(&mut self, e: &KeyUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.web_key(&e.keystroke, false, false, w, cx) {
            cx.stop_propagation();
            return;
        }
        match e.keystroke.key.as_str() {
            "a" | "d" | "left" | "right" => self.desk.movement.movement[0] = 0.,
            "s" | "w" | "up" | "down" => self.desk.movement.movement[1] = 0.,
            _ => {}
        }
    }
    pub fn toggle_play(&mut self, cx: &mut Context<Self>) {
        if self.desk.play.is_some() {
            self.desk.stop_play();
            self.status = "Editing authored scene".into();
            return;
        }
        match Simulation::new(self.desk.editor.scene()) {
            Ok(sim) => self.desk.play = Some(sim),
            Err(e) => {
                self.status = e;
                return;
            }
        }
        self.desk.epoch += 1;
        let epoch = self.desk.epoch;
        let library = self.epoch;
        cx.spawn(async move|this,cx|{
 let mut time=Instant::now();let mut owed=0.;
 loop{
 cx.background_executor().timer(Duration::from_millis(15)).await;
 if !this.update(cx,|s,cx|{
 if s.epoch!=library||s.desk.epoch!=epoch{return false}
 let Some(sim)=s.desk.play.as_mut()else{return false};
 owed+=(time.elapsed().as_secs_f32()*60.).min(6.);time=Instant::now();
 while owed>=1.{if let Err(e)=sim.step(s.desk.movement){s.status=e;s.desk.stop_play();return false}owed-=1.;s.desk.movement.jump=false}
 s.status=format!("Playtest    /    {:.1}s   ·   {} objectives   ·   WASD to move, Space to jump",sim.tick()as f32/60.,sim.completed().len());cx.notify();true}).unwrap_or(false){break}
 }
 }).detach()
    }
}
