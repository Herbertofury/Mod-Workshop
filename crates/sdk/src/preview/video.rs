//! Explicit local video inspection and audio playback. Checked programs receive
//! verified seekable descriptors, never asset paths, URLs or output directories.
mod playback;

use super::*;
use crate::{
    tools::{Workstation, app_command},
    worker::{Worker, supervise},
};
use image::RgbaImage;
use std::{
    io::{Read, Seek},
    process::{ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

pub(super) const RATE: f32 = 15.;
const MAX_FRAMES: usize = 90;
const WIDTH: u32 = 512;
const HEIGHT: u32 = 288;
const FRAME_BYTES: usize = (WIDTH * HEIGHT * 4) as usize;
const MAX_FILE: u64 = 512 << 20;
pub(super) fn demuxer(ext: &str) -> Option<&'static str> {
    match ext {
        "mp4" | "mov" | "m4v" => Some("mov"),
        "webm" | "mkv" => Some("matroska"),
        "avi" => Some("avi"),
        _ => None,
    }
}
fn verified_input(lib: &Library, selected: &Asset, start: f32, limit: u64) -> Result<fs::File> {
    if !start.is_finite() || !(0.0..=86400.).contains(&start) {
        return Err("Media preview requires an offset from 0 to 86400 seconds".into());
    }
    if !(1..=limit).contains(&selected.bytes) {
        return Err(format!(
            "Expected a nonempty media file up to {} MiB",
            limit >> 20
        ));
    }
    let a = lib.verify(&selected.id).map_err(msg)?;
    if a.format != selected.format || a.sha256 != selected.sha256 || a.bytes != selected.bytes {
        return Err("Media changed since selection".into());
    }
    let path = lib.path(&a).map_err(msg)?;
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let mut input = options.open(path).map_err(msg)?;
    let mut sha = Sha256::new();
    let n = io::copy(
        &mut std::io::Read::by_ref(&mut input).take(a.bytes + 1),
        &mut sha,
    )
    .map_err(msg)?;
    if n != a.bytes || format!("{:x}", sha.finalize()) != a.sha256 {
        return Err("Media changed before preview".into());
    }
    input.rewind().map_err(msg)?;
    Ok(input)
}

fn decoder(tools: &Workstation, tool: &str, demuxer: &str) -> Result<Command> {
    let mut command = app_command(&tools.tool(tool)?.checked(false)?);
    command.env_remove("FFREPORT").args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-max_alloc",
        "134217728",
        "-max_pixels",
        "33554432",
        "-threads",
        "2",
        "-max_streams",
        "32",
        "-protocol_whitelist",
        "fd",
        "-f",
        demuxer,
    ]);
    if demuxer == "mov" {
        command.args(["-enable_drefs", "0", "-use_absolute_path", "0"]);
    }
    command.stderr(Stdio::null());
    Ok(command)
}

// Drain a bounded response while polling for a stalled decoder. Dropping the
// supervisor closes the pipe and stops the process on timeout or error.
fn collect<T: Send + 'static>(
    mut child: Worker,
    budget: Duration,
    read: impl FnOnce(ChildStdout) -> Result<T> + Send + 'static,
) -> Result<T> {
    let output = child.stdout.take().ok_or("No media preview stream")?;
    let reader = std::thread::spawn(move || read(output));
    let deadline = Instant::now() + budget;
    let status = loop {
        if let Some(code) = child.try_wait().map_err(msg)? {
            break code;
        }
        if Instant::now() >= deadline {
            return Err("Media preview timed out".into());
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let result = reader.join().map_err(|_| "Media preview worker stopped")?;
    if !status.success() {
        return Err("The local decoder could not read this media".into());
    }
    result
}

pub(super) fn frames(
    lib: &Library,
    a: &Asset,
    tools: &Workstation,
    start: f32,
) -> Result<Vec<RgbaImage>> {
    let format = demuxer(&a.format).ok_or("Not a local video")?;
    let input = verified_input(lib, a, start, MAX_FILE)?;
    let mut command = decoder(tools, "ffmpeg", format)?;
    command.args(["-nostdin", "-xerror", "-filter_threads", "1"]);
    if start > 0. {
        command.arg("-ss").arg(format!("{start:.6}"));
    }
    let child=command.args([
        "-i","fd:","-map","0:V:0","-an","-sn","-dn",
        "-vf","fps=15,scale=512:288:force_original_aspect_ratio=decrease:force_divisible_by=2:reset_sar=1,pad=512:288:(ow-iw)/2:(oh-ih)/2:color=black",
        "-frames:v","90","-pix_fmt","rgba","-threads","1",
        "-f","rawvideo","-protocol_whitelist","pipe","pipe:1"
    ]).stdin(Stdio::from(input)).stdout(Stdio::piped())
      .spawn().and_then(supervise).map_err(msg)?;
    collect(child, Duration::from_secs(20), |mut output| {
        let mut frames = Vec::new();
        for _ in 0..MAX_FRAMES {
            let mut data = vec![0; FRAME_BYTES];
            if output.read(&mut data[..1]).map_err(msg)? == 0 {
                break;
            }
            output
                .read_exact(&mut data[1..])
                .map_err(|_| "Truncated video preview")?;
            frames.push(RgbaImage::from_raw(WIDTH, HEIGHT, data).ok_or("Invalid video frame")?)
        }
        if frames.is_empty() {
            return Err("No frames at the requested video offset".into());
        }
        Ok(frames)
    })
}
