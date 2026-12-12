//! Audio follows an absolute media timeline, independently of the six-second
//! picture buffers. Stop, pause and discontinuous seeks drop the supervisor.
use super::*;

const MAX_AUDIO: u64 = 128 << 20;
const RATE_HZ: u32 = 48_000;
const MAX_PROBE: u64 = 16 << 10;

fn audio_format(ext: &str) -> Option<&'static str> {
    match ext {
        "wav" | "wave" => Some("wav"),
        "ogg" | "oga" | "opus" => Some("ogg"),
        "mp3" => Some("mp3"),
        "aiff" | "aif" => Some("aiff"),
        "flac" => Some("flac"),
        "aac" => Some("aac"),
        "m4a" => Some("mov"),
        _ => demuxer(ext),
    }
}

// Read only numeric audio properties. The inherited input file and its clone
// share one seek position, so rewind the same verified handle after probing.
fn probe(input: &mut fs::File, tools: &Workstation, format: &str) -> Result<Value> {
    let child = decoder(tools, "ffprobe", format)?
        .args([
            "-select_streams",
            "a:0",
            "-show_entries",
            "format=start_time,duration:stream=sample_rate,channels,start_time,duration",
            "-of",
            "json",
            "-i",
            "fd:",
        ])
        .stdin(Stdio::from(input.try_clone().map_err(msg)?))
        .stdout(Stdio::piped())
        .spawn()
        .and_then(supervise)
        .map_err(msg)?;
    let report = collect(child, Duration::from_secs(5), |output| {
        let mut bytes = Vec::new();
        output
            .take(MAX_PROBE + 1)
            .read_to_end(&mut bytes)
            .map_err(msg)?;
        if bytes.len() as u64 > MAX_PROBE {
            return Err("Audio stream description exceeds the preview budget".into());
        }
        serde_json::from_slice(&bytes).map_err(|_| "Invalid audio stream description".into())
    })?;
    input.rewind().map_err(msg)?;
    Ok(report)
}

fn seconds(value: &Value) -> Result<Option<f64>> {
    if value.is_null() || value == "N/A" {
        return Ok(None);
    }
    let n = value
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|t| t.is_finite() && t.abs() <= 604800.)
        .ok_or("Invalid audio timestamp")?;
    Ok(Some(n))
}

fn filters(report: &Value, start: f32) -> Result<String> {
    let audio = report["streams"]
        .as_array()
        .and_then(|a| a.first())
        .ok_or(Media::NO_AUDIO)?;
    let rate = audio["sample_rate"]
        .as_str()
        .and_then(|s| s.parse::<u32>().ok());
    if !matches!(rate, Some(1000..=384000)) || !matches!(audio["channels"].as_u64(), Some(1..=8)) {
        return Err("Unsupported audio channel layout or sample rate".into());
    }
    let origin = seconds(&report["format"]["start_time"])?.unwrap_or_default();
    let first = seconds(&audio["start_time"])?.unwrap_or(origin);
    let seek = f64::from(start);
    let position = origin + seek;
    if seconds(&report["format"]["duration"])?.is_some_and(|d| d > 0. && seek >= d)
        || seconds(&audio["duration"])?.is_some_and(|d| d > 0. && position >= first + d)
    {
        return Err("No audio at the requested media offset".into());
    }
    // FFplay seeks to a nearby keyframe. Discard decoded preroll by source
    // timestamp before resetting the audio clock. Preserve any real leading
    // silence between the selected time and a later-starting audio track.
    let window = Media::AUDIO_WINDOW_SECONDS;
    let delay = (first - position).max(0.);
    if delay > 60. {
        return Err("Audio starts more than a minute ahead. Seek closer to the track".into());
    }
    let mut chain = format!(
        "atrim=start={position:.6}:duration={window},aformat=sample_rates={RATE_HZ}:channel_layouts=stereo,asetpts=N/SR/TB"
    );
    let delay = (delay * f64::from(RATE_HZ)).round() as u32;
    if delay > 0 {
        chain.push_str(&format!(",adelay={delay}S:all=1"));
    }
    // Limit actual output samples even if input timestamps are discontinuous.
    chain.push_str(&format!(",atrim=end_sample={}", window as u32 * RATE_HZ));
    Ok(chain)
}

impl Media {
    /// One continuous audio preview can span 100 consecutive picture windows.
    pub const AUDIO_WINDOW_SECONDS: f32 = 600.;
    pub const NO_AUDIO: &'static str = "No audio track in this media";

    /// Fast local hint. Older records without a track list use the checked probe.
    pub fn has_audio(a: &Asset) -> bool {
        audio_format(&a.format).is_some()
            && a.technical["tracks"]
                .as_array()
                .is_none_or(|tracks| tracks.iter().any(|t| t["kind"] == "audio"))
    }

    /// Start local audio at an absolute media time. Call on a background thread.
    /// Keep the returned worker alive through consecutive visual segments. Drop
    /// it on pause, stop, asset change or before launching a replacement seek.
    pub fn play_audio(lib: &Library, a: &Asset, tools: &Workstation, start: f32) -> Result<Worker> {
        Self::prepare_audio(lib, a, tools, start)?()
    }
    /// Verify a local file and the tools off the UI thread. The returned one-shot
    /// launch is deliberately inert until the caller confirms the selection is current.
    pub fn prepare_audio(
        lib: &Library,
        a: &Asset,
        tools: &Workstation,
        start: f32,
    ) -> Result<impl FnOnce() -> Result<Worker> + Send + use<>> {
        let format = audio_format(&a.format).ok_or("Unsupported local audio or video format")?;
        if !Self::has_audio(a) {
            return Err(Self::NO_AUDIO.into());
        }
        let limit = if Self::video(&a.format) {
            MAX_FILE
        } else {
            MAX_AUDIO
        };
        let mut input = verified_input(lib, a, start, limit)?;
        let filter = filters(&probe(&mut input, tools, format)?, start)?;
        let mut command = decoder(tools, "ffplay", format)?;
        command.args([
            "-nostats",
            "-nodisp",
            "-autoexit",
            "-vn",
            "-sn",
            "-ast",
            "a:0",
            "-t",
            &Self::AUDIO_WINDOW_SECONDS.to_string(),
        ]);
        if start > 0. {
            command.arg("-ss").arg(format!("{start:.6}"));
        }
        command
            .arg("-af")
            .arg(filter)
            .args(["-i", "fd:"])
            .stdin(Stdio::from(input))
            .stdout(Stdio::null());
        Ok(move || command.spawn().and_then(supervise).map_err(msg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_explicit_single_file_formats() {
        for ext in [
            "wav", "wave", "mp3", "flac", "aif", "aiff", "m4a", "aac", "ogg", "oga",
        ] {
            assert!(Media::audio(ext) && audio_format(ext).is_some());
        }
        for ext in ["mkv", "webm", "avi", "mp4", "mov", "m4v"] {
            assert_eq!(audio_format(ext), demuxer(ext));
        }
        for ext in [
            "m3u8", "sdp", "mpd", "concat", "lavfi", "https", "file", "script", "",
        ] {
            assert!(audio_format(ext).is_none());
        }
    }

    #[test]
    fn trim_matches_the_source_clock_and_caps_real_output() {
        let report = json!({
            "format":{"start_time":"2.5","duration":"10"},
            "streams":[{"channels":2,"sample_rate":"48000","start_time":"3.5","duration":"8.5"}]
        });
        let chain = filters(&report, 0.75).unwrap();
        assert!(chain.starts_with("atrim=start=3.250000:duration=600,"));
        assert!(chain.contains("adelay=12000S:all=1"));
        assert!(chain.ends_with("atrim=end_sample=28800000"));
        let chain = filters(&report, 6.25).unwrap();
        assert!(chain.starts_with("atrim=start=8.750000:"));
        assert!(!chain.contains("adelay"));
        assert!(filters(&report, 9.5).is_err());
        assert_eq!(
            filters(&json!({"streams":[]}), 0.).unwrap_err(),
            Media::NO_AUDIO
        );
        for text in ["0,amovie=unsafe", "NaN", "infinity", "1e100", ""] {
            let mut altered = report.clone();
            altered["format"]["start_time"] = json!(text);
            assert!(filters(&altered, 0.).is_err());
        }
        for (field, value) in [
            ("channels", json!(64)),
            ("sample_rate", json!("0")),
            ("start_time", json!("100.0")),
        ] {
            let mut altered = report.clone();
            altered["streams"][0][field] = value;
            assert!(filters(&altered, 0.).is_err());
        }
    }
}
