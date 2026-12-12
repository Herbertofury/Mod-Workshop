use super::panorama::Panorama;
use super::waveform::Wave;
use super::*;
use image::{AnimationDecoder, ImageDecoder, RgbaImage};
use std::io::Read;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub time: f32,
    pub exposure: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub sphere: bool,
    pub columns: u32,
    pub rows: u32,
    pub fps: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            time: 0.,
            exposure: 0.,
            yaw: 0.,
            pitch: 0.,
            zoom: 1.,
            pan: [0.; 2],
            sphere: false,
            columns: 1,
            rows: 1,
            fps: 12.,
        }
    }
}
impl Settings {
    pub(super) fn validate(&self) -> Result<()> {
        if [
            self.time,
            self.yaw,
            self.pitch,
            self.exposure,
            self.zoom,
            self.pan[0],
            self.pan[1],
            self.fps,
        ]
        .iter()
        .any(|v| !v.is_finite())
            || !(0.05..=100.).contains(&self.zoom)
            || !(0.01..=240.).contains(&self.fps)
            || !(1..=1024).contains(&self.columns)
            || !(1..=1024).contains(&self.rows)
            || self.time.abs() > 1e7
            || self.pan.iter().any(|x| x.abs() > 100.)
        {
            return Err("Invalid media preview controls".into());
        }
        Ok(())
    }
}
enum Data {
    Still(RgbaImage),
    Video { start: f32, frames: Vec<RgbaImage> },
    Sequence(Vec<(f32, RgbaImage)>),
    Panorama(Panorama),
    Wave(Wave),
}
pub struct Media(Data);
impl Media {
    /// Only HDR and EXR environments have a lighting projection. Computed once per loaded map.
    pub fn lighting(&self) -> Option<crate::mesh::Lighting> {
        if let Data::Panorama(p) = &self.0 {
            Some(p.lighting())
        } else {
            None
        }
    }
    /// Video decoding requires explicit user initiation and a verified workstation.
    /// Self-contained formats in supports() never start an external process.
    pub fn video(ext: &str) -> bool {
        super::video::demuxer(ext).is_some()
    }
    /// Return up to six seconds of silent preview frames. Time in render() is relative
    /// to this window, allowing a playhead to continue across independently loaded windows.
    pub fn load_video(
        lib: &Library,
        a: &Asset,
        tools: &crate::tools::Workstation,
        start: f32,
    ) -> Result<Self> {
        let frames = super::video::frames(lib, a, tools, start)?;
        let media = Self(Data::Video { start, frames });
        if start == 0. {
            let _ = super::remember(lib, a, &media);
        }
        Ok(media)
    }
    pub fn start(&self) -> f32 {
        if let Data::Video { start, .. } = &self.0 {
            *start
        } else {
            0.
        }
    }
    pub fn supports(ext: &str) -> bool {
        matches!(
            ext,
            "hdr"
                | "exr"
                | "gif"
                | "png"
                | "apng"
                | "webp"
                | "jpeg"
                | "jpg"
                | "bmp"
                | "tga"
                | "wav"
                | "wave"
                | "ogg"
                | "oga"
                | "mp3"
                | "aif"
                | "aiff"
                | "flac"
                | "m4a"
                | "aac"
        )
    }
    pub fn audio(ext: &str) -> bool {
        matches!(
            ext,
            "wav" | "wave" | "ogg" | "oga" | "mp3" | "aif" | "aiff" | "flac" | "m4a" | "aac"
        )
    }
    pub fn load(lib: &Library, a: &Asset) -> Result<Self> {
        if !Self::supports(&a.format) {
            return Err("Unsupported media type".into());
        }
        if a.bytes > 128 << 20 {
            return Err("Media exceeds the interactive preview budget".into());
        }
        let a = lib.verify(&a.id).map_err(msg)?;
        let mut bytes = Vec::new();
        fs::File::open(lib.path(&a).map_err(msg)?)
            .map_err(msg)?
            .take((128 << 20) + 1)
            .read_to_end(&mut bytes)
            .map_err(msg)?;
        if bytes.len() as u64 != a.bytes || format!("{:x}", Sha256::digest(&bytes)) != a.sha256 {
            return Err("Media changed before preview".into());
        }
        Self::decode(bytes, &a.format)
    }
    pub fn decode(bytes: Vec<u8>, ext: &str) -> Result<Self> {
        if bytes.is_empty() || bytes.len() > 128 << 20 || !Self::supports(ext) {
            return Err("Empty, unsupported or oversized media".into());
        }
        if Self::audio(ext) {
            return Ok(Self(Data::Wave(Wave::decode(bytes, ext)?)));
        }
        if matches!(ext, "hdr" | "exr") {
            return Ok(Self(Data::Panorama(Panorama::decode(&bytes, ext)?)));
        }
        let cursor = || Cursor::new(bytes.as_slice());
        let format = image::guess_format(&bytes)
            .ok()
            .or_else(|| ImageFormat::from_extension(ext))
            .ok_or("Unknown image format")?;
        let limits = || {
            let mut l = image::Limits::default();
            l.max_image_width = Some(16384);
            l.max_image_height = Some(16384);
            l.max_alloc = Some(192 << 20);
            l
        };
        let mut reader = ImageReader::with_format(cursor(), format);
        reader.limits(limits());
        let (w, h) = reader.into_dimensions().map_err(msg)?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 40_000_000 {
            return Err("Image exceeds preview limits".into());
        }
        let sequence = match format {
            ImageFormat::Gif => {
                let mut d = image::codecs::gif::GifDecoder::new(cursor()).map_err(msg)?;
                d.set_limits(limits()).map_err(msg)?;
                Some(d.into_frames())
            }
            ImageFormat::Png => {
                let d =
                    image::codecs::png::PngDecoder::with_limits(cursor(), limits()).map_err(msg)?;
                if d.is_apng().map_err(msg)? {
                    Some(d.apng().map_err(msg)?.into_frames())
                } else {
                    None
                }
            }
            ImageFormat::WebP => {
                let mut d = image::codecs::webp::WebPDecoder::new(cursor()).map_err(msg)?;
                d.set_limits(limits()).map_err(msg)?;
                if d.has_animation() {
                    Some(d.into_frames())
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(frames) = sequence {
            let mut list = Vec::new();
            let mut budget = 96usize << 20;
            let mut decoded = 0u64;
            let mut time = 0.;
            for frame in frames {
                let frame = frame.map_err(msg)?;
                decoded += u64::from(w) * u64::from(h);
                if decoded > 256_000_000 || list.len() >= 480 {
                    return Err("Animation exceeds the frame preview budget".into());
                }
                let (n, d) = frame.delay().numer_denom_ms();
                time += (n as f32 / d.max(1) as f32 * 0.001).max(0.01);
                let mut image = frame.into_buffer();
                if w.max(h) > 720 {
                    image = DynamicImage::ImageRgba8(image)
                        .thumbnail(720, 720)
                        .into_rgba8();
                }
                budget = budget
                    .checked_sub(image.as_raw().len())
                    .ok_or("Animation exceeds 96 MiB of decoded frames")?;
                list.push((time, image))
            }
            if list.is_empty() {
                return Err("No animation frames".into());
            }
            return Ok(Self(Data::Sequence(list)));
        }
        let mut reader = ImageReader::with_format(cursor(), format);
        reader.limits(limits());
        Ok(Self(Data::Still(
            reader.decode().map_err(msg)?.into_rgba8(),
        )))
    }
    pub fn duration(&self) -> f32 {
        match &self.0 {
            Data::Video { frames, .. } => frames.len() as f32 / super::video::RATE,
            Data::Wave(w) => w.duration(),
            Data::Sequence(frames) => frames.last().unwrap().0,
            _ => 0.,
        }
    }
    pub fn frames(&self) -> usize {
        match &self.0 {
            Data::Video { frames, .. } => frames.len(),
            Data::Sequence(frames) => frames.len(),
            _ => 1,
        }
    }
    pub fn render(&self, s: &Settings) -> Result<RgbaImage> {
        s.validate()?;
        let image = match &self.0 {
            Data::Video { frames, .. } => {
                let i = (s.time.rem_euclid(self.duration()) * super::video::RATE) as usize;
                &frames[i.min(frames.len() - 1)]
            }
            Data::Panorama(h) => return Ok(h.render(s)),
            Data::Wave(w) => return Ok(w.render(s)),
            Data::Sequence(frames) => {
                let t = s.time.rem_euclid(self.duration());
                &frames[frames
                    .partition_point(|(end, _)| *end <= t)
                    .min(frames.len() - 1)]
                .1
            }
            Data::Still(image) => image,
        };
        let w = image.width() / s.columns;
        let h = image.height() / s.rows;
        if w == 0 || h == 0 {
            return Err("Sprite grid exceeds the image dimensions".into());
        }
        let frame = (s.time * s.fps)
            .floor()
            .rem_euclid((s.columns * s.rows) as f32) as u32;
        let left = w * (frame % s.columns);
        let top = h * (frame / s.columns);
        if s.zoom == 1. && s.pan == [0.; 2] {
            let rect = image::imageops::crop_imm(image, left, top, w, h);
            return Ok(if w.max(h) > 720 {
                let scale = 720. / w.max(h) as f32;
                image::imageops::thumbnail(
                    &*rect,
                    (w as f32 * scale).round().max(1.) as u32,
                    (h as f32 * scale).round().max(1.) as u32,
                )
            } else {
                rect.to_image()
            });
        }
        let edge = 720. / w.max(h) as f32;
        let width = (w as f32 * edge).round().max(1.) as u32;
        let height = (h as f32 * edge).round().max(1.) as u32;
        Ok(RgbaImage::from_fn(width, height, |x, y| {
            let sx = ((x as f32 + 0.5) / width as f32 - 0.5 - s.pan[0]) / s.zoom + 0.5;
            let sy = ((y as f32 + 0.5) / height as f32 - 0.5 - s.pan[1]) / s.zoom + 0.5;
            if (0.0..1.0).contains(&sx) && (0.0..1.0).contains(&sy) {
                *image.get_pixel(left + (sx * w as f32) as u32, top + (sy * h as f32) as u32)
            } else {
                image::Rgba([0; 4])
            }
        }))
    }
}
