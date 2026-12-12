//! The viewport keeps at most one foreground render and one speculative
//! video segment in progress. Input changes only replace the pending request.
use super::*;
use mw_sdk::{
    mesh::{Lighting, Model, View},
    preview::{Media, Settings as MediaView},
    tools::Workstation,
};
use std::time::Duration;
#[path = "viewer_controls.rs"]
mod controls;

const SEGMENT: f32 = 6.;
const EPS: f32 = 0.0001;

#[derive(Clone)]
enum Source {
    Model(Arc<Model>),
    Media(Arc<Media>),
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Native,
    Document,
    Uv,
}
struct Job {
    asset: Item,
    root: PathBuf,
    tools: Option<Workstation>,
    data: Option<Source>,
    mode: Mode,
    view: View,
    media: MediaView,
    start: f32,
}
struct Output {
    data: Source,
    frame: Arc<RenderImage>,
}
impl Job {
    fn load(&self) -> Result<Source> {
        let a = match &self.asset {
            Item::Local(a) => a,
            Item::Web(a) if a.source == "kaykit" => {
                return Model::from_embedded_glb(online::glb_preview(a)?)
                    .map(|m| Source::Model(Arc::new(m)));
            }
            Item::Web(a) => {
                // Only read the bounded, decoded catalog derivative. This never
                // follows an arbitrary URL or acquires a full-resolution variant.
                let path = mw_sdk::preview::remote(&self.root, a)?;
                use std::io::Read;
                let mut bytes = vec![];
                std::fs::File::open(path)
                    .map_err(msg)?
                    .take(8 << 20)
                    .read_to_end(&mut bytes)
                    .map_err(msg)?;
                return Media::decode(bytes, "png").map(|m| Source::Media(Arc::new(m)));
            }
        };
        let lib = Library::open(&self.root).map_err(msg)?;
        let tools = || {
            self.tools
                .as_ref()
                .ok_or_else(|| "Workstation unavailable".to_owned())
        };
        if self.mode != Mode::Native {
            Ok(Source::Media(Arc::new(Media::load_document_view(
                &lib,
                a,
                tools()?,
                self.view.yaw,
                self.view.pitch,
                self.mode == Mode::Uv,
            )?)))
        } else if Model::supports(&a.format) {
            Ok(Source::Model(Arc::new(Model::load(&lib, a)?)))
        } else if Media::video(&a.format) {
            Ok(Source::Media(Arc::new(Media::load_video(
                &lib,
                a,
                tools()?,
                self.start,
            )?)))
        } else {
            Ok(Source::Media(Arc::new(Media::load(&lib, a)?)))
        }
    }
    fn run(mut self) -> Result<Output> {
        let data = match self.data.take() {
            Some(v) => v,
            None => self.load()?,
        };
        let mut pixels = match &data {
            Source::Model(m) => m.render_view(&self.view)?,
            Source::Media(m) => m.render(&self.media)?,
        };
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2)
        }
        Ok(Output {
            data,
            frame: Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
        })
    }
}

#[derive(Default)]
pub struct Viewer {
    pub expanded: bool,
    target: Option<Arc<Asset>>,
    frame: Option<Arc<RenderImage>>,
    data: Option<Source>,
    next: Option<Arc<Media>>,
    loading_next: bool,
    next_error: Option<String>,
    mode: Mode,
    view: View,
    media: MediaView,
    position: f32,
    start: f32,
    playing: bool,
    spin: bool,
    repeat: bool,
    muted: bool,
    silent: bool,
    buffering: bool,
    audio_start: f32,
    pub audio_pending: bool,
    error: Option<String>,
    saved_light: Option<(Lighting, String)>,
    ticket: u64,
    inflight: bool,
    pending: bool,
    ticker: u64,
    drag: Option<(Point<Pixels>, MouseButton)>,
    scrubbing: bool,
    resume: bool,
    #[cfg(feature = "render-check")]
    pub frames: usize,
}
fn stamp(ms: f32) -> String {
    let tenths = (ms.max(0.) * 10.).round() as u32;
    format!("{}:{:02}.{}", tenths / 600, (tenths / 10) % 60, tenths % 10)
}
fn segment(pos: f32) -> f32 {
    (pos / SEGMENT).floor() * SEGMENT
}
impl Viewer {
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn supports(format: &str) -> bool {
        Model::supports(format)
            || Media::supports(format)
            || Media::video(format)
            || Media::document(format)
    }
    pub fn clear(&mut self, cx: &mut C) {
        if let Some(img) = self.frame.take() {
            cx.drop_image(img, None)
        }
        *self = Self {
            ticket: self.ticket + 1,
            ticker: self.ticker + 1,
            inflight: self.inflight,
            saved_light: self.saved_light.take(),
            muted: self.muted,
            expanded: self.expanded,
            ..Default::default()
        };
    }
    fn format(&self) -> &str {
        self.target.as_ref().map_or("", |a| &a.format)
    }
    fn is_video(&self) -> bool {
        Media::video(self.format())
    }
    fn is_audio(&self) -> bool {
        Media::audio(self.format())
    }
    fn has_audio(&self) -> bool {
        !self.silent && self.target.as_deref().is_some_and(Media::has_audio)
    }
    fn model(&self) -> Option<&Model> {
        match &self.data {
            Some(Source::Model(m)) => Some(m),
            _ => None,
        }
    }
    fn media_data(&self) -> Option<&Media> {
        match &self.data {
            Some(Source::Media(m)) => Some(m),
            _ => None,
        }
    }
    fn panorama(&self) -> bool {
        matches!(self.format(), "hdr" | "exr")
    }
    fn can_orbit(&self) -> bool {
        self.model().is_some() || self.panorama()
    }
    fn sprites(&self) -> bool {
        self.target.is_some()
            && self.mode == Mode::Native
            && !self.is_audio()
            && !self.is_video()
            && !self.panorama()
            && self
                .media_data()
                .is_some_and(|m| m.frames() == 1 && m.duration() == 0.)
    }
    fn duration(&self) -> f32 {
        match &self.data {
            Some(Source::Model(m)) => self
                .view
                .clip
                .and_then(|i| m.clips().get(i))
                .map_or(0., |v| v.duration),
            Some(Source::Media(m)) if self.is_video() => {
                let end = m.start() + m.duration();
                if m.duration() < SEGMENT - EPS {
                    return end;
                }
                let known = self
                    .target
                    .as_ref()
                    .and_then(|a| a.technical["duration_ms"].as_f64())
                    .unwrap_or_default() as f32
                    * 0.001;
                if known > 0. {
                    known.clamp(end, 86406.)
                } else {
                    end + SEGMENT
                }
            }
            Some(Source::Media(_))
                if self.sprites() && self.media.columns * self.media.rows > 1 =>
            {
                (self.media.columns * self.media.rows) as f32 / self.media.fps
            }
            Some(Source::Media(m)) => m.duration(),
            None => 0.,
        }
    }
    fn set_time(&mut self, pos: f32) {
        self.position = pos.max(0.);
        self.view.time = self.position;
        self.media.time = (self.position - self.start).max(0.);
    }
    fn begin(&mut self, a: Arc<Asset>) {
        self.mode = if Media::document(&a.format) && !Model::supports(&a.format) {
            Mode::Document
        } else {
            Mode::Native
        };
        self.repeat = !Media::audio(&a.format) && !Media::video(&a.format);
        self.view.lighting = self.saved_light.as_ref().map(|v| v.0);
        self.target = Some(a);
    }
    fn move_camera(&mut self, dx: f32, dy: f32, pan: bool) {
        if pan || !self.can_orbit() {
            for pos in [&mut self.view.pan, &mut self.media.pan] {
                pos[0] = (pos[0] + dx).clamp(-4., 4.);
                pos[1] = (pos[1] + dy).clamp(-4., 4.);
            }
        } else {
            self.view.yaw -= dx * 5.;
            self.view.pitch = (self.view.pitch + dy * 4.).clamp(-1.55, 1.55);
            self.media.yaw -= dx * 5.;
            self.media.pitch = (self.media.pitch + dy * 4.).clamp(-1.55, 1.55);
        }
    }
    fn zoom(&mut self, scale: f32) {
        self.view.zoom = (self.view.zoom * scale).clamp(0.12, 32.);
        self.media.zoom = (self.media.zoom * scale).clamp(0.1, 32.);
    }
    fn home(&mut self) {
        self.view = View {
            wire: self.view.wire,
            clip: self.view.clip,
            material: self.view.material,
            lod: self.view.lod,
            skeleton: self.view.skeleton,
            time: self.position,
            lighting: self.view.lighting,
            morph: self.view.morph,
            target: self.view.target,
            ..Default::default()
        };
        self.media = MediaView {
            time: self.media.time,
            columns: self.media.columns,
            rows: self.media.rows,
            fps: self.media.fps,
            sphere: self.media.sphere,
            ..Default::default()
        };
    }
}

impl Studio {
    pub fn preview(&mut self, show: bool, cx: &mut C) {
        self.zoom = show && self.selected.is_some();
        self.desk.stop_audio();
        self.desk.viewer.clear(cx);
        if !self.zoom {
            self.desk.viewer.expanded = false;
        } else if matches!(self.selected, Some(Item::Web(_))) {
            let v = &mut self.desk.viewer;
            v.view.lighting = v.saved_light.as_ref().map(|p| p.0);
            self.render_view(cx);
        } else if let Some(Item::Local(a)) = &self.selected
            && Viewer::supports(&a.format)
        {
            self.desk.viewer.begin(a.clone());
            self.render_view(cx);
        }
        cx.notify()
    }
    pub fn preview_step(&mut self, delta: isize, cx: &mut C) {
        let Some(i) = self
            .rows
            .iter()
            .position(|i| i.key() == self.links.focus(&self.l.selected))
        else {
            return;
        };
        let index = i.saturating_add_signed(delta).min(self.rows.len() - 1);
        self.select(index, cx);
        self.scroll
            .scroll_to_item(index / self.cols, ScrollStrategy::Center);
        self.save();
    }
    fn render_view(&mut self, cx: &mut C) {
        let root = self.root();
        let v = &mut self.desk.viewer;
        let Some(asset) = self.selected.clone() else {
            return;
        };
        if !self.zoom || (v.target.is_none() && matches!(asset, Item::Local(_))) {
            return;
        }
        if v.inflight {
            v.pending = true;
            return;
        }
        let data = v.data.clone();
        let tools = if data.is_none() && (v.mode != Mode::Native || v.is_video()) {
            Some(self.desk.tools.clone())
        } else {
            None
        };
        let job = Job {
            asset,
            root,
            tools,
            data,
            mode: v.mode,
            view: v.view,
            media: v.media,
            start: v.start,
        };
        let ticket = v.ticket;
        let epoch = self.epoch;
        v.inflight = true;
        v.pending = false;
        cx.spawn(async move |this, cx| {
            let output = cx
                .background_executor()
                .spawn(async move { job.run() })
                .await;
            let _ = this.update(cx, |s, cx| {
                let v = &mut s.desk.viewer;
                if s.epoch != epoch {
                    return;
                }
                v.inflight = false;
                if ticket == v.ticket && s.zoom {
                    match output {
                        Ok(output) => {
                            if let Some(old) = v.frame.replace(output.frame) {
                                cx.drop_image(old, None)
                            }
                            let first = v.data.is_none();
                            v.data = Some(output.data);
                            if first
                                && (v.is_video() || Media::document(v.format()))
                                && let Some(a) = &v.target
                            {
                                s.thumbs.remove(&a.id);
                            }
                            v.error = None;
                            #[cfg(feature = "render-check")]
                            {
                                v.frames += 1;
                            }
                            if v.buffering {
                                v.buffering = false;
                                s.preview_audio(cx);
                            }
                        }
                        Err(e) => {
                            v.error = Some(e);
                            v.playing = false;
                            v.spin = false;
                            v.buffering = false;
                            v.pending = false;
                            s.desk.stop_audio();
                        }
                    }
                    cx.notify()
                }
                if s.desk.viewer.pending {
                    s.render_view(cx)
                }
            });
        })
        .detach();
    }
    // Speculation uses one additional bounded decoder, never the UI worker. Only a
    // consecutive segment of the same immutable asset may be adopted at a cut.
    fn queue_segment(&mut self, cx: &mut C) {
        let root = self.root();
        let v = &mut self.desk.viewer;
        let Some(a) = v.target.clone() else { return };
        let start = v.start + SEGMENT;
        if !v.is_video()
            || v.loading_next
            || v.next.is_some()
            || v.next_error.is_some()
            || start + EPS >= v.duration()
            || v.position + 3.0 < start
        {
            return;
        }
        let ticket = v.ticket;
        let epoch = self.epoch;
        let tools = self.desk.tools.clone();
        v.loading_next = true;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let lib = Library::open(&root).map_err(msg)?;
                    Media::load_video(&lib, &a, &tools, start).map(Arc::new)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                let v = &mut s.desk.viewer;
                if v.ticket != ticket || s.epoch != epoch {
                    return;
                }
                v.loading_next = false;
                match res {
                    Ok(m) => v.next = Some(m),
                    Err(e) => v.next_error = Some(e),
                }
                if v.buffering && v.playing {
                    s.preview_seek(start, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn preview_audio(&mut self, cx: &mut C) {
        self.desk.stop_audio();
        let epoch = self.desk.audio_epoch;
        let library_epoch = self.epoch;
        let root = self.root();
        let v = &mut self.desk.viewer;
        if !v.playing || v.muted || !v.has_audio() || v.buffering {
            return;
        }
        let Some(a) = v.target.clone() else { return };
        let tools = self.desk.tools.clone();
        let start = v.position;
        v.audio_start = start;
        v.audio_pending = true;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let lib = Library::open(&root).map_err(msg)?;
                    Media::prepare_audio(&lib, &a, &tools, start)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if epoch != s.desk.audio_epoch || library_epoch != s.epoch {
                    return;
                }
                let v = &mut s.desk.viewer;
                v.audio_pending = false;
                match res.and_then(|start| start()) {
                    Ok(worker) => s.desk.audio = Some(worker),
                    Err(e) if e == Media::NO_AUDIO => v.silent = true,
                    Err(e) => {
                        if v.is_audio() {
                            v.playing = false
                        }
                        if v.is_video() {
                            v.muted = true
                        }
                        v.error = Some(e.clone());
                        s.status = e;
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn switch_segment(&mut self, time: f32, cx: &mut C) -> bool {
        let v = &mut self.desk.viewer;
        let start = segment(time);
        if !v.is_video() || v.start == start {
            return true;
        }
        if let Some(next) = v.next.take().filter(|m| (m.start() - start).abs() < EPS) {
            v.data = Some(Source::Media(next));
            v.start = start;
            v.buffering = false;
            return true;
        }
        v.ticket += 1;
        v.loading_next = false;
        v.next_error = None;
        v.data = None;
        v.start = start;
        v.buffering = v.playing;
        self.desk.stop_audio();
        self.render_view(cx);
        false
    }
    fn preview_seek(&mut self, time: f32, cx: &mut C) {
        let v = &mut self.desk.viewer;
        let pos = time.clamp(0., (v.duration() - EPS).max(0.));
        v.set_time(pos);
        if v.is_video() {
            v.media.time = pos - segment(pos)
        }
        if self.switch_segment(pos, cx) {
            if self.desk.viewer.is_video() && self.desk.viewer.playing {
                self.queue_segment(cx)
            }
            self.preview_audio(cx);
            self.render_view(cx);
        }
        cx.notify()
    }
    pub fn preview_pause(&mut self) {
        let v = &mut self.desk.viewer;
        v.ticker += 1;
        v.playing = false;
        v.spin = false;
        v.buffering = false;
        self.desk.stop_audio();
    }
    pub fn preview_play(&mut self, cx: &mut C) {
        let v = &mut self.desk.viewer;
        if v.playing {
            v.playing = false;
            v.buffering = false;
            self.desk.stop_audio();
            cx.notify();
            return;
        }
        if let Some(m) = v.model()
            && v.view.clip.is_none()
            && !m.clips().is_empty()
        {
            v.view.clip = Some(0);
            v.set_time(0.);
        }
        if v.duration() <= 0. {
            if v.can_orbit() {
                self.toggle_spin(cx)
            }
            return;
        }
        let pos = if v.duration() - v.position < 0.001 {
            0.
        } else {
            v.position
        };
        v.playing = true;
        self.preview_seek(pos, cx);
        self.preview_clock(cx);
    }
    fn toggle_spin(&mut self, cx: &mut C) {
        let v = &mut self.desk.viewer;
        v.spin = !v.spin;
        self.preview_clock(cx);
    }
    fn preview_clock(&mut self, cx: &mut C) {
        let v = &mut self.desk.viewer;
        v.ticker += 1;
        let ticker = v.ticker;
        if !(v.playing || v.spin) {
            return;
        }
        let delay = if v.is_video() { 33 } else { 24 };
        cx.spawn(async move |this, cx| {
            let mut time = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let next = Instant::now();
                let dt = (next - time).as_secs_f32();
                time = next;
                if !this
                    .update(cx, |s, cx| s.preview_tick(ticker, dt, cx))
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn preview_tick(&mut self, ticker: u64, dt: f32, cx: &mut C) -> bool {
        let v = &mut self.desk.viewer;
        if ticker != v.ticker || (!v.playing && !v.spin) {
            return false;
        }
        if !self.zoom || self.site.is_some() {
            self.preview_pause();
            return false;
        }
        if v.audio_pending || v.buffering {
            return true;
        }
        if v.spin {
            v.view.yaw += dt * 0.62;
            v.media.yaw += dt * 0.4;
        }
        let previous_picture = (v.position * 15.).floor();
        if v.playing {
            let duration = v.duration();
            let pos = v.position + dt;
            if pos >= duration {
                let repeat = v.repeat && duration > 0.;
                v.playing = repeat;
                self.preview_seek(
                    if repeat {
                        pos.rem_euclid(duration)
                    } else {
                        duration
                    },
                    cx,
                );
                return repeat || self.desk.viewer.spin;
            }
            if v.is_video() && pos >= v.start + SEGMENT {
                if v.loading_next {
                    v.buffering = true;
                    self.desk.stop_audio();
                    cx.notify();
                    return true;
                }
                if let Some(error) = v.next_error.take() {
                    v.error = Some(error);
                    self.preview_pause();
                    cx.notify();
                    return false;
                }
                if !self.switch_segment(pos, cx) {
                    self.desk.viewer.set_time(pos);
                    return true;
                }
            }
            let v = &mut self.desk.viewer;
            v.set_time(pos);
            if v.has_audio() && !v.muted && pos >= v.audio_start + Media::AUDIO_WINDOW_SECONDS {
                self.preview_audio(cx)
            }
            if self.desk.viewer.is_video() {
                self.queue_segment(cx);
                if (pos * 15.).floor() == previous_picture {
                    return true;
                }
            }
        }
        self.render_view(cx);
        cx.notify();
        true
    }
    pub fn preview_key(&mut self, key: &str, cx: &mut C) -> bool {
        if !self.zoom {
            return false;
        }
        match key {
            "escape" | "f11" if self.desk.viewer.expanded => self.desk.viewer.expanded = false,
            "f11" => self.desk.viewer.expanded = true,
            "escape" | "enter" => self.preview(false, cx),
            "space" => self.preview_play(cx),
            "left" => self.preview_step(-1, cx),
            "right" => self.preview_step(1, cx),
            "r" => {
                self.desk.viewer.home();
                self.render_view(cx)
            }
            "w" if self.desk.viewer.model().is_some() => {
                self.desk.viewer.view.wire ^= true;
                self.render_view(cx)
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}

#[cfg(feature = "render-check")]
impl Studio {
    // Use only the explicitly selected disposable fixture library. No camera/desktop
    // capture, input hooks, profile files or writes to Workshop's working library.
    pub fn qualify_viewer(cx: &mut C) {
        use crate::qualification::record_scene;
        use serde_json::json;
        cx.spawn(async move |this, cx| {
            let mut checks = vec![];
            for _ in 0..100 {
                if this.update(cx, |s, _| !s.rows.is_empty()).unwrap_or(false) {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
            }
            for name in ["Mage", "Animated", "Tone", "Motion", "Pattern"] {
                let start = Instant::now();
                let opened = this
                    .update(cx, |s, cx| {
                        let Some(index) = s.rows.iter().position(|a| a.name() == name) else {
                            return false;
                        };
                        s.select(index, cx);
                        if !s.zoom {
                            s.preview(true, cx)
                        }
                        true
                    })
                    .unwrap_or(false);
                if !opened {
                    checks.push(json!({"name":name,"missing":true}));
                    continue;
                }
                for _ in 0..120 {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                    if this
                        .update(cx, |s, _| {
                            let v = &s.desk.viewer;
                            v.frame.is_some() || v.error.is_some()
                        })
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
                let load_ms = start.elapsed().as_millis();
                let _ = this.update(cx, |s, cx| {
                    let v = &mut s.desk.viewer;
                    match name {
                        "Pattern" => {
                            v.media.columns = 2;
                            v.media.rows = 2;
                        }
                        "Motion" => {
                            s.preview_seek(4.8, cx);
                        }
                        "Animated" => {
                            v.expanded = true;
                            v.view.wire = true;
                            v.view.skeleton = true;
                        }
                        "Mage" => {
                            if let Some(m) = v.model() {
                                v.view.clip = m
                                    .clips()
                                    .iter()
                                    .position(|c| c.name.to_lowercase().contains("walk"))
                            }
                            v.move_camera(0.03, -0.03, false);
                            for _ in 0..16 {
                                s.render_view(cx)
                            }
                        }
                        _ => {
                            v.expanded = false;
                        }
                    }
                    s.preview_play(cx);
                });
                let waiting=Instant::now();
                for _ in 0..240{
                   if !this.update(cx,|s,_|s.desk.viewer.audio_pending).unwrap_or(false){break}
                   cx.background_executor().timer(Duration::from_millis(50)).await;
                }
                let audio_wait_ms = waiting.elapsed().as_millis();
                let first_audio=this.update(cx,|s,_|s.desk.audio.as_ref().map(|w|w.id())).unwrap_or_default();
                let duration = if name == "Motion" { 2350 } else { 680 };
                cx.background_executor()
                    .timer(Duration::from_millis(duration))
                    .await;
                let row=this.update_in(cx,|s,w,_|{
                    if s.site.is_none(){record_scene(w,name);}
                    let v=&s.desk.viewer;
                    json!({"name":name,"load_ms":load_ms,"audio_wait":audio_wait_ms,"position":v.position,"segment":v.start,
                      "frames":v.frames,"clips":v.model().map(|a|a.clips().len()),
                      "duration":v.duration(),"error":v.error,"playing":v.playing,
                      "has_audio_worker":s.desk.audio.is_some(),"continuous":s.desk.audio.as_ref().is_some_and(|w|Some(w.id())==first_audio),"muted":v.muted,
                      "right_asset":v.target.as_ref().is_some_and(|a|a.name==name)})
                }).unwrap_or_default();
                checks.push(row);
            }
            let _ = this.update(cx, |s, cx| s.preview(false, cx));
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = this.update(cx, |s, cx| {
                let v = &s.desk.viewer;
                let cleared = s.desk.audio.is_none()
                    && v.frame.is_none()
                    && !v.inflight
                    && v.data.is_none()
                    && !v.playing
                    && !v.spin
                    && !s.zoom;
                let _ = mw_sdk::save_json(
                    std::path::Path::new("target/viewer-check/results.json"),
                    &json!({"views":checks,"cleared":cleared}),
                );
                cx.quit()
            });
        })
        .detach();
    }
}
