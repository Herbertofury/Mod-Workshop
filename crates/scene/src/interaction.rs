//! Validated, one-step event links. Graph actions have no script or network access.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum When {
    Nearby,
    Use,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Message,
    Respawn,
    Open,
    Toggle,
    Complete,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    pub when: When,
    pub action: Action,
    pub target: Option<Id>,
    pub radius: f32,
    pub message: String,
}
impl Scene {
    pub(crate) fn validate_links(&self) -> Result<()> {
        if !self
            .nodes
            .iter()
            .any(|n| n.components.interaction.is_some())
        {
            return Ok(());
        }
        let index: BTreeMap<_, _> = self.nodes.iter().map(|n| (n.id, n)).collect();
        let parents: BTreeSet<_> = self.nodes.iter().filter_map(|n| n.parent).collect();
        for n in &self.nodes {
            let Some(signal) = &n.components.interaction else {
                continue;
            };
            if !(0.25..=64.).contains(&signal.radius)
                || signal.message.len() > 512
                || signal.message.chars().any(char::is_control)
            {
                return Err("Choose a valid event radius and a short, single-line message".into());
            }
            if n.kind == Kind::Spawn || n.body == Body::Dynamic {
                return Err("Attach interactions to a fixed, keyed or decorative object".into());
            }
            let target = signal.target.and_then(|id| index.get(&id).copied());
            let valid = match signal.action {
                Action::Message => signal.target.is_none() && !signal.message.trim().is_empty(),
                Action::Respawn => signal.target.is_none(),
                Action::Complete => target.is_some_and(|t| t.kind == Kind::Objective),
                Action::Open | Action::Toggle => target.is_some_and(|t| {
                    matches!(
                        t.kind,
                        Kind::Box | Kind::Asset | Kind::Terrain | Kind::Light
                    ) && t.body != Body::Dynamic
                        && t.components.timeline.is_none()
                        && !parents.contains(&t.id)
                }),
            };
            if !valid || target.is_some_and(|t| t.id == n.id || t.components.interaction.is_some())
            {
                return Err(format!(
                    "Interaction on {} needs a compatible, non-scripted target or message",
                    n.id
                ));
            }
        }
        Ok(())
    }
}

pub(crate) struct EventSource {
    pub index: usize,
    pub base: Vector,
    pub animated: Option<usize>,
    pub inside: bool,
}
pub(crate) struct Door {
    pub index: usize,
    pub matrix: Mat4,
    pub visible: bool,
    pub body: Option<rapier3d::prelude::RigidBodyHandle>,
}
#[derive(Default)]
pub(crate) struct Events {
    pub sources: Vec<EventSource>,
    pub doors: BTreeMap<Id, Door>,
    pub origin: Vector,
    pub prompt: Option<Id>,
    pub message: String,
    pub revision: u64,
}
