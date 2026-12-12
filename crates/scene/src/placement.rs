//! Native map placement and hierarchy tools shared with the browser through Command.
use super::edit::{convert_keys, descendants};
use super::*;
use rapier3d::prelude::{ColliderBuilder, Ray};

/// One parent-first hierarchy row. Parent visibility and lock state are already applied.
/// Center and full axis-aligned bounds describe the transformed unit authoring box in metres.
/// An index is only valid for the scene snapshot that produced it.
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct Layout {
    pub id: Id,
    pub index: usize,
    pub depth: usize,
    pub visible: bool,
    pub locked: bool,
    pub center: Vec3,
    pub size: Vec3,
}

/// World-space asset drop. X/Z are snapped before testing support. Zero grid disables snapping.
/// With surface enabled, elevation is clearance below the asset. Otherwise it is the center Y.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Placement {
    pub xz: [f32; 2],
    pub grid: f32,
    pub surface: bool,
    pub elevation: f32,
    pub scale: Vec3,
    /// Rotation about the world Y axis in degrees.
    pub yaw: f32,
    pub parent: Option<Id>,
    pub body: Body,
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            xz: [0.; 2],
            grid: 0.25,
            surface: true,
            elevation: 0.,
            scale: [1.; 3],
            yaw: 0.,
            parent: None,
            body: Body::Fixed,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct SurfaceHit {
    /// None indicates the implicit ground plane.
    pub id: Option<Id>,
    pub height: f32,
    pub normal: Vec3,
}

fn snap(xz: [f32; 2], step: f32) -> Result<[f32; 2]> {
    if !step.is_finite() || step < 0. {
        return Err("Grid spacing must be finite and nonnegative".into());
    }
    let p = if step == 0. {
        xz
    } else {
        xz.map(|v| (v / step).round() * step)
    };
    if p.iter().all(|v| v.is_finite()) {
        Ok(p)
    } else {
        Err("Placement must use finite world coordinates".into())
    }
}
fn size(matrix: Mat4) -> Vector {
    (matrix.x_axis.abs() + matrix.y_axis.abs() + matrix.z_axis.abs()).truncate()
}
fn solid(kind: Kind) -> bool {
    matches!(kind, Kind::Box | Kind::Terrain | Kind::Asset)
}

impl Scene {
    /// Resolve a stable outliner order in one traversal even for deep, unordered source trees.
    pub fn layout(&self) -> Result<Vec<Layout>> {
        self.layout_in(&self.worlds()?)
    }

    pub(super) fn layout_in(&self, worlds: &BTreeMap<Id, World>) -> Result<Vec<Layout>> {
        let mut children: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
        for (index, n) in self.nodes.iter().enumerate() {
            children
                .entry(n.parent.unwrap_or(0))
                .or_default()
                .push(index);
        }
        let mut rows = Vec::with_capacity(self.nodes.len());
        let mut pending: Vec<_> = children
            .remove(&0)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .map(|index| (index, 0usize))
            .collect();
        while let Some((index, depth)) = pending.pop() {
            let node = &self.nodes[index];
            let w = worlds[&node.id];
            let extent = size(w.matrix);
            if !extent.is_finite() {
                return Err("World bounds exceed the available range".into());
            }
            rows.push(Layout {
                id: node.id,
                index,
                depth,
                visible: w.visible,
                locked: w.locked,
                center: w.matrix.w_axis.truncate().to_array(),
                size: extent.to_array(),
            });
            let parent = node.id;
            if let Some(branch) = children.remove(&parent) {
                pending.extend(branch.into_iter().rev().map(|i| (i, depth + 1)));
            }
        }
        Ok(rows)
    }

    /// Cast vertically onto visible terrain, box and asset proxies, including decorative ones.
    /// A rotated box uses the actual face intersection.
    pub fn surface_at(&self, xz: [f32; 2]) -> Result<Option<SurfaceHit>> {
        self.surface_in(&self.worlds()?, snap(xz, 0.)?, &BTreeSet::new())
    }

    fn surface_in(
        &self,
        worlds: &BTreeMap<Id, World>,
        [x, z]: [f32; 2],
        skip: &BTreeSet<Id>,
    ) -> Result<Option<SurfaceHit>> {
        let mut hit = self.ground.then_some(SurfaceHit {
            id: None,
            height: 0.,
            normal: [0., 1., 0.],
        });
        let cuboid = ColliderBuilder::cuboid(0.5, 0.5, 0.5).build();
        for node in &self.nodes {
            let w = worlds[&node.id];
            if !solid(node.kind) || !w.visible || skip.contains(&node.id) {
                continue;
            }
            let center = w.matrix.w_axis.truncate();
            let half = size(w.matrix) * 0.5;
            if (x - center.x).abs() > half.x || (z - center.z).abs() > half.z {
                continue;
            }
            // Use relative coordinates for the downward ray so small tiles far from zero
            // retain their local height precision. Scale stays inside curved Rapier shapes.
            let curved;
            let (collider, inverse) =
                if node.components.collider.unwrap_or(Collider::Box) == Collider::Box {
                    (&cuboid, w.matrix.inverse())
                } else {
                    let transform = Transform::from_matrix(w.matrix)?;
                    curved = super::play::shape(node, transform.scale.into()).build();
                    (&curved, Mat4::from_quat(transform.quaternion().conjugate()))
                };
            let lift = half.y + half.y.max(1.);
            let start = Vector::new(x - center.x, lift, z - center.z);
            let ray = Ray::new(
                inverse.transform_vector3(start),
                inverse.transform_vector3(Vector::NEG_Y),
            );
            if !ray.origin.is_finite() || !ray.dir.is_finite() || !lift.is_finite() {
                return Err("Surface is outside the supported transform range".into());
            }
            let Some(contact) =
                collider
                    .shape()
                    .cast_local_ray_and_get_normal(&ray, lift + half.y, true)
            else {
                continue;
            };
            let height = center.y + (lift - contact.time_of_impact);
            let normal = inverse
                .transpose()
                .transform_vector3(contact.normal)
                .normalize_or_zero();
            if !height.is_finite() || normal == Vector::ZERO {
                continue;
            }
            if hit.is_none_or(|h| height > h.height || (height == h.height && h.id.is_none())) {
                hit = Some(SurfaceHit {
                    id: Some(node.id),
                    height,
                    normal: normal.to_array(),
                });
            }
        }
        Ok(hit)
    }

    /// Resolve the exact local transform without consuming IDs or changing undo history.
    pub fn placement_transform(&self, p: Placement) -> Result<Transform> {
        let worlds = self.worlds()?;
        let [x, z] = snap(p.xz, p.grid)?;
        let mut y = p.elevation;
        if p.surface {
            let hit = self.surface_in(&worlds, [x, z], &BTreeSet::new())?;
            y += hit.map_or(0., |s| s.height) + p.scale[1] * 0.5;
        }
        let world = Transform {
            position: [x, y, z],
            rotation: [0., p.yaw, 0.],
            scale: p.scale,
        };
        world.validate()?;
        if let Some(parent) = p.parent {
            let target = worlds.get(&parent).ok_or("Placement parent not found")?;
            if target.locked {
                return Err("Placement parent is locked".into());
            }
            Transform::from_matrix(target.matrix.inverse() * world.matrix())
        } else {
            Ok(world)
        }
    }

    pub(super) fn relocate_in(
        &mut self,
        worlds: &BTreeMap<Id, World>,
        index: usize,
        xz: [f32; 2],
        grid: f32,
        surface: bool,
    ) -> Result<()> {
        let node = &self.nodes[index];
        let [x, z] = snap(xz, grid)?;
        let branch = descendants(self, node.id);
        if branch.iter().any(|id| worlds[id].locked) {
            return Err("This subtree includes a locked node".into());
        }
        let center = worlds[&node.id].matrix.w_axis.truncate();
        let y = if surface {
            // The support is sampled below the pivot. Move a group as a single unit
            // using the lowest authored child, excluding the moving branch from the cast.
            let support = self
                .surface_in(worlds, [x, z], &branch)?
                .map_or(0., |s| s.height);
            let bottom = self
                .nodes
                .iter()
                .filter(|child| {
                    branch.contains(&child.id)
                        && solid(child.kind)
                        && (child.id == node.id || worlds[&child.id].visible)
                })
                .map(|child| {
                    let m = worlds[&child.id].matrix;
                    m.w_axis.y - size(m).y * 0.5
                })
                .reduce(f32::min)
                .unwrap_or(center.y);
            support + (center.y - bottom)
        } else {
            center.y
        };
        let delta = Vector::new(x, y, z) - center;
        let offset = node.parent.map_or(delta, |p| {
            worlds[&p].matrix.inverse().transform_vector3(delta)
        });
        translate(&mut self.nodes[index], offset);
        Ok(())
    }

    pub(super) fn group_selection(&mut self, ids: &[Id], name: String) -> Result<()> {
        let selected: BTreeSet<_> = ids.iter().copied().collect();
        if selected.is_empty() || selected.len() != ids.len() {
            return Err("Select one or more distinct nodes".into());
        }
        let worlds = self.worlds()?;
        if selected.iter().any(|id| !worlds.contains_key(id)) {
            return Err("Selection contains a missing node".into());
        }
        // Traverse whole branches once. Selecting both a group and a child keeps
        // that child's existing parent and avoids applying the same move twice.
        let mut roots = Vec::new();
        let mut active = None;
        let mut lower = Vector::splat(f32::INFINITY);
        let mut upper = Vector::splat(f32::NEG_INFINITY);
        let mut animated = vec![false];
        for row in self.layout_in(&worlds)? {
            let node = &self.nodes[row.index];
            animated.truncate(row.depth + 1);
            let moving = animated[row.depth];
            animated.push(
                moving
                    || node.components.timeline.is_some()
                    || node.body == Body::Dynamic
                    || node.kind == Kind::Spawn,
            );
            if active.is_some_and(|depth| row.depth <= depth) {
                active = None;
            }
            if active.is_none() && selected.contains(&row.id) {
                roots.push((row.index, moving));
                active = Some(row.depth);
            }
            if active.is_some() {
                if row.locked {
                    return Err("Selection includes a locked branch".into());
                }
                let half = Vector::from(row.size) * 0.5;
                let center = Vector::from(row.center);
                lower = lower.min(center - half);
                upper = upper.max(center + half);
            }
        }
        let first_parent = self.nodes[roots[0].0].parent;
        let same_parent = roots
            .iter()
            .all(|&(index, _)| self.nodes[index].parent == first_parent);
        if !same_parent && roots.iter().any(|&(_, moving)| moving) {
            return Err(
                "Select siblings or include their moving parents to preserve animation".into(),
            );
        }
        let parent = if same_parent { first_parent } else { None };
        let center = lower * 0.5 + upper * 0.5;
        let local = parent.map_or(center, |p| {
            worlds[&p].matrix.inverse().transform_point3(center)
        });
        let id = self.take_id()?;
        let mut group = Node::new(id, Kind::Group, name, local.to_array());
        group.parent = parent;
        for (index, _) in roots {
            let node = &mut self.nodes[index];
            if node.parent == parent {
                translate(node, -local);
            } else {
                let old = node.parent.map_or(Mat4::IDENTITY, |p| worlds[&p].matrix);
                let change = Mat4::from_translation(-local) * old;
                node.transform = Transform::from_matrix(change * node.transform.matrix())?;
                convert_keys(node, change)?;
                node.visible = worlds[&node.id].visible;
            }
            node.parent = Some(id);
        }
        self.nodes.push(group);
        Ok(())
    }
}

pub(super) fn translate(node: &mut Node, delta: Vector) {
    let shift = |p: &mut Vec3| *p = (Vector::from(*p) + delta).to_array();
    shift(&mut node.transform.position);
    if let Some(track) = &mut node.components.timeline {
        for key in &mut track.keys {
            shift(&mut key.transform.position);
        }
    }
}

impl Editor {
    /// Place a pinned library item as one reversible edit. The source remains external.
    pub fn place_at(
        &mut self,
        name: &str,
        asset_id: &str,
        sha256: &str,
        placement: Placement,
    ) -> Result<Id> {
        let id = self.scene().next_id;
        self.apply(Command::PlaceAt {
            name: name.into(),
            asset_id: asset_id.into(),
            sha256: sha256.into(),
            placement,
        })?;
        Ok(id)
    }

    /// Commit a top-down drag including any authored animation path in one undo step.
    pub fn relocate(&mut self, id: Id, xz: [f32; 2], grid: f32, surface: bool) -> Result<()> {
        self.apply(Command::Relocate {
            id,
            xz,
            grid,
            surface,
        })
    }

    /// Group a selection without flattening selected subtrees or losing world-space poses.
    pub fn group(&mut self, ids: &[Id], name: &str) -> Result<Id> {
        let id = self.scene().next_id;
        self.apply(Command::Group {
            ids: ids.to_vec(),
            name: name.into(),
        })?;
        Ok(id)
    }
}
