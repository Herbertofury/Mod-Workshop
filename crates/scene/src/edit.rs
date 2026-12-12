use super::*;

/// Stable JSON commands shared by native callers and WASM. An edit batch becomes one undo unit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Add {
        kind: Kind,
        name: String,
        position: Vec3,
    },
    Place {
        name: String,
        asset_id: String,
        sha256: String,
        position: Vec3,
    },
    PlaceAt {
        name: String,
        asset_id: String,
        sha256: String,
        placement: Placement,
    },
    Relocate {
        id: Id,
        xz: [f32; 2],
        grid: f32,
        surface: bool,
    },
    Group {
        ids: Vec<Id>,
        name: String,
    },
    Ungroup {
        id: Id,
    },
    Arrange {
        ids: Vec<Id>,
        axis: Axis,
        operation: Arrangement,
    },
    Transform {
        id: Id,
        transform: Transform,
    },
    Reparent {
        id: Id,
        parent: Option<Id>,
        keep_world: bool,
    },
    Remove {
        id: Id,
    },
    Duplicate {
        id: Id,
        offset: Vec3,
    },
    Rename {
        id: Id,
        name: String,
    },
    Visibility {
        id: Id,
        visible: bool,
    },
    Lock {
        id: Id,
        locked: bool,
    },
    Body {
        id: Id,
        body: Body,
    },
    Velocity {
        id: Id,
        velocity: Vec3,
    },
    Color {
        id: Id,
        color: [u8; 4],
    },
    Configure {
        id: Id,
        components: Components,
    },
    Environment {
        gravity: Vec3,
        ground: bool,
    },
    Instantiate {
        prefab: Scene,
        offset: Vec3,
    },
    Generate {
        grid: Grid,
    },
    Patrol {
        id: Id,
        start: Id,
        goal: Id,
        speed: f32,
        step_height: f32,
    },
    Sculpt {
        id: Id,
        radius: f32,
        delta: f32,
        flatten: bool,
    },
}

impl Command {
    #[cfg(target_arch = "wasm32")]
    pub fn batch(raw: &str) -> Result<Vec<Command>> {
        if raw.trim_start().starts_with('[') {
            serde_json::from_str(raw).map_err(|e| e.to_string())
        } else {
            serde_json::from_str(raw)
                .map(|command| vec![command])
                .map_err(|e| e.to_string())
        }
    }
}

pub(super) fn descendants(scene: &Scene, root: Id) -> BTreeSet<Id> {
    let mut children: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for n in &scene.nodes {
        if let Some(parent) = n.parent {
            children.entry(parent).or_default().push(n.id);
        }
    }
    let mut ids = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if ids.insert(id)
            && let Some(nodes) = children.remove(&id)
        {
            stack.extend(nodes);
        }
    }
    ids
}

/// Keep absolute transform keys in the same coordinate frame as the node.
pub(super) fn convert_keys(node: &mut Node, matrix: Mat4) -> Result<()> {
    if let Some(track) = &mut node.components.timeline {
        for key in &mut track.keys {
            key.transform = Transform::from_matrix(matrix * key.transform.matrix())?;
        }
    }
    Ok(())
}
impl Scene {
    pub fn prefab(&self, root: Id) -> Result<Self> {
        let worlds = self.worlds()?;
        let name = self.node(root).ok_or("Unknown prefab root")?.name.clone();
        let ids = descendants(self, root);
        let mut result = Self::new(name);
        result.next_id = self.next_id;
        for node in self.nodes.iter().filter(|n| ids.contains(&n.id)) {
            let mut item = node.clone();
            if item.id == root {
                item.parent = None;
                item.transform = Transform::from_matrix(worlds[&root].matrix)?;
                if let Some(parent) = node.parent {
                    convert_keys(&mut item, worlds[&parent].matrix)?;
                }
            }
            result.nodes.push(item);
        }
        result.validate()?;
        Ok(result)
    }
    fn instantiate(&mut self, prefab: Scene, offset: Vec3) -> Result<()> {
        prefab.validate()?;
        if prefab.nodes.is_empty() {
            return Err("Select a nonempty prefab".into());
        }
        let mut remap = BTreeMap::new();
        for n in &prefab.nodes {
            remap.insert(n.id, self.take_id()?);
        }
        for mut node in prefab.nodes {
            node.id = remap[&node.id];
            if let Some(signal) = &mut node.components.interaction
                && let Some(target) = signal.target
            {
                signal.target = Some(remap[&target]);
            }
            if let Some(parent) = node.parent {
                node.parent = Some(remap[&parent]);
            } else {
                node.transform.position =
                    (Vector::from(node.transform.position) + Vector::from(offset)).to_array();
                if let Some(track) = &mut node.components.timeline {
                    for key in &mut track.keys {
                        key.transform.position = (Vector::from(key.transform.position)
                            + Vector::from(offset))
                        .to_array();
                    }
                }
            }
            self.nodes.push(node);
        }
        Ok(())
    }
    pub(super) fn take_id(&mut self) -> Result<Id> {
        if self.next_id >= MAX_ID {
            return Err("Scene ID space exhausted".into());
        }
        let id = self.next_id;
        self.next_id += 1;
        Ok(id)
    }
    fn edit(&mut self, command: Command) -> Result<()> {
        use Command::*;
        match command {
            Add {
                kind,
                name,
                position,
            } => {
                if kind == Kind::Asset {
                    return Err("Use place with a verified asset ID and hash".into());
                }
                let id = self.take_id()?;
                self.nodes.push(Node::new(id, kind, name, position));
            }
            Place {
                name,
                asset_id,
                sha256,
                position,
            } => {
                let id = self.take_id()?;
                let mut node = Node::new(id, Kind::Asset, name, position);
                node.asset_id = Some(asset_id);
                node.sha256 = Some(sha256);
                self.nodes.push(node);
            }
            PlaceAt {
                name,
                asset_id,
                sha256,
                placement,
            } => {
                let transform = self.placement_transform(placement)?;
                let id = self.take_id()?;
                let mut node = Node::new(id, Kind::Asset, name, transform.position);
                node.asset_id = Some(asset_id);
                node.sha256 = Some(sha256);
                node.transform = transform;
                node.parent = placement.parent;
                node.body = placement.body;
                self.nodes.push(node);
            }
            Group { ids, name } => self.group_selection(&ids, name)?,
            Arrange {
                ids,
                axis,
                operation,
            } => self.arrange_selection(&ids, axis, operation)?,
            Instantiate { prefab, offset } => self.instantiate(prefab, offset)?,
            Generate { grid } => self.instantiate(grid.generate()?, [0.; 3])?,
            Environment { gravity, ground } => {
                self.gravity = gravity;
                self.ground = ground;
            }
            action => {
                let id = match &action {
                    Transform { id, .. }
                    | Relocate { id, .. }
                    | Ungroup { id }
                    | Reparent { id, .. }
                    | Remove { id }
                    | Duplicate { id, .. }
                    | Rename { id, .. }
                    | Visibility { id, .. }
                    | Lock { id, .. }
                    | Body { id, .. }
                    | Velocity { id, .. }
                    | Configure { id, .. }
                    | Sculpt { id, .. }
                    | Patrol { id, .. }
                    | Color { id, .. } => *id,
                    _ => unreachable!(),
                };
                let worlds = self.worlds()?;
                let world = worlds.get(&id).ok_or("Node not found")?;
                let index = self.nodes.iter().position(|n| n.id == id).unwrap();
                let parent = self.nodes[index].parent;
                let unlocking = matches!(action, Lock { locked: false, .. });
                if world.locked && (!unlocking || parent.is_some_and(|p| worlds[&p].locked)) {
                    return Err("Unlock this node and any locked ancestors before editing".into());
                }
                match action {
                    Transform { transform, .. } => self.nodes[index].transform = transform,
                    Ungroup { id } => self.ungroup_in(id, &worlds, index)?,
                    Relocate {
                        xz, grid, surface, ..
                    } => self.relocate_in(&worlds, index, xz, grid, surface)?,
                    Rename { name, .. } => self.nodes[index].name = name,
                    Visibility { visible, .. } => self.nodes[index].visible = visible,
                    Lock { locked, .. } => self.nodes[index].locked = locked,
                    Body { body, .. } => self.nodes[index].body = body,
                    Velocity { velocity, .. } => self.nodes[index].velocity = velocity,
                    Color { color, .. } => self.nodes[index].color = color,
                    Configure { components, .. } => self.nodes[index].components = components,
                    Patrol {
                        id,
                        start,
                        goal,
                        speed,
                        step_height,
                    } => self.patrol(id, start, goal, speed, step_height)?,
                    Sculpt {
                        id,
                        radius,
                        delta,
                        flatten,
                    } => self.sculpt(id, radius, delta, flatten)?,
                    Remove { .. } => {
                        let remove = descendants(self, id);
                        if remove.iter().any(|id| worlds[id].locked) {
                            return Err("This subtree includes a locked node".into());
                        }
                        self.nodes.retain(|n| !remove.contains(&n.id));
                    }
                    Reparent {
                        parent, keep_world, ..
                    } => {
                        let parent_world = if let Some(p) = parent {
                            if descendants(self, id).contains(&p) {
                                return Err("A node cannot parent itself or an ancestor".into());
                            }
                            let target = worlds.get(&p).ok_or("Parent not found")?;
                            if target.locked {
                                return Err("Target parent is locked".into());
                            }
                            target.matrix
                        } else {
                            Mat4::IDENTITY
                        };
                        if keep_world {
                            self.nodes[index].transform = super::Transform::from_matrix(
                                parent_world.inverse() * world.matrix,
                            )?;
                            let old_parent = self.nodes[index]
                                .parent
                                .map(|p| worlds[&p].matrix)
                                .unwrap_or(Mat4::IDENTITY);
                            convert_keys(
                                &mut self.nodes[index],
                                parent_world.inverse() * old_parent,
                            )?;
                        }
                        self.nodes[index].parent = parent;
                    }
                    Duplicate { offset, .. } => {
                        let mut prefab = self.prefab(id)?;
                        let root = prefab.nodes.iter_mut().find(|n| n.id == id).unwrap();
                        root.name.push_str(" copy");
                        // Keep the source's parent while applying the offset in parent space.
                        root.transform = self.nodes[index].transform;
                        root.components = self.nodes[index].components.clone();
                        let old_len = self.nodes.len();
                        self.instantiate(prefab, offset)?;
                        let root = self.nodes[old_len..]
                            .iter_mut()
                            .find(|n| n.parent.is_none())
                            .unwrap();
                        root.parent = parent;
                    }
                    _ => unreachable!(),
                }
            }
        }
        self.validate()
    }
}

/// Store only the nodes changed by a transaction. Unaffected nodes keep their order.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Side {
    nodes: Vec<(usize, Node)>,
    gravity: Vec3,
    ground: bool,
}
impl Side {
    fn between(this: &Scene, other: &Scene) -> Self {
        let other: BTreeMap<_, _> = other.nodes.iter().map(|n| (n.id, n)).collect();
        let nodes = this
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| other.get(&n.id).copied() != Some(*n))
            .map(|(i, n)| (i, n.clone()))
            .collect();
        Self {
            nodes,
            gravity: this.gravity,
            ground: this.ground,
        }
    }
    fn restore(&self, scene: &Scene, replaced: &Side) -> Result<Scene> {
        if replaced.gravity != scene.gravity
            || replaced.ground != scene.ground
            || replaced
                .nodes
                .iter()
                .any(|(idx, n)| scene.nodes.get(*idx) != Some(n))
        {
            return Err("History does not match the active scene".into());
        }
        let remove: BTreeSet<_> = replaced.nodes.iter().map(|(_, n)| n.id).collect();
        let mut out = scene.clone();
        out.nodes.retain(|n| !remove.contains(&n.id));
        for (i, n) in &self.nodes {
            if *i > out.nodes.len() {
                return Err("Invalid history position".into());
            }
            out.nodes.insert(*i, n.clone());
        }
        out.gravity = self.gravity;
        out.ground = self.ground;
        out.validate()?;
        Ok(out)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    before: Side,
    after: Side,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    schema: u32,
    undo: Vec<Change>,
    redo: Vec<Change>,
}

#[derive(Debug, Clone)]
pub struct Editor {
    scene: Scene,
    history: History,
}

impl Editor {
    pub fn new(scene: Scene) -> Result<Self> {
        scene.validate()?;
        Ok(Self {
            scene,
            history: History {
                schema: 1,
                undo: vec![],
                redo: vec![],
            },
        })
    }
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }
    pub fn apply(&mut self, command: Command) -> Result<()> {
        self.apply_many([command])
    }
    pub fn apply_many(&mut self, commands: impl IntoIterator<Item = Command>) -> Result<()> {
        let mut next = self.scene.clone();
        for command in commands {
            next.edit(command)?;
        }
        if next == self.scene {
            return Ok(());
        }
        self.history.undo.push(Change {
            before: Side::between(&self.scene, &next),
            after: Side::between(&next, &self.scene),
        });
        self.history.redo.clear();
        self.scene = next;
        Ok(())
    }
    pub fn undo(&mut self) -> bool {
        let Some(last) = self.history.undo.last() else {
            return false;
        };
        let Ok(previous) = last.before.restore(&self.scene, &last.after) else {
            return false;
        };
        self.scene = previous;
        self.history.redo.push(self.history.undo.pop().unwrap());
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(last) = self.history.redo.last() else {
            return false;
        };
        let Ok(next) = last.after.restore(&self.scene, &last.before) else {
            return false;
        };
        self.scene = next;
        self.history.undo.push(self.history.redo.pop().unwrap());
        true
    }
    pub fn history_json(&self) -> Result<String> {
        serde_json::to_string(&self.history).map_err(|e| e.to_string())
    }
    pub fn resume(scene: Scene, history: &str) -> Result<Self> {
        let mut editor = Self::new(scene)?;
        let data: History = serde_json::from_str(history).map_err(|e| e.to_string())?;
        if data.schema != 1 {
            return Err("Unsupported undo history format".into());
        }
        // Both stacks are checked before the first operation. Further entries are checked
        // against their exact preimage at use and can never inject an invalid document.
        if let Some(last) = data.undo.last() {
            last.before.restore(&editor.scene, &last.after)?;
        }
        if let Some(last) = data.redo.last() {
            last.after.restore(&editor.scene, &last.before)?;
        }
        editor.history = data;
        Ok(editor)
    }
    pub fn add(&mut self, kind: Kind, name: &str, position: Vec3) -> Result<Id> {
        let id = self.scene.next_id;
        self.apply(Command::Add {
            kind,
            name: name.into(),
            position,
        })?;
        Ok(id)
    }
    pub fn place(
        &mut self,
        name: &str,
        asset_id: &str,
        sha256: &str,
        position: Vec3,
    ) -> Result<Id> {
        let id = self.scene.next_id;
        self.apply(Command::Place {
            name: name.into(),
            asset_id: asset_id.into(),
            sha256: sha256.into(),
            position,
        })?;
        Ok(id)
    }
    pub fn transform(&mut self, id: Id, transform: Transform) -> Result<()> {
        self.apply(Command::Transform { id, transform })
    }
    pub fn remove(&mut self, id: Id) -> Result<()> {
        self.apply(Command::Remove { id })
    }
    pub fn move_world(&mut self, id: Id, position: Vec3, spacing: f32) -> Result<()> {
        let node = self.scene.node(id).ok_or("Unknown node")?;
        let mut transform = node.transform;
        let position = if spacing == 0. {
            position
        } else {
            Transform::at(position).snapped(spacing)?.position
        };
        transform.position = if let Some(parent) = node.parent {
            self.scene.worlds()?[&parent]
                .matrix
                .inverse()
                .transform_point3(position.into())
                .to_array()
        } else {
            position
        };
        self.transform(id, transform)
    }
    pub fn set_body(&mut self, id: Id, body: Body) -> Result<()> {
        self.apply(Command::Body { id, body })
    }
    pub fn reparent(&mut self, id: Id, parent: Option<Id>, keep_world: bool) -> Result<()> {
        self.apply(Command::Reparent {
            id,
            parent,
            keep_world,
        })
    }
    pub fn duplicate(&mut self, id: Id, offset: Vec3) -> Result<Id> {
        let ids = descendants(&self.scene, id);
        let index = self
            .scene
            .nodes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .position(|n| n.id == id)
            .ok_or("Unknown node")?;
        let new_id = self
            .scene
            .next_id
            .checked_add(index as u64)
            .ok_or("ID overflow")?;
        self.apply(Command::Duplicate { id, offset })?;
        Ok(new_id)
    }
}
