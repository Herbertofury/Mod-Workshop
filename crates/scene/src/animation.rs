//! Time in the authored document is expressed in integer simulation ticks at 60 Hz.
//! Imported clips leave model-space curves and skeletons in the pinned source.
use super::*;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Components {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Timeline>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<Clip>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub particles: Option<Particles>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collider: Option<Collider>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<Light>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<Grid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Collider {
    Box,
    Sphere,
    Cylinder,
    Capsule,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub name: String,
    pub rate: f32,
    pub offset: f32,
    pub looping: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub intensity: f32,
    pub range: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub tint: [u8; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub opacity: f32,
    pub emissive: [u8; 3],
}
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Particles {
    Embers,
    Snow,
    Fireflies,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub frame: u32,
    pub transform: Transform,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timeline {
    pub looping: bool,
    pub interpolation: Interpolation,
    pub keys: Vec<Keyframe>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interpolation {
    Linear,
    Smooth,
    Step,
}
impl Components {
    pub(crate) fn is_empty(&self) -> bool {
        self == &Self::default()
    }
    pub(crate) fn validate(&self, node: &Node) -> Result<()> {
        if let Some(recipe) = &self.grid {
            if node.kind != Kind::Group {
                return Err("Generated terrain belongs to a group".into());
            }
            recipe.validate()?;
        }
        if let Some(track) = &self.timeline {
            if track.keys.is_empty()
                || track.keys.len() > 4096
                || track.keys.windows(2).any(|w| w[0].frame >= w[1].frame)
                || track.keys.last().unwrap().frame > 360_000
            {
                return Err(
                    "Use 1–4096 distinct keyframes in increasing order within 100 minutes".into(),
                );
            }
            if node.body == Body::Dynamic || node.kind == Kind::Spawn {
                return Err("Use a fixed or decorative object for a timeline. Dynamic bodies and players use live physics.".into());
            }
            for key in &track.keys {
                key.transform.validate()?;
                if key.transform.position.iter().any(|x| x.abs() > 1e6)
                    || key
                        .transform
                        .scale
                        .iter()
                        .any(|x| !(1e-4..=1e5).contains(x))
                {
                    return Err("Keyframe transform is outside the play-test range".into());
                }
                if (node.body != Body::None || node.kind == Kind::Objective)
                    && key.transform.scale != node.transform.scale
                {
                    return Err("Animated collider size must stay constant. Disable physics to animate scale.".into());
                }
            }
        }
        if let Some(c) = &self.clip {
            valid_name(&c.name)?;
            if node.kind != Kind::Asset
                || c.name.len() > 1024
                || !(-16.0..=16.0).contains(&c.rate)
                || !(0.0..=6000.0).contains(&c.offset)
            {
                return Err("Clip settings need an asset, valid name, speed and offset".into());
            }
        }
        if let Some(m) = &self.material
            && [m.metallic, m.roughness, m.opacity]
                .into_iter()
                .any(|x| !(0.0..=1.0).contains(&x))
        {
            return Err("Material values must be between zero and one".into());
        }
        if let Some(l) = &self.light
            && (node.kind != Kind::Light
                || !(0.0..=10000.0).contains(&l.intensity)
                || !(0.01..=10000.0).contains(&l.range))
        {
            return Err("Set a valid range and intensity for a light".into());
        }
        if self.collider.is_some() && !matches!(node.kind, Kind::Asset | Kind::Box | Kind::Terrain)
        {
            return Err("Only an object that supports physics can configure a collider".into());
        }
        Ok(())
    }
}
impl Timeline {
    /// Before the first key, interpolate from the authored transform at frame zero.
    /// The final key is included for a scrub or a one-shot. Playback loops on the final tick.
    pub fn sample(&self, initial: Transform, frame: u64, playback: bool) -> Transform {
        let Some(end) = self.keys.last() else {
            return initial;
        };
        let frame = if playback && self.looping && end.frame != 0 {
            (frame % u64::from(end.frame)) as u32
        } else {
            frame.min(u64::from(end.frame)) as u32
        };
        let i = self.keys.partition_point(|key| key.frame <= frame);
        let Some(right) = self.keys.get(i) else {
            return end.transform;
        };
        let left = i.checked_sub(1).map(|i| self.keys[i]).unwrap_or(Keyframe {
            frame: 0,
            transform: initial,
        });
        if frame == left.frame || self.interpolation == Interpolation::Step {
            return left.transform;
        }
        let t = (frame - left.frame) as f32 / (right.frame - left.frame) as f32;
        let t = if self.interpolation == Interpolation::Smooth {
            t * t * (3. - 2. * t)
        } else {
            t
        };
        let a = left.transform;
        let b = right.transform;
        let lerp = |a: Vec3, b: Vec3| Vector::from(a).lerp(b.into(), t).to_array();
        let q = a.quaternion().slerp(b.quaternion(), t).normalize();
        let (x, y, z) = q.to_euler(EulerRot::XYZ);
        Transform {
            position: lerp(a.position, b.position),
            rotation: [x, y, z].map(f32::to_degrees),
            scale: lerp(a.scale, b.scale),
        }
    }
}
impl Scene {
    /// A non-destructive editor preview. Render the authored document again to leave the playhead.
    pub fn preview_frame(&self, frame: u32) -> Result<Vec<f32>> {
        self.animation_frame(frame, false)
    }
    /// Play the time-based visual tracks in games that already own their physics world.
    pub fn animation_frame(&self, frame: u32, playback: bool) -> Result<Vec<f32>> {
        self.validate()?;
        let mut sample = self.clone();
        for node in &mut sample.nodes {
            if let Some(track) = &node.components.timeline {
                node.transform = track.sample(node.transform, frame.into(), playback);
            }
        }
        sample.render_layout()
    }
}
