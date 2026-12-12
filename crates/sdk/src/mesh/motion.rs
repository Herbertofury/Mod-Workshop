//! Sample glTF TRS and morph animation in seconds. Rest matrices are kept exact.
use super::*;
use glam::Quat;
#[derive(Clone, Debug)]
pub(super) struct Pose {
    matrix: Option<Mat4>,
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
    pub weights: Vec<f32>,
}
fn unit(q: [f32; 4]) -> Result<Quat> {
    let q = Quat::from_array(q);
    if !q.is_finite() || !(1e-10..=1e10).contains(&q.length_squared()) {
        return Err("Invalid rotation".into());
    }
    Ok(q.normalize())
}
impl Pose {
    pub fn read(node: &Value, mesh: &Value) -> Result<Self> {
        let matrix = node
            .get("matrix")
            .map(|v| array(v, [0.; 16]).map(|m| Mat4::from_cols_array(&m)))
            .transpose()?;
        let weights = node
            .get("weights")
            .unwrap_or(&mesh["weights"])
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if weights.len() > 256 {
            return Err("Too many node weights".into());
        }
        let weights = weights
            .iter()
            .map(|x| {
                x.as_f64()
                    .map(|v| v as f32)
                    .filter(|n| n.is_finite())
                    .ok_or("Invalid morph weight")
            })
            .collect::<std::result::Result<_, _>>()
            .map_err(msg)?;
        Ok(Self {
            matrix,
            weights,
            translation: Vec3::from_array(array(&node["translation"], [0.; 3])?),
            rotation: unit(array(&node["rotation"], [0., 0., 0., 1.])?)?,
            scale: Vec3::from_array(array(&node["scale"], [1.; 3])?),
        })
    }
    pub fn matrix(&self) -> Mat4 {
        self.matrix.unwrap_or_else(|| {
            Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
        })
    }
}
#[derive(Clone, Copy)]
enum Path {
    Translation,
    Rotation,
    Scale,
    Weights,
}
#[derive(Clone, Copy, PartialEq)]
enum Method {
    Linear,
    Step,
    Cubic,
}

pub(super) struct Track {
    path: Path,
    method: Method,
    node: usize,
    times: Vec<f32>,
    values: Vec<f32>,
    width: usize,
}

pub(super) fn tracks(
    input: &Source<'_>,
    node_count: usize,
) -> Result<(Vec<Clip>, Vec<Vec<Track>>)> {
    let mut clips = Vec::new();
    let mut groups = Vec::new();
    let mut left = 65536usize;
    for anim in input.doc["animations"].as_array().into_iter().flatten() {
        if clips.len() >= 1024 {
            return Err("Too many animation clips".into());
        }
        let mut duration = 0f32;
        let mut group = vec![];
        for channel in anim["channels"]
            .as_array()
            .ok_or("Missing animation channels")?
        {
            left = left.checked_sub(1).ok_or("Too many animation channels")?;
            let target = &channel["target"];
            let path = match target["path"].as_str() {
                Some("translation") => Path::Translation,
                Some("rotation") => Path::Rotation,
                Some("scale") => Path::Scale,
                Some("weights") => Path::Weights,
                _ => continue,
            };
            let node = number(&target["node"])?;
            if node >= node_count {
                return Err("Missing animated node".into());
            }
            let sampler = &anim["samplers"][number(&channel["sampler"])?];
            let method = match sampler["interpolation"].as_str().unwrap_or("LINEAR") {
                "STEP" => Method::Step,
                "LINEAR" => Method::Linear,
                "CUBICSPLINE" => Method::Cubic,
                _ => return Err("Unknown animation interpolation".into()),
            };
            let times = input.values::<1>(&sampler["input"])?.into_flattened();
            if times[0] < 0.
                || times.windows(2).any(|w| w[0] >= w[1])
                || (method == Method::Cubic && times.len() < 2)
            {
                return Err("Invalid animation key times".into());
            }
            let keys = times.len() * if method == Method::Cubic { 3 } else { 1 };
            let out = &sampler["output"];
            let values = match path {
                Path::Translation | Path::Scale => input.values::<3>(out)?.into_flattened(),
                Path::Rotation => input.values::<4>(out)?.into_flattened(),
                Path::Weights => input.values::<1>(out)?.into_flattened(),
            };
            let width = values.len() / keys;
            if !values.len().is_multiple_of(keys)
                || !match path {
                    Path::Translation | Path::Scale => width == 3,
                    Path::Rotation => width == 4,
                    Path::Weights => (1..=256).contains(&width),
                }
            {
                return Err("Animation output size mismatch".into());
            }
            duration = duration.max(*times.last().ok_or("Missing key time")?);
            group.push(Track {
                path,
                node,
                method,
                times,
                values,
                width,
            });
        }
        if !group.is_empty() {
            clips.push(Clip {
                name: anim["name"]
                    .as_str()
                    .map(|s| s.chars().take(128).collect())
                    .unwrap_or_else(|| format!("Clip {}", clips.len() + 1)),
                duration,
            });
            groups.push(group);
        }
    }
    Ok((clips, groups))
}
impl Track {
    pub fn sample(&self, time: f32, poses: &mut [Pose]) -> Result<()> {
        // Key lookup clamps to endpoints, so a seek to duration displays the final pose.
        let a = self.times.partition_point(|&t| t <= time).saturating_sub(1);
        let b = (a + 1).min(self.times.len() - 1);
        let dt = self.times[b] - self.times[a];
        let t = if a == b || self.method == Method::Step {
            0.
        } else {
            ((time - self.times[a]) / dt).clamp(0., 1.)
        };
        let p = &mut poses[self.node];
        if !matches!(self.path, Path::Weights) && p.matrix.is_some() {
            return Err("Animated node uses a fixed matrix".into());
        }
        if matches!(self.path, Path::Rotation) && self.method != Method::Cubic {
            let q = |idx| unit(self.values[idx * 4..idx * 4 + 4].try_into().unwrap());
            p.rotation = q(a)?.slerp(q(b)?, t);
            return Ok(());
        }
        let w = self.width;
        let value = |j: usize| {
            if self.method == Method::Cubic {
                let i = (a * 3 + 1) * w + j;
                let k = (b * 3 + 1) * w + j;
                let u = t * t;
                let v = u * t;
                (2. * v - 3. * u + 1.) * self.values[i]
                    + (v - 2. * u + t) * dt * self.values[i + w]
                    + (-2. * v + 3. * u) * self.values[k]
                    + (v - u) * dt * self.values[k - w]
            } else {
                self.values[a * w + j] * (1. - t) + self.values[b * w + j] * t
            }
        };
        match self.path {
            Path::Translation => p.translation = Vec3::from_array(std::array::from_fn(value)),
            Path::Rotation => p.rotation = unit(std::array::from_fn(value))?,
            Path::Scale => p.scale = Vec3::from_array(std::array::from_fn(value)),
            Path::Weights => p.weights = (0..w).map(value).collect(),
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_clamps_endpoints_and_uses_author_tangents() {
        let mut pose = [Pose::read(&Value::Null, &Value::Null).unwrap()];
        let mut t = Track {
            path: Path::Weights,
            method: Method::Cubic,
            node: 0,
            times: vec![1., 3.],
            values: vec![0., 0., 2., 0., 1., 0.],
            width: 1,
        };
        for (time, expected) in [(0., 0.), (2., 1.), (4., 1.)] {
            t.sample(time, &mut pose).unwrap();
            assert_eq!(pose[0].weights, [expected]);
        }
        t.method = Method::Step;
        t.values = vec![0., 1.];
        t.sample(2.5, &mut pose).unwrap();
        assert_eq!(pose[0].weights, [0.]);
        t.method = Method::Linear;
        t.sample(2.5, &mut pose).unwrap();
        assert_eq!(pose[0].weights, [0.75]);
    }
}
