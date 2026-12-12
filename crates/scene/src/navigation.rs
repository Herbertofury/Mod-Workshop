//! Navigation on authored grid surfaces. Each tile contributes two walkable triangles.
//! Connect only complete shared edges that are within the requested step height.
use super::*;
use std::collections::VecDeque;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NavTile {
    pub center: Vec3,
    pub corners: [Vec3; 4],
    pub neighbors: Vec<Id>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Navigation {
    pub tiles: BTreeMap<Id, NavTile>,
}
impl Scene {
    pub fn navigation(&self, group: Id, step_height: f32) -> Result<Navigation> {
        let worlds = self.worlds()?;
        if !(0.0..=4.0).contains(&step_height) {
            return Err("Navigation step height must be between 0 and 4 metres".into());
        }
        let grid = self
            .node(group)
            .and_then(|n| n.components.grid.as_ref())
            .ok_or("Select a generated terrain group")?;
        let mut tiles = BTreeMap::new();
        let mut cells = BTreeMap::new();
        let frame = worlds[&group].matrix;
        let up = frame.transform_vector3(Vector::Y).normalize();
        if up.dot(Vector::Y) < 0.99999 {
            return Err("Keep the navigation surface upright".into());
        }
        for node in &self.nodes {
            if node.kind != Kind::Terrain
                || node.parent != Some(group)
                || !worlds[&node.id].visible
                || node.body != Body::Fixed
            {
                continue;
            }
            let pose = node.transform;
            if pose.rotation != [0.; 3]
                || (pose.scale[0] - grid.step).abs() > 1e-4
                || (pose.scale[2] - grid.step).abs() > 1e-4
                || node.components.timeline.is_some()
            {
                continue;
            }
            let [x, y, z] = pose.position;
            let u = x / grid.step + f32::from(grid.width - 1) * 0.5;
            let v = z / grid.step + f32::from(grid.depth - 1) * 0.5;
            if (u.round() - u).abs() > 1e-4
                || (v.round() - v).abs() > 1e-4
                || u.round() < 0.
                || v.round() < 0.
                || u.round() >= f32::from(grid.width)
                || v.round() >= f32::from(grid.depth)
            {
                continue;
            }
            if cells
                .insert((u.round() as i32, v.round() as i32), node.id)
                .is_some()
            {
                return Err("Two terrain surfaces occupy the same cell".into());
            }
            let point = |dx: f32, dz: f32| {
                frame
                    .transform_point3(Vector::new(
                        x + dx * grid.step,
                        y + pose.scale[1] * 0.5,
                        z + dz * grid.step,
                    ))
                    .to_array()
            };
            tiles.insert(
                node.id,
                NavTile {
                    center: point(0., 0.),
                    corners: [
                        point(-0.5, -0.5),
                        point(-0.5, 0.5),
                        point(0.5, 0.5),
                        point(0.5, -0.5),
                    ],
                    neighbors: vec![],
                },
            );
        }
        for (&(u, v), &id) in &cells {
            for adjacent in [(u - 1, v), (u, v - 1), (u + 1, v), (u, v + 1)] {
                if let Some(&other) = cells.get(&adjacent)
                    && (tiles[&id].center[1] - tiles[&other].center[1]).abs() <= step_height + 1e-5
                {
                    tiles.get_mut(&id).unwrap().neighbors.push(other);
                }
            }
        }
        Ok(Navigation { tiles })
    }
    pub(crate) fn patrol(
        &mut self,
        id: Id,
        start: Id,
        goal: Id,
        speed: f32,
        step_height: f32,
    ) -> Result<()> {
        if !(0.1..=32.).contains(&speed) || start == goal {
            return Err(
                "Set a patrol speed between 0.1 and 32 m/s and choose two different tiles".into(),
            );
        }
        let group = self
            .node(start)
            .and_then(|n| n.parent)
            .ok_or("Choose a start tile inside a terrain group")?;
        let map = self.navigation(group, step_height)?;
        let path = map.route(start, goal)?;
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or("Select a character")?;
        if node.parent.is_some() || !matches!(node.kind, Kind::Npc | Kind::Enemy) {
            return Err("Select a root-level NPC or enemy".into());
        }
        let mut positions: Vec<_> = path
            .iter()
            .map(|id| Vector::from(map.tiles[id].center))
            .collect();
        positions.extend_from_within(..positions.len() - 1);
        positions[path.len()..].reverse();
        let mut frame = 0;
        let mut keys = vec![];
        for (index, &p) in positions.iter().enumerate() {
            let direction = positions.get(index + 1).copied().unwrap_or(positions[1]) - p;
            if index > 0 {
                let duration = (p.distance(positions[index - 1]) * Simulation::HZ as f32 / speed)
                    .round()
                    .max(1.);
                if !duration.is_finite() || duration > 360000. {
                    return Err("Patrol duration exceeds the animation limit".into());
                }
                frame += duration as u32;
            }
            let mut transform = node.transform;
            transform.position = p.to_array();
            transform.rotation = [0., direction.x.atan2(direction.z).to_degrees(), 0.];
            keys.push(Keyframe { frame, transform });
        }
        node.transform = keys[0].transform;
        node.components.timeline = Some(Timeline {
            keys,
            interpolation: Interpolation::Linear,
            looping: true,
        });
        Ok(())
    }
}
impl Navigation {
    pub fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.tiles.values().flat_map(|tile| {
            let [a, b, c, d] = tile.corners;
            [[a, b, c], [a, c, d]]
        })
    }
    pub fn route(&self, start: Id, goal: Id) -> Result<Vec<Id>> {
        if !self.tiles.contains_key(&start) || !self.tiles.contains_key(&goal) {
            return Err("Pick two walkable tiles in the same grid".into());
        }
        let mut queue = VecDeque::from([start]);
        let mut from = BTreeMap::from([(start, start)]);
        while let Some(here) = queue.pop_front() {
            if here == goal {
                let mut out = vec![here];
                while let Some(&id) = out.last() {
                    if id == start {
                        break;
                    }
                    out.push(from[&id]);
                }
                out.reverse();
                return Ok(out);
            }
            for next in &self.tiles.get(&here).ok_or("Unknown route tile")?.neighbors {
                if let std::collections::btree_map::Entry::Vacant(e) = from.entry(*next) {
                    e.insert(here);
                    queue.push_back(*next)
                }
            }
        }
        Err("No connected route. Check height differences and missing tiles.".into())
    }
}
