//! Exercises only explicitly supplied synthetic fixtures and the checked local FFmpeg binary.
use mw_library::{Library, Source};
use mw_sdk::{
    preview::{Media, Settings},
    tools::Workstation,
};
use std::path::PathBuf;

#[test]
fn video_is_distinct_from_automatic_previews() {
    for format in ["mkv", "mov", "mp4", "m4v", "avi", "webm"] {
        assert!(Media::video(format));
        assert!(!Media::supports(format));
        assert!(Media::decode(b"not a video".to_vec(), format).is_err());
    }
    for external in [
        "m3u8", "mpd", "sdp", "rtsp", "playlist", "http", "png", "mp3",
    ] {
        assert!(!Media::video(external));
    }
}

#[test]
#[ignore = "Generate sample.* and timeline.mp4 under target and enable an installed checked FFmpeg"]
fn seek_with_verified_descriptor() {
    let probes = PathBuf::from(std::env::var_os("MW_FORMAT_PROBES").unwrap());
    let dir = tempfile::tempdir_in(&probes).unwrap();
    let lib = Library::open(dir.path().join("video")).unwrap();
    let tools = Workstation::load().unwrap();
    let clock = std::time::Instant::now();
    tools.tool("ffmpeg").unwrap().checked(false).unwrap();
    println!("Checked workstation binary in {:?}", clock.elapsed());
    let source = |file: &str| lib.import(&probes.join(file), Source::default()).unwrap();
    for name in [
        "sample.mp4",
        "sample.avi",
        "sample.mkv",
        "sample.mov",
        "sample.webm",
    ] {
        let a = source(name);
        let now = std::time::Instant::now();
        let segment = Media::load_video(&lib, &a, &tools, 0.)
            .unwrap_or_else(|e| panic!("Failed to decode {name}: {e}"));
        assert!(
            (12..=18).contains(&segment.frames()),
            "{name} {}",
            segment.frames()
        );
        assert!((segment.duration() - 1.).abs() < 0.2);
        let frame = segment.render(&Settings::default()).unwrap();
        assert_eq!(frame.dimensions(), (512, 288));
        assert!(frame.pixels().any(|p| p[0] > 200));
        println!(
            "{name} {} frames in {} s, preview generated in {:?}",
            segment.frames(),
            segment.duration(),
            now.elapsed()
        );
        assert_eq!(lib.verify(&a.id).unwrap().sha256, a.sha256);
    }
    let clip = source("timeline.mp4");
    assert!(mw_sdk::preview::local(lib.root(), &clip).is_err());
    let window = |start| {
        let now = std::time::Instant::now();
        let segment = Media::load_video(&lib, &clip, &tools, start);
        println!("Start {start} s, elapsed {:?}", now.elapsed());
        segment
    };
    let render = |m: &Media, time| {
        m.render(&Settings {
            time,
            ..Settings::default()
        })
        .unwrap()
    };
    let first = window(0.).unwrap();
    assert_eq!(first.frames(), 90);
    assert_eq!(first.duration(), 6.);
    assert!(render(&first, 0.) != render(&first, 1.));
    assert!(render(&first, 0.) == render(&first, 6.));
    let mid = window(2.).unwrap();
    assert_eq!(mid.start(), 2.);
    assert!(render(&first, 2.) == render(&mid, 0.));
    let poster = mw_sdk::preview::local(lib.root(), &clip).unwrap();
    assert!(image::open(poster).unwrap().into_rgba8() == render(&first, 0.));
    drop(mid);
    drop(first);
    let tail = window(7.).unwrap();
    assert_eq!(tail.frames(), 15);
    assert_eq!(tail.duration(), 1.);
    for invalid in [-0.25, f32::NAN, 22., 1e7] {
        assert!(window(invalid).is_err())
    }
    let mut wrong = tools.clone();
    wrong.tools.get_mut("ffmpeg").unwrap().sha256.clear();
    assert!(Media::load_video(&lib, &clip, &wrong, 0.).is_err());
    assert_eq!(lib.verify(&clip.id).unwrap().sha256, clip.sha256)
}
