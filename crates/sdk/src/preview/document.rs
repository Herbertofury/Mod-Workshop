//! Explicit project previews. Only a disposable, validated input can reach the editor CLI.
use super::*;
use crate::{
    tools::{Workstation, app_command},
    worker::supervise,
};
use std::{
    io::Read,
    process::Stdio,
    time::{Duration, Instant},
};

fn image(path: &Path) -> Result<Media> {
    let m = path.symlink_metadata().map_err(msg)?;
    if !m.is_file() || m.len() > 48 << 20 {
        return Err("Missing or oversized project preview".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(msg)?
        .take((48 << 20) + 1)
        .read_to_end(&mut bytes)
        .map_err(msg)?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.len() as u64 != m.len() {
        return Err("Project preview is not a stable PNG".into());
    }
    Media::decode(bytes, "png")
}

impl Media {
    pub fn document(ext: &str) -> bool {
        matches!(ext, "pcraft" | "tcraft")
    }
    pub fn load_document(lib: &Library, a: &Asset, tools: &Workstation) -> Result<Self> {
        Self::load_document_view(lib, a, tools, 0.52, 0.32, false)
    }
    /// Request an isolated rendering from the document engine. Camera angles use radians.
    /// PhotoCraft returns the stored composite when available, otherwise a flattened image.
    pub fn load_document_view(
        lib: &Library,
        a: &Asset,
        tools: &Workstation,
        yaw: f32,
        pitch: f32,
        uv: bool,
    ) -> Result<Self> {
        if !Self::document(&a.format) || !yaw.is_finite() || !pitch.is_finite() {
            return Err("Unsupported document or camera".into());
        }
        let (dir, input) = lib.document_preview_input(a).map_err(msg)?;
        if input.extension().is_some_and(|v| v == "png") {
            let media = image(&input)?;
            let _ = super::remember(lib, a, &media);
            return Ok(media);
        }
        let texture = input.extension().is_some_and(|v| v == "tcraft");
        let id = if texture {
            "texturecraft"
        } else {
            "photocraft"
        };
        let tool = tools.tool(id)?.checked(false)?;
        // Request an explicit backend. Some Windows systems stall during automatic adapter
        // selection. The second attempt is independent and receives a distinct output path.
        let choices: &[&str] = if !texture {
            &["composite"]
        } else if uv {
            &["vulkan", "gl"]
        } else {
            &["vulkan", "cpu"]
        };
        let mut reason = String::new();
        for &choice in choices {
            let mut command = app_command(&tool);
            let output = dir.path().join(format!("render-{choice}.png"));
            // Keep the Windows profile root stable for the graphics driver. Redirect the editor's
            // settings, data and temporary folders for this process only.
            for variable in [
                "TEMP",
                "TMP",
                "APPDATA",
                "LOCALAPPDATA",
                "HOME",
                "XDG_CONFIG_HOME",
                "XDG_DATA_HOME",
                "XDG_CACHE_HOME",
            ] {
                command.env(variable, dir.path());
            }
            if texture {
                let azimuth = yaw.rem_euclid(std::f32::consts::TAU).to_degrees();
                let elevation = pitch.clamp(-1.55, 1.55).to_degrees();
                command
                    .args([
                        "--no-prefs",
                        "--threads",
                        "2",
                        "--cache-budget-mib",
                        "256",
                        "--open-limit-gib",
                        "1",
                        "render",
                        "--size",
                        "640x640",
                        "--view",
                        if uv { "uv" } else { "3d" },
                    ])
                    .arg(format!("--yaw={azimuth:.5}"))
                    .arg(format!("--pitch={elevation:.5}"));
                if choice == "cpu" {
                    command.args(["--cpu", "--samples", "4", "--bounces", "2"]);
                } else {
                    command.env("WGPU_BACKEND", choice);
                }
            } else {
                command.arg("convert");
            }
            let mut child = command
                .arg(&input)
                .arg(&output)
                .current_dir(dir.path())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .and_then(supervise)
                .map_err(msg)?;
            let timeout = if choice == "vulkan" { 12 } else { 24 };
            let deadline = Instant::now() + Duration::from_secs(timeout);
            loop {
                if let Some(code) = child.try_wait().map_err(msg)? {
                    if code.success() {
                        drop(child);
                        let media = image(&output)?;
                        if !uv {
                            let _ = super::remember(lib, a, &media);
                        }
                        return Ok(media);
                    }
                    reason = format!("{id} could not render the project ({code})");
                    break;
                }
                if Instant::now() >= deadline {
                    reason = format!("{id} exceeded the preview deadline");
                    break;
                }
                std::thread::sleep(Duration::from_millis(25))
            }
            drop(child);
        }
        Err(reason)
    }
}
