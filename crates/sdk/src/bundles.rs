//! Immutable CLI-Hub preview-bundle/v1 captures from verified local assets.
//! An artifact points only to a generated preview. Sidecars, private notes,
//! other library records and machine-specific source paths stay out of it.
use super::*;
use image::RgbaImage;
use sha2::{Digest, Sha256};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
const PROTOCOL: &str = "preview-bundle/v1";
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn result(dir: &Path, manifest: Value) -> Value {
    json!({"_bundle_dir":dir,"_manifest_path":dir.join("manifest.json"),"summary_path":dir.join("summary.json"),"manifest":manifest})
}
fn regular(p: &Path) -> Result<Vec<u8>> {
    let meta = p.symlink_metadata().map_err(msg)?;
    if !meta.is_file() || meta.len() > 8 << 20 {
        return Err("Unexpected preview file".into());
    }
    fs::read(p).map_err(msg)
}
fn validate(dir: &Path, id: &str, fp: &str) -> Result<Value> {
    let data: Value = serde_json::from_slice(&regular(&dir.join("manifest.json"))?).map_err(msg)?;
    if data["protocol_version"] != PROTOCOL
        || data["source"]["project_fingerprint"] != fp
        || data["bundle_id"] != id
    {
        return Err("Wrong preview identity".into());
    }
    let _ = regular(&dir.join("summary.json"))?;
    let parts = data["artifacts"]
        .as_array()
        .ok_or("Missing preview artifacts")?;
    if parts.is_empty() || parts.len() > 8 {
        return Err("Invalid preview artifact count".into());
    }
    for part in parts {
        let path = part["path"].as_str().ok_or("Invalid artifact path")?;
        let stem = path
            .strip_prefix("artifacts/")
            .and_then(|s| s.strip_suffix(".png"))
            .ok_or("Unsupported artifact")?;
        if stem.is_empty() || !stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err("Unexpected preview name".into());
        }
        let bytes = regular(&dir.join(path))?;
        if part["sha256"] != digest(&bytes) {
            return Err("Preview artifact differs from manifest".into());
        }
    }
    Ok(result(dir, data))
}
fn frame(lib: &Library, a: &Asset) -> Result<RgbaImage> {
    let data = regular(&preview::local(lib.root(), a)?)?;
    let image = image::load_from_memory_with_format(&data, image::ImageFormat::Png).map_err(msg)?;
    Ok(image.into_rgba8())
}
fn artifact(dir: &Path, key: &str, role: &str, caption: &str, pixels: &RgbaImage) -> Result<Value> {
    let rel = format!("artifacts/{key}.png");
    let file = dir.join(&rel);
    pixels.save(&file).map_err(msg)?;
    let bytes = regular(&file)?;
    Ok(
        json!({"artifact_id":key,"role":role,"kind":"image","label":caption,"media_type":"image/png","path":rel,"width":pixels.width(),"height":pixels.height(),"bytes":bytes.len(),"sha256":digest(&bytes)}),
    )
}
pub fn recipes() -> Value {
    json!([
     {"recipe":"quick","kind":"capture","produces":"One local thumbnail or waveform"},
     {"recipe":"orbit","kind":"capture","produces":"Four Direct3D 12 views of static geometry"},
     {"recipe":"compare","kind":"diff","produces":"Two original previews and a per-channel difference for matching dimensions"}
    ])
}
pub fn publish(
    lib: &Library,
    ids: &[String],
    recipe: &str,
    output: &Path,
    latest: bool,
) -> Result<Value> {
    if !matches!((recipe, ids.len()), ("quick" | "orbit", 1) | ("compare", 2)) {
        return Err("Choose quick or orbit with one asset, or compare with two".into());
    }
    let items = ids
        .iter()
        .map(|id| lib.verify(id).map_err(msg))
        .collect::<Result<Vec<_>>>()?;
    let inputs=items.iter().map(|a|json!({"id":a.id,"sha256":a.sha256,"dependencies":a.dependencies.iter().map(|d|&d.sha256).collect::<Vec<_>>()})).collect::<Vec<_>>();
    let hash =
        digest(&serde_json::to_vec(&(PROTOCOL, VERSION, 1u32, recipe, &inputs)).map_err(msg)?);
    let id = format!("{recipe}-{hash}");
    let fp = format!("sha256:{hash}");
    let parent = std::path::absolute(output).map_err(msg)?;
    let directory = parent.join(&id);
    if latest || directory.exists() {
        return validate(&directory, &id, &fp);
    }
    fs::create_dir_all(&parent).map_err(msg)?;
    let stage = tempfile::Builder::new()
        .prefix(".preview-")
        .tempdir_in(&parent)
        .map_err(msg)?;
    let dir = stage.path();
    fs::create_dir(dir.join("artifacts")).map_err(msg)?;
    let mut artifacts = vec![];
    let mut warnings = vec![];
    let mut metrics = json!({});
    if items.iter().any(|a| mesh::Model::supports(&a.format)) {
        warnings.push("Static geometry, flat shading, fixed studio lights. Check textures, pose and animation in the source editor.")
    }
    match recipe {
        "orbit" => {
            let model = mesh::Model::load(lib, &items[0])?;
            metrics["triangles"] = json!(model.triangles);
            for i in 0..4 {
                let frame = model.render(
                    0.52 + i as f32 * std::f32::consts::FRAC_PI_2,
                    0.32,
                    1.48,
                    false,
                )?;
                artifacts.push(artifact(
                    dir,
                    &format!("angle-{i}"),
                    if i == 0 { "hero" } else { "gallery" },
                    &format!("Orbit {}°", i * 90),
                    &frame,
                )?)
            }
        }
        "quick" => artifacts.push(artifact(
            dir,
            "hero",
            "hero",
            "Local preview",
            &frame(lib, &items[0])?,
        )?),
        "compare" => {
            let a = frame(lib, &items[0])?;
            let b = frame(lib, &items[1])?;
            artifacts.push(artifact(dir, "left", "before", "Left preview", &a)?);
            artifacts.push(artifact(dir, "right", "after", "Right preview", &b)?);
            if a.dimensions() == b.dimensions() {
                let mut diff = RgbaImage::new(a.width(), a.height());
                let mut changed = 0u64;
                for ((left, right), out) in a.pixels().zip(b.pixels()).zip(diff.pixels_mut()) {
                    if left != right {
                        changed += 1
                    }
                    *out = image::Rgba([
                        left[0].abs_diff(right[0]),
                        left[1].abs_diff(right[1]),
                        left[2].abs_diff(right[2]),
                        255,
                    ]);
                }
                metrics["changed_preview_pixels"] = json!(changed);
                artifacts.push(artifact(
                    dir,
                    "difference",
                    "diff",
                    "Absolute RGB difference",
                    &diff,
                )?)
            } else {
                warnings
                    .push("Preview dimensions differ. No resizing or pixel difference was applied.")
            }
        }
        _ => unreachable!(),
    }
    let now = OffsetDateTime::now_utc().format(&Rfc3339).map_err(msg)?;
    let manifest = json!({"protocol_version":PROTOCOL,"bundle_id":id,"bundle_kind":if recipe=="compare"{"diff"}else{"capture"},"software":"mod-workshop","recipe":recipe,"status":if warnings.is_empty(){"ok"}else{"partial"},"created_at":now,
 "generator":{"entry_point":"mw","harness_version":VERSION,"command":format!("mw preview {} {}",if recipe=="compare"{"diff"}else{"capture"},ids.join(" ")),"backend":"mw-sdk"},
 "source":{"project_fingerprint":fp,"inputs":inputs},"artifacts":artifacts,"summary_path":"summary.json","warnings":warnings,"metrics":metrics});
    save_json(&dir.join("summary.json"),&json!({"headline":format!("Mod Workshop · {recipe}"),"facts":{"artifacts":artifacts.len(),"metrics":metrics},"warnings":warnings})).map_err(msg)?;
    save_json(&dir.join("manifest.json"), &manifest).map_err(msg)?;
    if let Err(e) = fs::rename(dir, &directory)
        && !directory.exists()
    {
        return Err(msg(e));
    }
    validate(&directory, &id, &fp)
}
