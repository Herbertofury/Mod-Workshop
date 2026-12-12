//! Web target bindings. No filesystem or network capabilities are required by this module.
use super::{Command, Editor, Input, Scene, Simulation};
use wasm_bindgen::prelude::*;

type WebResult<T> = std::result::Result<T, JsValue>;
fn error(e: impl ToString) -> JsValue {
    JsValue::from_str(&e.to_string())
}

#[wasm_bindgen]
pub struct SceneEditor {
    editor: Editor,
    simulation: Option<Simulation>,
}
#[wasm_bindgen]
impl SceneEditor {
    #[wasm_bindgen(constructor)]
    pub fn new(scene_json: &str) -> WebResult<SceneEditor> {
        let scene = Scene::from_json(scene_json).map_err(error)?;
        Ok(Self {
            editor: Editor::new(scene).map_err(error)?,
            simulation: None,
        })
    }
    /// Apply one command or a JSON array of commands atomically.
    pub fn apply(&mut self, commands_json: &str) -> WebResult<()> {
        let commands = Command::batch(commands_json).map_err(error)?;
        self.edit()?.apply_many(commands).map_err(error)
    }
    pub fn preview_apply(&self, commands_json: &str) -> WebResult<Vec<f32>> {
        let commands = Command::batch(commands_json).map_err(error)?;
        let mut draft = Editor::new(self.editor.scene().clone()).map_err(error)?;
        draft.apply_many(commands).map_err(error)?;
        draft.scene().render_layout().map_err(error)
    }
    pub fn undo(&mut self) -> WebResult<bool> {
        Ok(self.edit()?.undo())
    }
    pub fn redo(&mut self) -> WebResult<bool> {
        Ok(self.edit()?.redo())
    }
    pub fn authored(&self) -> WebResult<String> {
        self.editor.scene().to_json().map_err(error)
    }
    pub fn layout(&self) -> WebResult<Vec<f32>> {
        self.editor.scene().render_layout().map_err(error)
    }
    pub fn hierarchy(&self) -> WebResult<String> {
        serde_json::to_string(&self.editor.scene().layout().map_err(error)?).map_err(error)
    }
    pub fn surface_at(&self, x: f32, z: f32) -> WebResult<String> {
        serde_json::to_string(&self.editor.scene().surface_at([x, z]).map_err(error)?)
            .map_err(error)
    }
    pub fn preview_frame(&self, frame: u32) -> WebResult<Vec<f32>> {
        self.editor.scene().preview_frame(frame).map_err(error)
    }
    pub fn playback_frame(&self, frame: u32) -> WebResult<Vec<f32>> {
        self.editor
            .scene()
            .animation_frame(frame, true)
            .map_err(error)
    }
    pub fn transform_at(&self, id: f64, frame: u32) -> WebResult<String> {
        if !id.is_finite() || id.fract() != 0. || id <= 0. || id >= super::MAX_ID as f64 {
            return Err(error("Invalid node ID"));
        }
        let n = self
            .editor
            .scene()
            .node(id as u64)
            .ok_or_else(|| error("Node not found"))?;
        let sample = n
            .components
            .timeline
            .as_ref()
            .map_or(n.transform, |t| t.sample(n.transform, frame.into(), false));
        serde_json::to_string(&sample).map_err(error)
    }
    pub fn prefab(&self, id: f64) -> WebResult<String> {
        if !id.is_finite() || id.fract() != 0. || id <= 0. || id >= super::MAX_ID as f64 {
            return Err(error("Invalid node ID"));
        }
        self.editor
            .scene()
            .prefab(id as u64)
            .and_then(|s| s.to_json())
            .map_err(error)
    }
    pub fn motion(&self) -> WebResult<Vec<f32>> {
        match &self.simulation {
            Some(s) => s.render_delta().map_err(error),
            None => Ok(vec![]),
        }
    }
    pub fn can_undo(&self) -> bool {
        self.editor.can_undo()
    }
    pub fn preview_world(&self, id: f64, x: f32, y: f32, z: f32) -> WebResult<Vec<f32>> {
        if !id.is_finite() || id.fract() != 0. || id <= 0. || id >= super::MAX_ID as f64 {
            return Err(error("Invalid node ID"));
        }
        let mut draft = Editor::new(self.editor.scene().clone()).map_err(error)?;
        draft.move_world(id as u64, [x, y, z], 0.).map_err(error)?;
        draft.scene().render_layout().map_err(error)
    }
    pub fn can_redo(&self) -> bool {
        self.editor.can_redo()
    }
    pub fn grounded(&self) -> bool {
        self.simulation.as_ref().is_some_and(Simulation::grounded)
    }
    pub fn translate_world(
        &mut self,
        id: f64,
        x: f32,
        y: f32,
        z: f32,
        spacing: f32,
    ) -> WebResult<()> {
        if !id.is_finite() || id.fract() != 0. || id <= 0. || id >= super::MAX_ID as f64 {
            return Err(error("Invalid node ID"));
        }
        self.edit()?
            .move_world(id as u64, [x, y, z], spacing)
            .map_err(error)
    }
    pub fn snapshot(&self) -> WebResult<String> {
        if let Some(sim) = &self.simulation {
            sim.snapshot().and_then(|s| s.to_json()).map_err(error)
        } else {
            self.authored()
        }
    }
    pub fn start_play(&mut self) -> WebResult<()> {
        self.simulation = Some(Simulation::new(self.editor.scene()).map_err(error)?);
        Ok(())
    }
    pub fn step(&mut self, x: f32, z: f32, jump: bool) -> WebResult<()> {
        self.step_action(x, z, jump, false)
    }
    pub fn step_action(&mut self, x: f32, z: f32, jump: bool, interact: bool) -> WebResult<()> {
        self.simulation
            .as_mut()
            .ok_or_else(|| error("Start play before stepping"))?
            .step_action(
                Input {
                    movement: [x, z],
                    jump,
                },
                interact,
            )
            .map_err(error)
    }
    pub fn tick(&self) -> f64 {
        self.simulation.as_ref().map_or(0., |s| s.tick() as f64)
    }
    pub fn prompt(&self) -> f64 {
        self.simulation
            .as_ref()
            .and_then(Simulation::prompt)
            .unwrap_or_default() as f64
    }
    pub fn message(&self) -> String {
        self.simulation
            .as_ref()
            .map_or_else(String::new, |s| s.message().to_owned())
    }
    pub fn event_revision(&self) -> f64 {
        self.simulation
            .as_ref()
            .map_or(0., |s| s.event_revision() as f64)
    }
    pub fn completed(&self) -> Vec<f64> {
        self.simulation
            .as_ref()
            .map(|s| s.completed().into_iter().map(|id| id as f64).collect())
            .unwrap_or_default()
    }
    pub fn stop_play(&mut self) {
        self.simulation = None;
    }
}

impl SceneEditor {
    fn edit(&mut self) -> WebResult<&mut Editor> {
        if self.simulation.is_some() {
            Err(error("Stop play before changing the authored map"))
        } else {
            Ok(&mut self.editor)
        }
    }
}
