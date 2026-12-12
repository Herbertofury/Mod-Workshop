use image::{DynamicImage, ImageFormat, Rgb, Rgb32FImage, Rgba, RgbaImage};
use mw_library::{Library, Source};
use mw_sdk::preview::{Media, Settings, local};
use std::{fs, io::Cursor, path::PathBuf};
fn base() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/preview-evidence");
    fs::create_dir_all(&dir).unwrap();
    dir
}
fn encode(image: DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut f = Cursor::new(Vec::new());
    image.write_to(&mut f, format).unwrap();
    f.into_inner()
}
#[test]
fn tone_maps_float_environment_and_projects_a_rotating_camera() {
    for (ext, format) in [("hdr", ImageFormat::Hdr), ("exr", ImageFormat::OpenExr)] {
        let sky =
            Rgb32FImage::from_fn(80, 40, |x, y| Rgb([x as f32 * 0.125, y as f32 * 0.1, 0.25]));
        let bytes = encode(DynamicImage::ImageRgb32F(sky), format);
        let tmp = tempfile::tempdir_in(base()).unwrap();
        let file = tmp.path().join(format!("sky.{ext}"));
        fs::write(&file, &bytes).unwrap();
        let lib = Library::open(tmp.path().join("assets")).unwrap();
        let asset = lib.import(&file, Source::default()).unwrap();
        let media = Media::load(&lib, &asset).unwrap();
        let a = media.render(&Settings::default()).unwrap();
        let dim = media
            .render(&Settings {
                exposure: -2.,
                ..Default::default()
            })
            .unwrap();
        let b = media
            .render(&Settings {
                sphere: true,
                yaw: 1.,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(a.dimensions(), (720, 360));
        assert_eq!(b.dimensions(), (640, 640));
        assert!(a[(360, 180)][0] < 255 && a[(360, 180)][0] > dim[(360, 180)][0]);
        assert!(b[(320, 320)][0] > a[(360, 180)][0]);
        let path = local(lib.root(), &asset).unwrap();
        assert_eq!(path, local(lib.root(), &asset).unwrap());
        assert!(image::open(path).unwrap().into_rgba8() == a);
        assert_eq!(fs::read(file).unwrap(), bytes);
        a.save(base().join(format!("tone-{ext}.png"))).unwrap();
    }
}
#[test]
#[ignore = "Checks high-resolution streaming and whole-map filtering"]
fn high_resolution_rgbe() {
    let mut image = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 4096 +X 8192\n".to_vec();
    for y in 0..4096 {
        image.extend_from_slice(&[2, 2, 32, 0]);
        for value in [128, if y < 2048 { 64 } else { 16 }, 32, 129] {
            for _ in 0..128 {
                image.extend_from_slice(&[192, value])
            }
        }
    }
    assert!(image.len() < 5 << 20);
    let media = Media::decode(image, "hdr").unwrap();
    let preview = media.render(&Settings::default()).unwrap();
    assert_eq!(preview.dimensions(), (720, 360));
    assert_eq!(preview[(30, 60)].0, [188, 156, 124, 255]);
    assert_eq!(preview[(30, 300)].0, [188, 94, 124, 255]);
}
#[test]
fn sprite_grid_and_clips_are_time_based() {
    let image = RgbaImage::from_fn(16, 8, |x, y| Rgba([x as u8, y as u8, 10, 255]));
    let png = encode(DynamicImage::ImageRgba8(image.clone()), ImageFormat::Png);
    let media = Media::decode(png, "png").unwrap();
    let mut s = Settings {
        fps: 4.,
        columns: 2,
        rows: 2,
        ..Default::default()
    };
    for i in 0..8 {
        s.time = i as f32 * 0.25;
        let f = media.render(&s).unwrap();
        assert_eq!(f.dimensions(), (8, 4));
        assert_eq!(f[(0, 0)], image[((i % 2) * 8, (i % 4 / 2) * 4)]);
    }
    s.columns = 20;
    assert!(media.render(&s).is_err());
    let mut bytes = Vec::new();
    {
        let mut writer = image::codecs::gif::GifEncoder::new(&mut bytes);
        for x in [2, 240] {
            writer
                .encode_frame(image::Frame::from_parts(
                    RgbaImage::from_pixel(4, 4, Rgba([x, 9, 35, 255])),
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(120, 1),
                ))
                .unwrap();
        }
    }
    let clip = Media::decode(bytes, "gif").unwrap();
    assert_eq!(clip.frames(), 2);
    assert!((clip.duration() - 0.24).abs() < 0.001);
    let a = clip.render(&Settings::default()).unwrap();
    let b = clip
        .render(&Settings {
            time: 0.15,
            ..Default::default()
        })
        .unwrap();
    assert_ne!(a, b);
}
fn wav() -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    out.extend(16036_u32.to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(8000_u32.to_le_bytes());
    out.extend(16000_u32.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(16_u16.to_le_bytes());
    out.extend(b"data");
    out.extend(16000_u32.to_le_bytes());
    for i in 0..8000 {
        let amplitude = if i < 4000 { 18000. } else { 2400. };
        out.extend(((amplitude * (i as f32 * 0.2).sin()) as i16).to_le_bytes());
    }
    out
}
#[test]
fn pcm_envelope_keeps_loudness_and_has_a_playhead() {
    let audio = Media::decode(wav(), "wav").unwrap();
    assert_eq!(audio.duration(), 1.);
    let a = audio.render(&Settings::default()).unwrap();
    let b = audio
        .render(&Settings {
            time: 0.5,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(a.dimensions(), (768, 256));
    assert_ne!(a[(100, 90)], a[(600, 90)]);
    assert_ne!(a[(384, 20)], b[(384, 20)]);
    assert!(
        audio
            .render(&Settings {
                zoom: f32::NAN,
                ..Default::default()
            })
            .is_err()
    );
    b.save(base().join("wave.png")).unwrap();
    for ext in ["wav", "ogg", "m4a", "png", "hdr", "exr", "gif"] {
        assert!(Media::decode(vec![0; 48], ext).is_err())
    }
}
#[test]
#[ignore = "Synthetic FFmpeg and FFprobe reference fixtures"]
fn reference_codecs() {
    let reference = PathBuf::from(std::env::var_os("MW_FORMAT_PROBES").unwrap());
    let data: serde_json::Value =
        serde_json::from_slice(&fs::read(reference.join("ffprobe-reference.json")).unwrap())
            .unwrap();
    for ext in [
        "wav", "ogg", "mp3", "flac", "aiff", "m4a", "aac", "apng", "webp", "gif",
    ] {
        let name = format!("sample.{ext}");
        let m = Media::decode(fs::read(reference.join(&name)).unwrap(), ext)
            .unwrap_or_else(|e| panic!("{name} {e}"));
        println!("{} {} frames {} s", name, m.frames(), m.duration());
        if Media::audio(ext) {
            let duration: f32 = data[&name]["format"]["duration"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap();
            assert!((duration - m.duration()).abs() < 0.065);
        } else {
            assert_eq!(m.frames(), 12)
        }
        assert_ne!(
            m.render(&Settings::default()).unwrap(),
            m.render(&Settings {
                time: 0.43,
                ..Default::default()
            })
            .unwrap()
        );
    }
}
