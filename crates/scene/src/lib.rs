//! Portable, serializable maps and reversible editing operations for native and browser games.
#![forbid(unsafe_code)]

mod animation;
mod arrange;
mod edit;
mod harbor;
#[cfg(not(target_arch = "wasm32"))]
pub mod host;
mod interaction;
mod navigation;
mod placement;
mod play;
mod terrain;
#[cfg(target_arch = "wasm32")]
mod web;

pub use animation::*;
pub use arrange::{Arrangement, Axis};
pub use edit::{Command, Editor};
pub use interaction::{Action, Interaction, When};
pub use navigation::{NavTile, Navigation};
pub use placement::{Layout, Placement, SurfaceHit};
pub use play::{Input, Simulation};
use rapier3d::glamx::{EulerRot, Mat4, Quat, Vec3 as Vector};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub use terrain::{Grid, Pattern};

pub type Vec3 = [f32; 3];
pub type Id = u64;
pub type Result<T> = std::result::Result<T, String>;
const MAX_ID: Id = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Transform {
    /// Local translation, in metres. Right-handed Y-up coordinates.
    pub position: Vec3,
    /// XYZ Euler angles in degrees.
    pub rotation: Vec3,
    pub scale: Vec3,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.; 3],
            rotation: [0.; 3],
            scale: [1.; 3],
        }
    }
}
impl Transform {
    pub fn at(position: Vec3) -> Self {
        Self {
            position,
            ..Default::default()
        }
    }
    pub fn snapped(mut self, step: f32) -> Result<Self> {
        if !step.is_finite() || step <= 0.0 {
            return Err("Grid spacing must be positive".into());
        }
        self.position = self.position.map(|x| (x / step).round() * step);
        self.validate()?;
        Ok(self)
    }
    fn validate(&self) -> Result<()> {
        if self
            .position
            .iter()
            .chain(self.scale.iter())
            .chain(self.rotation.iter())
            .any(|x| !x.is_finite())
            || self.scale.iter().any(|&x| x <= 0.)
        {
            return Err("Transform must use finite values and positive scale".into());
        }
        Ok(())
    }
    fn quaternion(&self) -> Quat {
        let [x, y, z] = self.rotation.map(f32::to_radians);
        Quat::from_euler(EulerRot::XYZ, x, y, z)
    }
    fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            self.scale.into(),
            self.quaternion(),
            self.position.into(),
        )
    }
    fn from_matrix(matrix: Mat4) -> Result<Self> {
        if !matrix.is_finite() || !matrix.determinant().is_finite() || matrix.determinant() <= 0. {
            return Err("Transform hierarchy is singular or outside floating-point limits".into());
        }
        let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
        let (x, y, z) = rotation.normalize().to_euler(EulerRot::XYZ);
        let t = Self {
            position: translation.to_array(),
            rotation: [x, y, z].map(f32::to_degrees),
            scale: scale.to_array(),
        };
        t.validate()?;
        let check = t.matrix();
        if matrix
            .to_cols_array()
            .iter()
            .zip(check.to_cols_array())
            .any(|(a, b)| (*a - b).abs() > 1e-4 * a.abs().max(1.0))
        {
            return Err(
                "This hierarchy produces shear, which a single rotation and scale cannot represent"
                    .into(),
            );
        }
        Ok(t)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Asset,
    Group,
    Light,
    Spawn,
    Objective,
    Npc,
    Enemy,
    Box,
    Camera,
    Terrain,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Body {
    #[default]
    None,
    Fixed,
    Dynamic,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    pub parent: Option<Id>,
    pub transform: Transform,
    pub visible: bool,
    pub locked: bool,
    pub asset_id: Option<String>,
    pub sha256: Option<String>,
    pub body: Body,
    pub velocity: Vec3,
    pub color: [u8; 4],
    #[serde(default, skip_serializing_if = "Components::is_empty")]
    pub components: Components,
}
impl Node {
    pub fn new(id: Id, kind: Kind, name: impl Into<String>, position: Vec3) -> Self {
        let mut transform = Transform::at(position);
        let body = match kind {
            Kind::Box => Body::Dynamic,
            Kind::Asset => Body::Fixed,
            Kind::Terrain => {
                transform.scale = [24., 0.2, 24.];
                Body::Fixed
            }
            _ => Body::None,
        };
        let color = match kind {
            Kind::Light => [255, 207, 105, 255],
            Kind::Spawn => [86, 209, 171, 255],
            Kind::Objective => [255, 160, 77, 255],
            Kind::Npc => [27, 153, 149, 255],
            Kind::Enemy => [196, 71, 72, 255],
            Kind::Terrain => [94, 119, 108, 255],
            _ => [156, 179, 199, 255],
        };
        Self {
            id,
            name: name.into(),
            parent: None,
            kind,
            transform,
            visible: true,
            locked: false,
            asset_id: None,
            sha256: None,
            body,
            velocity: [0.; 3],
            color,
            components: Components {
                interaction: match kind {
                    Kind::Npc => Some(Interaction {
                        when: When::Use,
                        action: Action::Message,
                        target: None,
                        radius: 2.,
                        message: "Welcome to the harbor.".into(),
                    }),
                    Kind::Enemy => Some(Interaction {
                        when: When::Nearby,
                        action: Action::Respawn,
                        target: None,
                        radius: 0.8,
                        message: "Back to the starting point.".into(),
                    }),
                    _ => None,
                },
                ..Default::default()
            },
        }
    }
    fn validate(&self) -> Result<()> {
        valid_name(&self.name)?;
        self.components.validate(self)?;
        if self.id == 0 || self.id >= MAX_ID {
            return Err("Node IDs must be nonzero browser-safe integers".into());
        }
        self.transform.validate()?;
        if self.velocity.iter().any(|x| !x.is_finite()) {
            return Err("Velocity must be finite".into());
        }
        if self.kind == Kind::Asset {
            let digest = |s: &str| {
                s.len() == 64
                    && s.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            };
            if !self.asset_id.as_deref().is_some_and(digest)
                || !self.sha256.as_deref().is_some_and(digest)
            {
                return Err(format!(
                    "Asset node {} needs a library ID and pinned SHA-256",
                    self.id
                ));
            }
        } else if self.asset_id.is_some() || self.sha256.is_some() {
            return Err("Only asset nodes accept asset bindings".into());
        }
        if self.body != Body::None && !matches!(self.kind, Kind::Asset | Kind::Box | Kind::Terrain)
        {
            return Err("Only a box, terrain or asset can own a rigid body".into());
        }
        Ok(())
    }
}
fn valid_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().any(|c| c.is_control()) {
        Err("A readable name is required".into())
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Studio,
    Harbor,
}

/// Only the authored world is portable. Local file paths, credentials, selection and undo
/// stacks are deliberately outside this type.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub schema: u32,
    pub name: String,
    pub nodes: Vec<Node>,
    pub next_id: Id,
    pub gravity: Vec3,
    pub ground: bool,
    #[serde(default)]
    pub theme: Theme,
}

#[derive(Clone, Copy)]
struct World {
    matrix: Mat4,
    visible: bool,
    locked: bool,
}
impl Default for World {
    fn default() -> Self {
        Self {
            matrix: Mat4::IDENTITY,
            visible: true,
            locked: false,
        }
    }
}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema: 1,
            name: name.into(),
            nodes: Vec::new(),
            next_id: 1,
            gravity: [0., -9.81, 0.],
            ground: true,
            theme: Theme::Studio,
        }
    }
    pub fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn asset_ids(&self) -> Vec<String> {
        self.nodes
            .iter()
            .filter_map(|n| n.asset_id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn validate(&self) -> Result<()> {
        self.worlds().map(|_| ())
    }

    /// Resolve a forest in linear traversal order, without recursive calls on imported documents.
    fn worlds(&self) -> Result<BTreeMap<Id, World>> {
        if self.schema != 1 {
            return Err(format!("Unsupported scene schema {}", self.schema));
        }
        valid_name(&self.name)?;
        if self.next_id == 0 || self.next_id > MAX_ID || self.gravity.iter().any(|x| !x.is_finite())
        {
            return Err("Invalid scene counter or gravity".into());
        }
        let mut ids = BTreeSet::new();
        let mut children: BTreeMap<Id, Vec<&Node>> = BTreeMap::new();
        let mut pins = BTreeMap::new();
        for node in &self.nodes {
            node.validate()?;
            if node.id >= self.next_id || !ids.insert(node.id) {
                return Err(format!("Invalid or duplicate ID {}", node.id));
            }
            if node.parent == Some(0) {
                return Err("Zero is reserved for the root".into());
            }
            if let (Some(id), Some(hash)) = (&node.asset_id, &node.sha256)
                && pins.insert(id, hash).is_some_and(|prior| prior != hash)
            {
                return Err("One asset ID is pinned to two different hashes".into());
            }
            children
                .entry(node.parent.unwrap_or(0))
                .or_default()
                .push(node);
        }
        self.validate_links()?;
        let mut resolved = BTreeMap::new();
        let mut stack = vec![(0, World::default())];
        while let Some((id, parent)) = stack.pop() {
            if let Some(nodes) = children.remove(&id) {
                for node in nodes {
                    let matrix = parent.matrix * node.transform.matrix();
                    if !matrix.is_finite()
                        || !matrix.determinant().is_finite()
                        || matrix.determinant() <= 0.
                    {
                        return Err(format!("Node {} has an invalid world transform", node.id));
                    }
                    let world = World {
                        matrix,
                        visible: node.visible && parent.visible,
                        locked: node.locked || parent.locked,
                    };
                    resolved.insert(node.id, world);
                    stack.push((node.id, world));
                }
            }
        }
        if !children.is_empty() {
            return Err("Hierarchy contains a cycle or a missing parent".into());
        }
        Ok(resolved)
    }
    pub fn world_transform(&self, id: Id) -> Result<Transform> {
        if self.node(id).is_some_and(|n| n.parent.is_none()) {
            let n = self.node(id).unwrap();
            n.validate()?;
            return Ok(n.transform);
        }
        let positions = self.worlds()?;
        Transform::from_matrix(positions.get(&id).ok_or("Unknown node")?.matrix)
    }
    pub fn world_matrix(&self, id: Id) -> Result<[f32; 16]> {
        Ok(self
            .worlds()?
            .get(&id)
            .ok_or("Unknown node")?
            .matrix
            .to_cols_array())
    }
    /// Project all visible nodes in one pass for a top-down X/Z renderer.
    pub fn overhead(&self) -> Result<Vec<(Id, [f32; 2])>> {
        Ok(self
            .worlds()?
            .into_iter()
            .filter(|(_, w)| w.visible)
            .map(|(id, w)| {
                let p = w.matrix.transform_point3(Vector::ZERO);
                (id, [p.x, p.z])
            })
            .collect())
    }
    pub fn to_json(&self) -> Result<String> {
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn from_json(raw: &str) -> Result<Self> {
        let scene: Self = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        scene.validate()?;
        Ok(scene)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native_numbers;
