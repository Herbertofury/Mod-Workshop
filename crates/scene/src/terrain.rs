//! Deterministic, editable tile construction. Each tile remains an ordinary scene node.
//! Coordinates are metre-based and centered around the requested origin.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    Tiles,
    Terraces,
    Island,
    Labyrinth,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub pattern: Pattern,
    pub origin: Vec3,
    pub width: u16,
    pub depth: u16,
    pub step: f32,
    pub height: f32,
    pub seed: u32,
}
struct Dice(u32);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(self.0) * n as u64) >> 32) as usize
    }
}
fn maze(w: usize, d: usize, dice: &mut Dice) -> Vec<bool> {
    let mut filled = vec![true; w * d];
    let mut stack = vec![(1usize, 1usize)];
    filled[w + 1] = false;
    while let Some(&(x, z)) = stack.last() {
        let mut choices = vec![];
        for (dx, dz) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
            let a = x.saturating_add_signed(dx);
            let b = z.saturating_add_signed(dz);
            if a > 0 && b > 0 && a + 1 < w && b + 1 < d && filled[b * w + a] {
                choices.push((a, b));
            }
        }
        if choices.is_empty() {
            stack.pop();
            continue;
        }
        let (a, b) = choices[dice.roll(choices.len())];
        filled[(z + b) / 2 * w + (x + a) / 2] = false;
        filled[b * w + a] = false;
        stack.push((a, b));
    }
    filled[w] = false;
    filled[(d - 2) * w + w - 1] = false;
    filled
}
impl Grid {
    pub(crate) fn validate(&self) -> Result<()> {
        Transform::at(self.origin).validate()?;
        if !(1..=31).contains(&self.width)
            || !(1..=31).contains(&self.depth)
            || !(0.25..=32.).contains(&self.step)
            || !(0.1..=32.).contains(&self.height)
        {
            return Err("Terrain needs 1–31 rows and columns, 0.25–32 metre spacing and 0.1–32 metre relief".into());
        }
        let (w, d) = (self.width as usize, self.depth as usize);
        if self.pattern == Pattern::Labyrinth
            && (w < 5 || d < 5 || w.is_multiple_of(2) || d.is_multiple_of(2))
        {
            return Err("Use odd maze dimensions of at least five tiles".into());
        }
        Ok(())
    }
    pub fn generate(&self) -> Result<Scene> {
        self.validate()?;
        let (w, d) = (self.width as usize, self.depth as usize);
        let mut scene = Scene::new(format!("{:?} • {}", self.pattern, self.seed));
        let mut root = Node::new(1, Kind::Group, &scene.name, self.origin);
        root.components.grid = Some(self.clone());
        scene.nodes.push(root);
        let mut dice = Dice(self.seed);
        let walls = (self.pattern == Pattern::Labyrinth).then(|| maze(w, d, &mut dice));
        for z in 0..d {
            for x in 0..w {
                let dx = x as f32 - (w - 1) as f32 * 0.5;
                let dz = z as f32 - (d - 1) as f32 * 0.5;
                let r = (dx * 2. / w as f32).hypot(dz * 2. / d as f32);
                let noise = dice.roll(5) as f32 / 4.;
                let elevation = match self.pattern {
                    Pattern::Tiles => 0.,
                    Pattern::Island => ((1. - r + noise * 0.16).clamp(0., 1.) * 8.).round() / 8.,
                    Pattern::Terraces => {
                        ((1. - r * 0.65 + noise * 0.1).clamp(0., 1.) * 5.).floor() / 5.
                    }
                    Pattern::Labyrinth => f32::from(walls.as_ref().unwrap()[z * w + x]),
                } * self.height;
                let h = elevation + 0.2;
                let mut n = Node::new(
                    scene.nodes.len() as Id + 1,
                    Kind::Terrain,
                    format!("Tile {} · {}", x + 1, z + 1),
                    [dx * self.step, h * 0.5 - 0.2, dz * self.step],
                );
                n.transform.scale = [self.step, h, self.step];
                n.parent = Some(1);
                n.color = match self.pattern {
                    Pattern::Tiles if (x + z) % 2 == 0 => [133, 176, 141, 255],
                    Pattern::Tiles => [99, 150, 134, 255],
                    Pattern::Labyrinth if elevation > 0. => [88, 129, 145, 255],
                    Pattern::Labyrinth => [234, 206, 149, 255],
                    Pattern::Island if elevation == 0. => [80, 164, 185, 255],
                    _ if elevation < self.height * 0.3 => [231, 200, 144, 255],
                    _ => [
                        74 + (noise * 30.) as u8,
                        156 + (noise * 28.) as u8,
                        108,
                        255,
                    ],
                };
                scene.nodes.push(n);
            }
        }
        scene.next_id = scene.nodes.len() as Id + 1;
        scene.validate()?;
        Ok(scene)
    }
}
impl Scene {
    pub(crate) fn sculpt(&mut self, id: Id, radius: f32, delta: f32, flatten: bool) -> Result<()> {
        if !(0.0..=128.).contains(&radius) || !(-32.0..=32.).contains(&delta) {
            return Err("Brush is outside the supported range".into());
        }
        let center = self.node(id).ok_or("Select a tile")?;
        if center.kind != Kind::Terrain {
            return Err("Select a terrain tile before brushing".into());
        }
        let parent = center.parent;
        let pose = center.transform;
        let worlds = self.worlds()?;
        for node in &mut self.nodes {
            if node.kind != Kind::Terrain || node.parent != parent || worlds[&node.id].locked {
                continue;
            }
            let t = &mut node.transform;
            let dist = (t.position[0] - pose.position[0]).hypot(t.position[2] - pose.position[2]);
            if dist > radius || (radius == 0. && node.id != id) {
                continue;
            }
            let before = t.scale[1];
            let top = t.position[1] + before * 0.5;
            let offset = if flatten {
                pose.position[1] + pose.scale[1] * 0.5 - top
            } else if radius > 0. {
                delta * (1. - dist / (radius + t.scale[0] * 0.5))
            } else {
                delta
            };
            t.scale[1] = (before + offset).clamp(0.05, 128.);
            t.position[1] += (t.scale[1] - before) * 0.5;
        }
        Ok(())
    }
}
