use super::interaction::{Door, EventSource, Events};
use super::*;
use rapier3d::prelude::{
    ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, Ray, RigidBodyBuilder,
    RigidBodyHandle, SharedShape,
};

const PLAYER_HEIGHT: f32 = 1.7;
const FOOT_TO_CENTER: f32 = PLAYER_HEIGHT / 2.;
const WALK_SPEED: f32 = 4.;
const JUMP_SPEED: f32 = 5.4;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// X and Z, in world space. Diagonal speed is normalized.
    pub movement: [f32; 2],
    pub jump: bool,
}

struct Moving {
    id: Id,
    index: usize,
    handle: RigidBodyHandle,
    parent_inverse: Mat4,
    parent: Mat4,
    followers: Vec<(usize, Mat4)>,
    scale: Vector,
    player: bool,
}

/// A parent-first traversal of just the keyed branches. Static descendants share the
/// same animation sample as their parent, including the transforms passed to Rapier.
struct Keyed {
    index: usize,
    ancestor: Option<usize>,
    fixed_parent: Mat4,
    transform: Transform,
    world: Mat4,
    body: Option<(RigidBodyHandle, Vec3)>,
}
fn animated(scene: &Scene, worlds: &BTreeMap<Id, World>) -> Result<Vec<Keyed>> {
    if !scene.nodes.iter().any(|n| n.components.timeline.is_some()) {
        return Ok(Vec::new());
    }
    let mut children: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (index, n) in scene.nodes.iter().enumerate() {
        if worlds[&n.id].visible {
            children
                .entry(n.parent.unwrap_or(0))
                .or_default()
                .push(index);
        }
    }
    let mut keyed = Vec::new();
    let mut stack = vec![(0, None, false)];
    while let Some((parent, ancestor, moving)) = stack.pop() {
        for index in children.remove(&parent).unwrap_or_default() {
            let node = &scene.nodes[index];
            let moving = moving || node.body == Body::Dynamic || node.kind == Kind::Spawn;
            let branch = if ancestor.is_some() || node.components.timeline.is_some() {
                if moving {
                    return Err(format!(
                        "Keep animated transforms separate from moving bodies and player hierarchies (node {})",
                        node.id
                    ));
                }
                let fixed_parent = worlds
                    .get(&parent)
                    .map(|w| w.matrix)
                    .unwrap_or(Mat4::IDENTITY);
                keyed.push(Keyed {
                    index,
                    ancestor,
                    fixed_parent,
                    transform: node.transform,
                    world: worlds[&node.id].matrix,
                    body: None,
                });
                Some(keyed.len() - 1)
            } else {
                None
            };
            stack.push((node.id, branch, moving));
        }
    }
    Ok(keyed)
}
pub(super) fn shape(node: &Node, scale: Vector) -> ColliderBuilder {
    let half = scale * 0.5;
    match node.components.collider.unwrap_or(Collider::Box) {
        Collider::Box => ColliderBuilder::cuboid(half.x, half.y, half.z),
        Collider::Sphere => ColliderBuilder::ball(half.min_element()),
        Collider::Cylinder => ColliderBuilder::cylinder(half.y, half.x.min(half.z)),
        Collider::Capsule => {
            let radius = half.min_element();
            ColliderBuilder::capsule_y(half.y - radius, radius)
        }
    }
}

/// Fixed-step play state. Editing, serializing or dropping it never changes the authored map.
/// Units are metres and seconds. Box colliders use the node's full world-space dimensions.
pub struct Simulation {
    authored: Scene,
    world: PhysicsWorld,
    moving: Vec<Moving>,
    keyed: Vec<Keyed>,
    events: Events,
    player: Option<(RigidBodyHandle, ColliderHandle)>,
    sensors: Vec<(Id, ColliderHandle)>,
    objectives: BTreeSet<Id>,
    tick: u64,
    jump_held: bool,
}

impl Simulation {
    pub const HZ: u32 = 60;
    pub fn new(scene: &Scene) -> Result<Self> {
        let worlds = scene.worlds()?;
        let keyed = animated(scene, &worlds)?;
        if scene.gravity.iter().any(|x| x.abs() > 1e5) {
            return Err("Gravity is outside the play-test range".into());
        }
        let mut world = PhysicsWorld {
            gravity: scene.gravity.into(),
            ..Default::default()
        };
        world.integration_parameters.dt = 1. / Self::HZ as f32;
        if scene.ground {
            world.insert(
                RigidBodyBuilder::fixed(),
                ColliderBuilder::new(SharedShape::halfspace(Vector::Y)),
            );
        }
        let mut sim = Self {
            authored: scene.clone(),
            world,
            moving: Vec::new(),
            keyed,
            events: Events::default(),
            player: None,
            sensors: Vec::new(),
            objectives: BTreeSet::new(),
            tick: 0,
            jump_held: false,
        };
        sim.sample_animation(0)?;
        let keyed: BTreeMap<_, _> = sim
            .keyed
            .iter()
            .enumerate()
            .map(|(row, k)| (k.index, row))
            .collect();
        let nodes: BTreeMap<_, _> = scene
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id, (i, n)))
            .collect();
        let spawn = nodes
            .values()
            .find(|(_, n)| n.kind == Kind::Spawn && worlds[&n.id].visible)
            .map(|(_, n)| n.id);
        if let Some(id) = spawn {
            sim.events.origin = worlds[&id].matrix.w_axis.truncate() + Vector::Y * FOOT_TO_CENTER;
        }
        for (&id, &(index, n)) in &nodes {
            let Some(event) = &n.components.interaction else {
                continue;
            };
            if !worlds[&id].visible {
                continue;
            }
            sim.events.sources.push(EventSource {
                index,
                base: worlds[&id].matrix.w_axis.truncate(),
                animated: keyed.get(&index).copied(),
                inside: false,
            });
            if let Some(target) = event.target {
                let (target_index, _) = nodes[&target];
                if !worlds[&target].visible || keyed.contains_key(&target_index) {
                    return Err("Event targets must be visible and outside a keyed branch".into());
                }
                if matches!(event.action, Action::Toggle | Action::Open) {
                    sim.events.doors.insert(
                        target,
                        Door {
                            index: target_index,
                            matrix: worlds[&target].matrix,
                            visible: true,
                            body: None,
                        },
                    );
                }
            }
        }
        for (&id, &(index, node)) in &nodes {
            let player = Some(id) == spawn;
            let sensor = node.kind == Kind::Objective;
            if !worlds[&id].visible || !(player || sensor || node.body != Body::None) {
                continue;
            }
            let moving = player || node.body == Body::Dynamic;
            let mut ancestor = node.parent;
            while let Some(p) = ancestor {
                let parent = nodes[&p].1;
                if parent.body == Body::Dynamic || Some(p) == spawn {
                    return Err(format!(
                        "Node {id} has a moving parent. Move its collider to a static group or set its body to none."
                    ));
                }
                ancestor = parent.parent;
            }
            let parent = node
                .parent
                .map(|p| worlds[&p].matrix)
                .unwrap_or(Mat4::IDENTITY);
            if moving && !player {
                let scale = Vector::from(Transform::from_matrix(parent)?.scale);
                if (scale.max_element() - scale.min_element()) > 1e-5 * scale.max_element() {
                    return Err(format!(
                        "A dynamic body needs uniform parent scale to rotate freely (node {id})"
                    ));
                }
            }
            let key = keyed.get(&index).copied();
            let transform =
                Transform::from_matrix(key.map_or(worlds[&id].matrix, |i| sim.keyed[i].world))?;
            let position = Vector::from(transform.position);
            let scale = Vector::from(transform.scale);
            if scale.min_element() < 1e-4
                || scale.max_element() > 1e5
                || position.abs().max_element() > 1e6
                || node.velocity.iter().any(|x| x.abs() > 1e5)
            {
                return Err(format!("Node {id} is outside the play-test range"));
            }
            let builder = if moving {
                RigidBodyBuilder::dynamic()
                    .linvel(node.velocity.into())
                    .ccd_enabled(true)
            } else if key.is_some() {
                RigidBodyBuilder::kinematic_position_based()
            } else {
                RigidBodyBuilder::fixed()
            };
            let (handle, collider) = if player {
                sim.world.insert(
                    builder
                        .lock_rotations()
                        .translation(position + Vector::Y * FOOT_TO_CENTER),
                    ColliderBuilder::capsule_y(FOOT_TO_CENTER - 0.35, 0.35).friction(0.0),
                )
            } else {
                sim.world.insert(
                    builder
                        .translation(position)
                        .rotation(transform.quaternion().to_scaled_axis()),
                    shape(node, scale).sensor(sensor),
                )
            };
            if let Some(key) = key {
                sim.keyed[key].body = Some((handle, transform.scale));
            }
            if let Some(door) = sim.events.doors.get_mut(&id) {
                door.body = Some(handle)
            }
            if moving {
                sim.moving.push(Moving {
                    id,
                    index,
                    handle,
                    parent_inverse: parent.inverse(),
                    parent,
                    followers: vec![],
                    scale,
                    player,
                });
            }
            if player {
                sim.player = Some((handle, collider));
            }
            if sensor {
                sim.sensors.push((id, collider));
            }
        }
        // Visible descendants without their own colliders follow their moving parent.
        // Compute a stable relative matrix once. They do not need physics or a scene clone.
        if !sim.moving.is_empty() {
            let mut children: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
            for n in &scene.nodes {
                if let Some(parent) = n.parent
                    && worlds[&n.id].visible
                {
                    children.entry(parent).or_default().push(n.id);
                }
            }
            for m in &mut sim.moving {
                let inverse = worlds[&m.id].matrix.inverse();
                let mut stack = vec![m.id];
                while let Some(id) = stack.pop() {
                    if let Some(ids) = children.remove(&id) {
                        for child in ids {
                            m.followers
                                .push((nodes[&child].0, inverse * worlds[&child].matrix));
                            stack.push(child);
                        }
                    }
                }
            }
        }
        Ok(sim)
    }

    fn sample_animation(&mut self, frame: u64) -> Result<()> {
        for i in 0..self.keyed.len() {
            let (previous, current) = self.keyed.split_at_mut(i);
            let item = &mut current[0];
            let n = &self.authored.nodes[item.index];
            let pose = n
                .components
                .timeline
                .as_ref()
                .map_or(n.transform, |t| t.sample(n.transform, frame, true));
            let parent = item
                .ancestor
                .map_or(item.fixed_parent, |j| previous[j].world);
            item.transform = pose;
            item.world = parent * pose.matrix();
            if !item.world.is_finite() || item.world.determinant() <= 0. {
                return Err(format!(
                    "Animated hierarchy outside play-test limits at node {}",
                    n.id
                ));
            }
            if let Some((handle, scale)) = item.body {
                let local = Transform::from_matrix(item.world)?;
                if scale
                    .iter()
                    .zip(local.scale)
                    .any(|(a, b)| (*a - b).abs() > 1e-4 * a.abs().max(1.))
                    || local.position.iter().any(|x| x.abs() > 1e6)
                {
                    return Err(format!(
                        "Animated body {} changes collider dimensions or moves outside the play-test area",
                        n.id
                    ));
                }
                let body = &mut self.world.bodies[handle];
                body.set_next_kinematic_translation(local.position.into());
                body.set_next_kinematic_rotation(local.quaternion());
            }
        }
        Ok(())
    }

    fn collect(&mut self) {
        if let Some((_, player)) = self.player {
            for &(id, handle) in &self.sensors {
                if self.world.intersection_pair(player, handle) == Some(true) {
                    self.objectives.insert(id);
                }
            }
        }
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn completed(&self) -> Vec<Id> {
        self.objectives.iter().copied().collect()
    }
    pub fn player_id(&self) -> Option<Id> {
        self.moving.iter().find(|m| m.player).map(|m| m.id)
    }
    pub fn grounded(&self) -> bool {
        let Some((handle, _)) = self.player else {
            return false;
        };
        let ray = Ray::new(self.world.bodies[handle].translation(), Vector::NEG_Y);
        if self.tick == 0 {
            // The broad phase is empty before tick one. Calling detect_collisions here
            // consumes newly inserted bodies before PhysicsPipeline can activate them.
            return self.world.colliders.iter().any(|(_, c)| {
                c.parent() != Some(handle)
                    && !c.is_sensor()
                    && c.shape()
                        .cast_ray_and_get_normal(c.position(), &ray, FOOT_TO_CENTER + 0.035, true)
                        .is_some_and(|hit| hit.normal.y > 0.6)
            });
        }
        let filter = QueryFilter::default()
            .exclude_rigid_body(handle)
            .exclude_sensors();
        self.world
            .cast_ray_and_get_normal(&ray, FOOT_TO_CENTER + 0.035, true, filter)
            .is_some_and(|(_, hit)| hit.normal.y > 0.6)
    }
    pub fn step(&mut self, input: Input) -> Result<()> {
        self.step_action(input, false)
    }
    pub fn step_action(&mut self, input: Input, interact: bool) -> Result<()> {
        let [x, z] = input.movement;
        if !x.is_finite() || !z.is_finite() {
            return Err("Movement must be finite".into());
        }
        self.sample_animation(self.tick + 1)?;
        if let Some((handle, _)) = self.player {
            let jump = input.jump && !self.jump_held && self.grounded();
            let walk = Vector::new(x.clamp(-1., 1.), 0., z.clamp(-1., 1.)).clamp_length_max(1.)
                * WALK_SPEED;
            let player = &mut self.world.bodies[handle];
            let y = if jump { JUMP_SPEED } else { player.linvel().y };
            player.set_linvel(Vector::new(walk.x, y, walk.z), true);
        }
        self.jump_held = input.jump;
        self.world.step();
        self.tick += 1;
        for moving in &self.moving {
            let b = &self.world.bodies[moving.handle];
            if !b.translation().is_finite() || !b.linvel().is_finite() || !b.rotation().is_finite()
            {
                return Err(format!(
                    "Simulation diverged for node {} at tick {}",
                    moving.id, self.tick
                ));
            }
        }
        self.collect();
        self.evaluate(interact);
        Ok(())
    }
    fn evaluate(&mut self, pressed: bool) {
        let Some((handle, _)) = self.player else {
            return;
        };
        let position = self.world.bodies[handle].translation() - Vector::Y * FOOT_TO_CENTER;
        let mut closest = f32::INFINITY;
        let mut closest_index = None;
        let mut nearby = Vec::new();
        self.events.prompt = None;
        for source in &mut self.events.sources {
            let node = &self.authored.nodes[source.index];
            let rule = node.components.interaction.as_ref().unwrap();
            let at = source
                .animated
                .map_or(source.base, |i| self.keyed[i].world.w_axis.truncate());
            let distance = at.distance_squared(position);
            let inside = distance <= rule.radius * rule.radius;
            if inside && rule.when == When::Use && distance < closest {
                self.events.prompt = Some(node.id);
                closest = distance;
                closest_index = Some(source.index);
            }
            if inside && !source.inside && rule.when == When::Nearby {
                nearby.push(source.index)
            }
            source.inside = inside;
        }
        if pressed && let Some(index) = closest_index {
            nearby.push(index)
        }
        for index in nearby {
            let rule = self.authored.nodes[index]
                .components
                .interaction
                .as_ref()
                .unwrap();
            match rule.action {
                Action::Message => {}
                Action::Respawn => {
                    let actor = &mut self.world.bodies[handle];
                    actor.set_translation(self.events.origin, true);
                    actor.set_linvel(Vector::ZERO, true);
                }
                Action::Complete => {
                    self.objectives.insert(rule.target.unwrap());
                }
                Action::Open | Action::Toggle => {
                    let door = self.events.doors.get_mut(&rule.target.unwrap()).unwrap();
                    door.visible = rule.action == Action::Toggle && !door.visible;
                    if let Some(body) = door.body {
                        self.world.bodies[body].set_enabled(door.visible)
                    }
                }
            }
            self.events.revision += 1;
            self.events.message.clone_from(&rule.message);
        }
    }
    pub fn prompt(&self) -> Option<Id> {
        self.events.prompt
    }
    pub fn message(&self) -> &str {
        &self.events.message
    }
    pub fn event_revision(&self) -> u64 {
        self.events.revision
    }
    /// Simulated poses are returned in the same parent-local coordinate system as the map.
    pub fn snapshot(&self) -> Result<Scene> {
        let mut scene = self.authored.clone();
        for door in self.events.doors.values() {
            scene.nodes[door.index].visible = door.visible;
        }
        for item in &self.keyed {
            scene.nodes[item.index].transform = item.transform;
        }
        for moving in &self.moving {
            let body = &self.world.bodies[moving.handle];
            let node = &mut scene.nodes[moving.index];
            node.velocity = body.linvel().to_array();
            node.transform = self.local_pose(moving)?;
        }
        scene.validate()?;
        Ok(scene)
    }

    fn local_pose(&self, m: &Moving) -> Result<Transform> {
        let body = &self.world.bodies[m.handle];
        if m.player {
            let mut pose = self.authored.nodes[m.index].transform;
            pose.position = m
                .parent_inverse
                .transform_point3(body.translation() - Vector::Y * FOOT_TO_CENTER)
                .to_array();
            Ok(pose)
        } else {
            let world = Mat4::from_scale_rotation_translation(
                m.scale,
                *body.rotation(),
                body.translation(),
            );
            Transform::from_matrix(m.parent_inverse * world)
        }
    }
    /// Packed positions for just the moving branches. Stable names and hierarchies stay in the map.
    pub fn render_delta(&self) -> Result<Vec<f32>> {
        let mut rows = Vec::with_capacity((self.moving.len() + self.keyed.len()) * Scene::STRIDE);
        for item in &self.keyed {
            pack(&mut rows, item.index, item.transform, item.world, true);
        }
        for door in self.events.doors.values() {
            pack(
                &mut rows,
                door.index,
                self.authored.nodes[door.index].transform,
                door.matrix,
                door.visible,
            )
        }
        for moving in &self.moving {
            let transform = self.local_pose(moving)?;
            let world = moving.parent * transform.matrix();
            pack(&mut rows, moving.index, transform, world, true);
            for &(index, relative) in &moving.followers {
                pack(
                    &mut rows,
                    index,
                    self.authored.nodes[index].transform,
                    world * relative,
                    true,
                );
            }
        }
        Ok(rows)
    }
}

fn pack(out: &mut Vec<f32>, index: usize, t: Transform, world: Mat4, visible: bool) {
    out.extend([index as f32, if visible { 1. } else { 0. }]);
    out.extend(t.position);
    out.extend(t.quaternion().to_array());
    out.extend(t.scale);
    out.extend(world.to_cols_array());
}
impl Scene {
    /// Each row contains scene index, visibility, local translation, XYZW quaternion, local
    /// scale and the column-major world matrix. The stable 53-bit ID is read from the scene.
    pub const STRIDE: usize = 28;
    pub fn render_layout(&self) -> Result<Vec<f32>> {
        let worlds = self.worlds()?;
        let mut rows = Vec::with_capacity(self.nodes.len() * Self::STRIDE);
        for (index, node) in self.nodes.iter().enumerate() {
            let world = worlds[&node.id];
            pack(
                &mut rows,
                index,
                node.transform,
                world.matrix,
                world.visible,
            );
        }
        Ok(rows)
    }
}
