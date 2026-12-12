//! Explicit local fixture test. Generated silence only, through SDL's dummy driver.
use mw_library::{Asset, Library, Source};
use mw_sdk::{
    preview::Media,
    tools::{Workstation, app_command},
    worker::{Worker, supervise},
};
use std::{
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};

fn finish(mut child: Worker, seconds: f32) -> f32 {
    let at = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "Media tool returned {status}");
            return at.elapsed().as_secs_f32();
        }
        assert!(
            at.elapsed().as_secs_f32() < seconds,
            "Timed out waiting for media worker"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn fixture(dir: &Path, tools: &Workstation, lib: &Library, name: &str, args: &[&str]) -> Asset {
    let path = dir.join(name);
    let process = app_command(&tools.tool("ffmpeg").unwrap().checked(false).unwrap())
        .env_remove("FFREPORT")
        .current_dir(dir)
        .args(["-nostdin", "-n", "-hide_banner", "-loglevel", "error"])
        .args(args)
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .and_then(supervise)
        .unwrap();
    finish(process, 15.);
    lib.import(&path, Source::default()).unwrap()
}

#[test]
#[ignore = "Use SDL_AUDIODRIVER=dummy and checked FFmpeg, FFprobe and FFplay"]
fn continuous_silent_playback_seek_and_stop() {
    assert_eq!(std::env::var("SDL_AUDIODRIVER").as_deref(), Ok("dummy"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let temp = tempfile::tempdir_in(root).unwrap();
    let dir = temp.path();
    let lib = Library::open(dir.join("preview")).unwrap();
    let tools = Workstation::load().unwrap();
    for id in ["ffmpeg", "ffplay", "ffprobe"] {
        tools.tool(id).unwrap().checked(false).unwrap();
    }
    let video = fixture(
        dir,
        &tools,
        &lib,
        "silent.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:r=15",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=mono",
            "-t",
            "8",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "180",
            "-c:a",
            "aac",
            "-threads",
            "1",
            "-output_ts_offset",
            "3",
        ],
    );
    let wave = fixture(
        dir,
        &tools,
        &lib,
        "silence.wav",
        &[
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=stereo",
            "-t",
            "3",
            "-c:a",
            "pcm_s16le",
            "-threads",
            "1",
        ],
    );
    let mute = fixture(
        dir,
        &tools,
        &lib,
        "picture.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:r=15",
            "-t",
            "0.5",
            "-c:v",
            "libx264",
            "-an",
            "-threads",
            "1",
        ],
    );
    assert!(!Media::has_audio(&mute));
    assert!(Media::has_audio(&video) && Media::has_audio(&wave));
    assert_eq!(
        Media::play_audio(&lib, &mute, &tools, 0.).err().as_deref(),
        Some(Media::NO_AUDIO)
    );
    let mut old = mute.clone();
    old.technical = serde_json::Value::Null;
    assert!(Media::has_audio(&old));
    assert_eq!(
        Media::play_audio(&lib, &old, &tools, 0.).err().as_deref(),
        Some(Media::NO_AUDIO)
    );
    for offset in [-0.1, f32::NAN, f32::INFINITY, 86401., 20.] {
        assert!(Media::play_audio(&lib, &video, &tools, offset).is_err());
    }
    for id in ["ffprobe", "ffplay"] {
        let mut bad = tools.clone();
        bad.tools.get_mut(id).unwrap().sha256.clear();
        assert!(Media::play_audio(&lib, &wave, &bad, 0.).is_err());
    }
    let mut wrong = wave.clone();
    wrong.format = "m3u8".into();
    assert!(!Media::has_audio(&wrong));
    assert!(Media::play_audio(&lib, &wrong, &tools, 0.).is_err());
    wrong.format = "mp3".into();
    assert!(Media::play_audio(&lib, &wrong, &tools, 0.).is_err());
    let mut wrong = wave.clone();
    wrong.bytes = (128 << 20) + 1;
    assert!(Media::play_audio(&lib, &wrong, &tools, 0.).is_err());
    wrong = video.clone();
    wrong.sha256.clear();
    assert!(Media::play_audio(&lib, &wrong, &tools, 0.).is_err());

    let first = Media::load_video(&lib, &video, &tools, 0.).unwrap();
    assert_eq!(first.frames(), 90);
    let mut audio = Media::play_audio(&lib, &video, &tools, 0.).unwrap();
    let start = Instant::now();
    let tail = Media::load_video(&lib, &video, &tools, first.duration()).unwrap();
    assert!((tail.duration() - 2.).abs() < 0.2);
    assert_eq!(tail.start(), first.duration());
    while start.elapsed().as_secs_f32() < first.duration() + 0.1 {
        assert!(audio.try_wait().unwrap().is_none());
        std::thread::sleep(Duration::from_millis(15));
    }
    finish(audio, 4.);
    let elapsed = start.elapsed().as_secs_f32();
    println!("Two visual windows, one audio worker, {elapsed:.2} s");
    assert!((7.5..10.).contains(&elapsed));
    let mut stopped = Media::play_audio(&lib, &video, &tools, 0.).unwrap();
    assert!(stopped.try_wait().unwrap().is_none());
    drop(stopped);
    for (asset, seek, left) in [(&video, 6.75, 1.25), (&wave, 2.25, 0.75)] {
        let elapsed = finish(
            Media::play_audio(&lib, asset, &tools, seek).unwrap(),
            left + 1.5,
        );
        println!("{} seek {seek:.2} s, tail {elapsed:.2} s", asset.format);
        assert!(elapsed >= left - 0.25 && elapsed < left + 1.);
        assert_eq!(lib.verify(&asset.id).unwrap().sha256, asset.sha256);
    }
}
