//! A bounded CPU pose evaluator. Topology, bind matrices and rest bounds are immutable.
use super::*;
use glam::Mat3;
use motion::{Pose, Track};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
struct Node {
    id: usize,
    parent: Option<usize>,
    levels: (usize, usize),
}
struct Skin {
    joints: Vec<usize>,
    binds: Vec<[f32; 16]>,
}
struct Part {
    node: Node,
    skin: Option<usize>,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    uv1: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    joints: Vec<[f32; 4]>,
    weights: Vec<[f32; 4]>,
    material: Material,
    slot: Option<usize>,
    targets: Vec<Target>,
}
struct Target {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
}
pub(super) struct Rig {
    nodes: Vec<Node>,
    poses: Vec<Pose>,
    skins: Vec<Skin>,
    parts: Vec<Part>,
    tracks: Vec<Vec<Track>>,
    bones: Vec<(usize, Option<usize>)>,
    pub lod_count: usize,
    pub morph_count: usize,
}
pub(super) struct Frame {
    pub points: Vec<Vertex>,
    pub bones: Vec<(Vec3, Vec3)>,
}
#[derive(Clone, Copy)]
struct Transform {
    model: Mat4,
    normal: Mat3,
}
impl Transform {
    fn new(model: Mat4) -> Self {
        let linear = Mat3::from_mat4(model);
        let normal = if linear.determinant().abs() > 1e-12 {
            linear.inverse().transpose()
        } else {
            Mat3::ZERO
        };
        Self { model, normal }
    }
}
fn attribute<const N: usize>(input: &Source<'_>, v: &Value, len: usize) -> Result<Vec<[f32; N]>> {
    if v.is_null() {
        return Ok(vec![]);
    }
    let data = input.values::<N>(v)?;
    if data.len() != len {
        return Err("Inconsistent attribute counts".into());
    }
    Ok(data)
}
impl Part {
    fn read(
        input: &Source<'_>,
        p: &Value,
        node: Node,
        skin: Option<usize>,
        materials: &[Material],
        left: &mut usize,
    ) -> Result<Self> {
        let attrs = &p["attributes"];
        let positions = input.values::<3>(&attrs["POSITION"])?;
        let len = positions.len();
        let normals = attribute(input, &attrs["NORMAL"], len)?;
        let slot = p.get("material").map(number).transpose()?;
        let material = match slot {
            Some(i) => materials.get(i).ok_or("Missing material")?.clone(),
            None => Material::default(),
        };
        let uv = attribute(input, &attrs["TEXCOORD_0"], len)?;
        let uv1 = attribute(input, &attrs["TEXCOORD_1"], len)?;
        let colors = if let Some(id) = attrs.get("COLOR_0") {
            if input.doc["accessors"][number(id)?]["type"] == "VEC3" {
                attribute::<3>(input, id, len)?
                    .into_iter()
                    .map(|[r, g, b]| [r, g, b, 1.])
                    .collect()
            } else {
                attribute(input, id, len)?
            }
        } else {
            vec![]
        };
        let joints = attribute(input, &attrs["JOINTS_0"], len)?;
        let weights = attribute(input, &attrs["WEIGHTS_0"], len)?;
        if skin.is_some() && (joints.is_empty() || weights.is_empty()) {
            return Err("Missing joint influences".into());
        }
        let mut targets = vec![];
        for t in p["targets"].as_array().into_iter().flatten() {
            if targets.len() >= 256 {
                return Err("Too many morph targets".into());
            }
            targets.push(Target {
                positions: attribute(input, &t["POSITION"], len)?,
                normals: attribute(input, &t["NORMAL"], len)?,
            });
        }
        let mut indices: Vec<u32> = if p["indices"].is_null() {
            (0..len as u32).collect()
        } else {
            let accessor = &input.doc["accessors"][number(&p["indices"])?];
            if !matches!(accessor["componentType"].as_u64(), Some(5121 | 5123 | 5125))
                || accessor["normalized"] == true
            {
                return Err("Invalid index component".into());
            }
            input
                .values::<1>(&p["indices"])?
                .into_iter()
                .map(|v| v[0] as u32)
                .collect()
        };
        if indices.iter().any(|i| *i as usize >= len) || indices.len() < 3 {
            return Err("Invalid triangle indices".into());
        }
        let mode = p["mode"].as_u64().unwrap_or(4);
        match mode {
            4 if indices.len().is_multiple_of(3) => {
                *left = left
                    .checked_sub(indices.len())
                    .ok_or("Too many triangles")?
            }
            5 | 6 => {
                let count = (indices.len() - 2) * 3;
                *left = left.checked_sub(count).ok_or("Too many triangles")?;
                let mut out = Vec::with_capacity(count);
                for (i, w) in indices.windows(3).enumerate() {
                    out.extend(if mode == 6 {
                        [indices[0], w[1], w[2]]
                    } else if i % 2 == 0 {
                        [w[0], w[1], w[2]]
                    } else {
                        [w[1], w[0], w[2]]
                    })
                }
                indices = out
            }
            _ => return Err("Preview requires triangle, strip or fan primitives".into()),
        }
        Ok(Self {
            node,
            skin,
            positions,
            normals,
            uv,
            uv1,
            colors,
            indices,
            joints,
            weights,
            material,
            slot,
            targets,
        })
    }
    fn append(
        &self,
        frame: &mut Vec<Vertex>,
        world: &[Mat4],
        skins: &[Vec<Transform>],
        pose: &Pose,
        view: &View,
    ) -> Result<()> {
        let rigid = Transform::new(world[self.node.id]);
        let mut vertices = Vec::with_capacity(self.positions.len());
        let active: Vec<_> = self
            .targets
            .iter()
            .enumerate()
            .filter_map(|(i, target)| {
                let w = if i == view.target && view.morph != 0. {
                    view.morph
                } else {
                    pose.weights.get(i).copied().unwrap_or(0.)
                };
                (w != 0.).then_some((w, target))
            })
            .collect();
        for (i, v) in self.positions.iter().enumerate() {
            let mut pos = Vec3::from_array(*v);
            let mut n = self
                .normals
                .get(i)
                .copied()
                .map(Vec3::from_array)
                .unwrap_or_default();
            for (w, target) in &active {
                if let Some(v) = target.positions.get(i) {
                    pos += Vec3::from_array(*v) * *w
                }
                if let Some(v) = target.normals.get(i) {
                    n += Vec3::from_array(*v) * *w
                }
            }
            if let Some(si) = self.skin {
                let mut point = Vec3::ZERO;
                let mut normal = Vec3::ZERO;
                let mut total = 0.;
                for (&weight, &slot) in self.weights[i].iter().zip(&self.joints[i]) {
                    if weight == 0. {
                        continue;
                    }
                    if weight < 0. || slot < 0. || slot.fract() != 0. {
                        return Err("Invalid skin influence".into());
                    }
                    let t = skins[si].get(slot as usize).ok_or("Missing skin joint")?;
                    point += t.model.transform_point3(pos) * weight;
                    normal += t.normal * n * weight;
                    total += weight;
                }
                if total <= 1e-10 {
                    return Err("Unweighted skin vertex".into());
                }
                pos = point / total;
                n = normal.normalize_or_zero();
            } else {
                pos = rigid.model.transform_point3(pos);
                n = (rigid.normal * n).normalize_or_zero()
            }
            if !pos.is_finite() || !n.is_finite() {
                return Err("Non-finite posed geometry".into());
            }
            vertices.push((pos, n))
        }
        let coordinates =
            u8::from(!self.uv.is_empty()) as f32 + 2. * u8::from(!self.uv1.is_empty()) as f32;
        let slot = self.slot.map_or(-1., |i| i as f32);
        for tri in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| vertices[i as usize].0);
            let face = (b - a).cross(c - a).normalize_or_zero();
            for &idx in tri {
                let i = idx as usize;
                let (p, n) = vertices[i];
                let n = if n == Vec3::ZERO { face } else { n };
                let [u, v] = self.uv.get(i).copied().unwrap_or_default();
                let [u1, v1] = self.uv1.get(i).copied().unwrap_or_default();
                let color = self.colors.get(i).copied().unwrap_or([1.; 4]);
                let [r, g, b, a] = std::array::from_fn(|j| self.material.base_color[j] * color[j]);
                let cutoff = if self.material.cutoff < 0. {
                    -1.
                } else {
                    self.material.cutoff / a.max(0.000001)
                };
                frame.push([
                    p.x,
                    p.y,
                    p.z,
                    n.x,
                    n.y,
                    n.z,
                    r,
                    g,
                    b,
                    u,
                    v,
                    coordinates,
                    u1,
                    v1,
                    cutoff,
                    slot,
                ])
            }
        }
        Ok(())
    }
}
impl Rig {
    pub fn read(input: &Source<'_>, materials: &[Material]) -> Result<(Self, Vec<Clip>)> {
        let doc = input.doc;
        let source = doc["nodes"].as_array().ok_or("Missing model nodes")?;
        if source.is_empty() || source.len() > 65536 {
            return Err("Invalid model node count".into());
        }
        let mut nodes = vec![];
        let mut poses = vec![Pose::read(&Value::Null, &Value::Null)?; source.len()];
        let mut seen = vec![false; source.len()];
        let mut parents = vec![None; source.len()];
        let mut lod_count = 1;
        let mut todo = Vec::new();
        let scene = doc.get("scene").map(number).transpose()?.unwrap_or(0);
        for n in doc["scenes"][scene]["nodes"]
            .as_array()
            .ok_or("Missing scene roots")?
        {
            if todo.len() >= source.len() {
                return Err("Invalid scene roots".into());
            }
            todo.push(Node {
                id: number(n)?,
                parent: None,
                levels: (0, usize::MAX),
            })
        }
        let mut parts = vec![];
        let mut morph_count = 0;
        let mut left = 3_000_000usize;
        let mut skin_map = std::collections::BTreeMap::new();
        let mut skins = Vec::new();
        let mut joints = BTreeSet::new();
        let mut joint_budget = 16384usize;
        let mut weight_budget = 1_048_576usize;
        while let Some(mut node) = todo.pop() {
            let id = node.id;
            let n = source.get(id).ok_or("Missing scene node")?;
            if std::mem::replace(&mut seen[id], true) {
                return Err("Cyclic or duplicated scene node".into());
            }
            parents[id] = node.parent;
            if let Some(ids) = n["extensions"]["MSFT_lod"]["ids"]
                .as_array()
                .filter(|v| !v.is_empty())
            {
                if ids.len() > 32 || node.levels != (0, usize::MAX) {
                    return Err("Invalid nested LOD group".into());
                }
                lod_count = lod_count.max(ids.len() + 1);
                for (j, lower) in ids.iter().enumerate() {
                    todo.push(Node {
                        id: number(lower)?,
                        parent: node.parent,
                        levels: (
                            j + 1,
                            if j + 1 == ids.len() {
                                usize::MAX
                            } else {
                                j + 1
                            },
                        ),
                    })
                }
                node.levels = (0, 0)
            }
            for child in n["children"].as_array().into_iter().flatten() {
                if todo.len() >= source.len() {
                    return Err("Invalid scene tree".into());
                }
                todo.push(Node {
                    id: number(child)?,
                    parent: Some(id),
                    levels: node.levels,
                })
            }
            nodes.push(node);
            let mesh = if n["mesh"].is_null() {
                &Value::Null
            } else {
                &doc["meshes"][number(&n["mesh"])?]
            };
            poses[id] = Pose::read(n, mesh)?;
            weight_budget = weight_budget
                .checked_sub(poses[id].weights.len())
                .ok_or("Oversized morph weight table")?;
            if n["mesh"].is_null() {
                continue;
            }
            let skin = if let Some(idx) = n.get("skin") {
                let index = number(idx)?;
                let next = skins.len();
                let slot = *skin_map.entry(index).or_insert(next);
                if slot == next {
                    let skin = &doc["skins"][index];
                    let ids = skin["joints"].as_array().ok_or("Missing skin joints")?;
                    joint_budget = joint_budget
                        .checked_sub(ids.len())
                        .ok_or("Too many joints")?;
                    let ids: Vec<_> = ids.iter().map(number).collect::<Result<_>>()?;
                    joints.extend(ids.iter().copied());
                    let binds = attribute(input, &skin["inverseBindMatrices"], ids.len())?;
                    skins.push(Skin { joints: ids, binds });
                }
                Some(slot)
            } else {
                None
            };
            for p in mesh["primitives"]
                .as_array()
                .ok_or("Missing mesh primitives")?
            {
                if parts.len() >= 16384 {
                    return Err("Too many mesh primitives".into());
                }
                let part = Part::read(input, p, node, skin, materials, &mut left)?;
                morph_count = morph_count.max(part.targets.len());
                parts.push(part)
            }
        }
        let mut bones = Vec::new();
        // The nearest joint ancestor is found once in parent-first order, even across helper nodes.
        let mut ancestors = vec![None; source.len()];
        for n in &nodes {
            let parent = parents[n.id].and_then(|p| ancestors[p]);
            if joints.contains(&n.id) {
                ancestors[n.id] = Some(n.id);
                bones.push((n.id, parent))
            } else {
                ancestors[n.id] = parent
            }
        }
        if bones.len() != joints.len() {
            return Err("Skin references a node outside the scene".into());
        }
        let (clips, tracks) = motion::tracks(input, source.len())?;
        Ok((
            Self {
                nodes,
                poses,
                skins,
                parts,
                tracks,
                bones,
                lod_count,
                morph_count,
            },
            clips,
        ))
    }
    pub fn sample(&self, view: &View) -> Result<Frame> {
        let mut poses = std::borrow::Cow::Borrowed(&self.poses);
        if let Some(clip) = view.clip {
            let tracks = self.tracks.get(clip).ok_or("Unknown animation clip")?;
            let poses = poses.to_mut();
            for track in tracks {
                track.sample(view.time, poses)?
            }
        }
        let mut world = vec![Mat4::IDENTITY; poses.len()];
        for n in &self.nodes {
            let mut m = poses[n.id].matrix();
            if let Some(p) = n.parent {
                m = world[p] * m
            }
            if !m.is_finite() {
                return Err("Non-finite node transform".into());
            }
            world[n.id] = m
        }
        let skins: Vec<Vec<_>> = self
            .skins
            .iter()
            .map(|s| {
                s.joints
                    .iter()
                    .enumerate()
                    .map(|(j, id)| {
                        let bind = s
                            .binds
                            .get(j)
                            .map(Mat4::from_cols_array)
                            .unwrap_or(Mat4::IDENTITY);
                        Transform::new(world[*id] * bind)
                    })
                    .collect()
            })
            .collect();
        let visible = |p: &&Part| p.node.levels.0 <= view.lod && view.lod <= p.node.levels.1;
        let count = self
            .parts
            .iter()
            .filter(visible)
            .map(|p| p.indices.len())
            .sum();
        let mut points = Vec::with_capacity(count);
        for p in self.parts.iter().filter(visible) {
            p.append(&mut points, &world, &skins, &poses[p.node.id], view)?
        }
        if points.is_empty() {
            return Err("No visible triangles".into());
        }
        let bones = self
            .bones
            .iter()
            .map(|&(id, parent)| {
                (
                    world[id].w_axis.truncate(),
                    world[parent.unwrap_or(id)].w_axis.truncate(),
                )
            })
            .collect();
        Ok(Frame { points, bones })
    }
}
