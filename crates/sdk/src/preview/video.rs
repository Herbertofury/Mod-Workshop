//! Explicit, local-only video inspection. The checked program receives an already verified,
//! seekable descriptor. It never sees an input pathname, manifest URL or output directory.
use super::*;
use crate::{
    tools::{Workstation, app_command},
    worker::supervise,
};
use image::RgbaImage;
use std::{
    io::{Read, Seek},
    process::Stdio,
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
pub(super) fn frames(
    lib: &Library,
    a: &Asset,
    tools: &Workstation,
    start: f32,
) -> Result<Vec<RgbaImage>> {
    if !start.is_finite()
        || !(0.0..=86400.).contains(&start)
        || a.bytes > MAX_FILE
        || demuxer(&a.format).is_none()
    {
        return Err("Unsupported video, offset or file larger than 512 MiB".into());
    }
    let a = lib.verify(&a.id).map_err(msg)?;
    let demuxer = demuxer(&a.format).ok_or("Not a local video")?;
    if a.bytes > MAX_FILE {
        return Err("Video exceeds the preview budget".into());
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
        return Err("Video changed before preview".into());
    }
    input.rewind().map_err(msg)?;
    let tool = tools.tool("ffmpeg")?;
    let mut command = app_command(&tool.checked(false)?);
    command.env_remove("FFREPORT").args([
        "-nostdin",
        "-loglevel",
        "error",
        "-xerror",
        "-max_alloc",
        "134217728",
        "-max_pixels",
        "33554432",
        "-filter_threads",
        "1",
        "-threads",
        "2",
        "-protocol_whitelist",
        "fd",
        "-f",
        demuxer,
    ]);
    if demuxer == "mov" {
        command.args(["-enable_drefs", "0", "-use_absolute_path", "0"]);
    }
    if start > 0. {
        command.arg("-ss").arg(format!("{start:.6}"));
    }
    let mut child=command.args([
        "-i","fd:","-map","0:V:0","-an","-sn","-dn",
        "-vf","fps=15,scale=512:288:force_original_aspect_ratio=decrease:force_divisible_by=2:reset_sar=1,pad=512:288:(ow-iw)/2:(oh-ih)/2:color=black",
        "-frames:v","90","-pix_fmt","rgba","-threads","1",
        "-f","rawvideo","-protocol_whitelist","pipe","pipe:1"
    ]).stdin(Stdio::from(input)).stdout(Stdio::piped()).stderr(Stdio::null())
      .spawn().and_then(supervise).map_err(msg)?;
    let mut output = child.stdout.take().ok_or("No video preview stream")?;
    // One bounded reader avoids deadlocking the child while the supervisor checks the deadline.
    let reader = std::thread::spawn(move || -> Result<Vec<RgbaImage>> {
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
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(code) = child.try_wait().map_err(msg)? {
            break code;
        }
        if Instant::now() >= deadline {
            return Err("Video preview timed out".into());
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let result = reader.join().map_err(|_| "Video preview worker stopped")?;
    if !status.success() {
        return Err("The local decoder could not read this video".into());
    }
    result
}
