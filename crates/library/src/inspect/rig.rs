//! Armature and motion facts derived from declarations, without running a scene.
use crate::{bad, disk::regular};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, BufRead, BufReader, Read},
    path::Path,
};

fn name(v: &Value) -> Option<&str> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
}
fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn len(v: &Value) -> usize {
    v.as_object().map_or_else(|| items(v).len(), |o| o.len())
}
fn at<'a>(array: &'a Value, index: &Value) -> Option<&'a Value> {
    items(array).get(usize::try_from(index.as_u64()?).ok()?)
}

pub(super) fn gltf(doc: &Value, out: &mut Value, vrm: bool) {
    let mut clips = Vec::new();
    for a in items(&doc["animations"]).iter().take(512) {
        let (mut start, mut end) = (None::<f64>, None::<f64>);
        let mut samples = 0u64;
        let mut interpolation = BTreeSet::new();
        for sampler in items(&a["samplers"]) {
            if let Some(input) = at(&doc["accessors"], &sampler["input"]) {
                if let Some(t) = input["min"][0].as_f64() {
                    start = Some(start.map_or(t, |v| v.min(t)))
                }
                if let Some(t) = input["max"][0].as_f64() {
                    end = Some(end.map_or(t, |v| v.max(t)))
                }
                samples = samples.saturating_add(input["count"].as_u64().unwrap_or_default());
            }
            if let Some(mode) = name(&sampler["interpolation"]) {
                if interpolation.len() < 8 {
                    interpolation.insert(mode);
                }
            } else {
                interpolation.insert("LINEAR");
            }
        }
        let channels = items(&a["channels"]);
        let tracks = channels
            .iter()
            .filter_map(|c| name(&c["target"]["path"]))
            .filter(|path| {
                matches!(
                    *path,
                    "translation" | "rotation" | "scale" | "weights" | "pointer"
                )
            })
            .collect::<BTreeSet<_>>();
        let duration = start
            .zip(end)
            .map(|(s, e)| e - s)
            .filter(|v| v.is_finite() && *v >= 0.);
        clips.push(json!({"name":name(&a["name"]),"start_seconds":start,"end_seconds":end,"duration_seconds":duration,
            "channels":channels.len(),"tracks":tracks,"interpolation":interpolation,"sampler_keys":samples}));
    }
    out["animations"] = json!(len(&doc["animations"]));
    out["clips_truncated"] = json!(len(&doc["animations"]) > clips.len());
    out["clips"] = Value::Array(clips);
    let joint_names = items(&doc["skins"])
        .iter()
        .flat_map(|s| items(&s["joints"]))
        .filter_map(|j| name(&at(&doc["nodes"], j)?["name"]))
        .take(512)
        .collect::<BTreeSet<_>>();
    if !joint_names.is_empty() {
        out["joint_names"] = json!(joint_names);
    }
    let extensions = items(&doc["extensionsUsed"])
        .iter()
        .filter_map(name)
        .take(128)
        .collect::<BTreeSet<_>>();
    if !extensions.is_empty() {
        out["extensions_used"] = json!(extensions);
    }
    if let Some(generator) = name(&doc["asset"]["generator"]) {
        out["generator"] = json!(generator);
    }
    let ext = &doc["extensions"];
    let (v, modern) = if ext["VRMC_vrm"].is_object() {
        (&ext["VRMC_vrm"], true)
    } else if ext["VRM"].is_object() {
        (&ext["VRM"], false)
    } else {
        if vrm {
            out["inspection_note"] =
                json!("glTF container without a recognized VRM avatar extension");
        }
        return;
    };
    let meta = &v["meta"];
    let bones = &v["humanoid"]["humanBones"];
    let overrides = if modern {
        len(&v["expressions"]["preset"]) + len(&v["expressions"]["custom"])
    } else {
        len(&v["blendShapeMaster"]["blendShapeGroups"])
    };
    let springs = if modern {
        len(&ext["VRMC_springBone"]["springs"])
    } else {
        len(&v["secondaryAnimation"]["boneGroups"])
    };
    out["vrm"] = json!({"extension":if modern{"VRMC_vrm"}else{"VRM"},"spec_version":name(&v["specVersion"]),
        "name":name(&meta[if modern{"name"}else{"title"}]),"version":name(&meta["version"]),
        "author_count":if modern{len(&meta["authors"])}else{usize::from(name(&meta["author"]).is_some())},
        "humanoid_bones":len(bones),"expressions":overrides,"spring_groups":springs,
        "license_name":name(&meta["licenseName"]),"avatar_permission":name(&meta[if modern{"avatarPermission"}else{"allowedUserName"}]),
        "commercial_usage":name(&meta[if modern{"commercialUsage"}else{"commercialUssageName"}]),
        "redistribution_declared":meta["allowRedistribution"].as_bool()});
    if modern {
        out["vrm"]["modification"] = json!(name(&meta["modification"]).unwrap_or("prohibited"));
    }
}

pub(super) fn bvh(path: &Path) -> io::Result<Value> {
    let mut input = BufReader::new(regular(path)?).take(16 << 20);
    let mut buf = String::new();
    let mut names = Vec::new();
    let mut bones = 0;
    let mut levels = 0i32;
    let mut depth = 0;
    let mut channels = 0usize;
    let mut motion = false;
    let mut frames = None;
    let mut first = true;
    loop {
        buf.clear();
        let n = input.by_ref().take(65536).read_line(&mut buf)?;
        if n == 0 || n == 65536 {
            return Err(bad("invalid or excessive BVH header"));
        }
        let row = buf.trim();
        if row.is_empty() {
            continue;
        }
        if first {
            first = false;
            if row != "HIERARCHY" {
                return Err(bad("missing BVH hierarchy"));
            }
            continue;
        }
        if motion {
            if let Some(number) = row.strip_prefix("Frames:") {
                frames = number.trim().parse::<u32>().ok();
            } else if let Some(seconds) = row.strip_prefix("Frame Time:") {
                let seconds = seconds
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && (1e-9..=3600.).contains(s))
                    .ok_or_else(|| bad("invalid BVH frame duration"))?;
                let count = frames.ok_or_else(|| bad("missing BVH frame count"))?;
                return Ok(
                    json!({"inspection":"BVH hierarchy and declared motion timing","bones":bones,"joint_names":names,"hierarchy_depth":depth,
                    "motion_channels":channels,"frames":count,"animations":1,"fps":1./seconds,"frame_seconds":seconds,
                    "duration_ms":(f64::from(count)*seconds*1000.).round() as u64}),
                );
            } else {
                return Err(bad("unexpected BVH motion declaration"));
            }
        } else {
            let mut parts = row.split_whitespace();
            match parts.next().unwrap_or_default() {
                "JOINT" | "ROOT" => {
                    if let Some(label) = parts.next()
                        && names.len() < 512
                        && label.len() < 256
                    {
                        names.push(label.to_owned());
                    }
                    bones += 1;
                }
                "CHANNELS" => {
                    let n = parts
                        .next()
                        .and_then(|x| x.parse::<usize>().ok())
                        .ok_or_else(|| bad("invalid BVH channel count"))?;
                    if n > 32 || parts.count() != n {
                        return Err(bad("BVH channel count mismatch"));
                    }
                    channels += n;
                }
                "MOTION" if bones > 0 && channels > 0 && levels == 0 => motion = true,
                _ => {}
            }
            levels += row.matches('{').count() as i32 - row.matches('}').count() as i32;
            if !(0..=4096).contains(&levels) {
                return Err(bad("invalid BVH hierarchy nesting"));
            }
            depth = depth.max(levels);
        }
    }
}
