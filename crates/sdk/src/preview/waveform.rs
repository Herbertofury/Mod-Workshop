//! Local, bounded PCM analysis. Retain peaks and RMS energy, never the full decoded track.
use super::{Result, Settings, msg};
use image::{Rgba, RgbaImage};
use std::io::{Cursor, ErrorKind};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions,
    io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};

#[derive(Clone, Copy, Default)]
struct Bar {
    peak: f32,
    energy: f64,
    count: u32,
}
impl Bar {
    fn combine(self, b: Bar) -> Bar {
        Bar {
            peak: self.peak.max(b.peak),
            energy: self.energy + b.energy,
            count: self.count + b.count,
        }
    }
}
pub(super) struct Wave {
    bars: Vec<Bar>,
    samples: usize,
    rate: u32,
    stride: usize,
}
impl Wave {
    pub(super) fn decode(bytes: Vec<u8>, ext: &str) -> Result<Self> {
        let input = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(ext);
        let format = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let mut reader = symphonia::default::get_probe()
            .format(&hint, input, &format, &MetadataOptions::default())
            .map_err(msg)?
            .format;
        let track = reader.default_track().ok_or("Audio track missing")?;
        let id = track.id;
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(msg)?;
        let mut out = Self {
            bars: Vec::with_capacity(8192),
            rate: 0,
            samples: 0,
            stride: 1,
        };
        let mut total = 0;
        for _ in 0..262144 {
            let packet = match reader.next_packet() {
                Ok(value) => value,
                Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => {
                    if out.samples == 0 {
                        return Err("No audio samples decoded".into());
                    }
                    return Ok(out);
                }
                Err(e) => return Err(msg(e)),
            };
            if packet.track_id() != id {
                continue;
            }
            let buf = decoder.decode(&packet).map_err(msg)?;
            let channels = buf.spec().channels.count();
            let rate = buf.spec().rate;
            if !(1..=8).contains(&channels)
                || !(1000..=384000).contains(&rate)
                || (out.rate != 0 && out.rate != rate)
                || buf.capacity() > 1 << 20
            {
                return Err("Unsupported audio channel layout, packet or sample rate".into());
            }
            out.rate = rate;
            total += buf.frames() * channels;
            if total > 72_000_000 {
                return Err("Audio exceeds the interactive sample limit".into());
            }
            let mut samples = SampleBuffer::<f32>::new(buf.capacity() as u64, *buf.spec());
            samples.copy_interleaved_ref(buf);
            for frame in samples.samples().chunks_exact(channels) {
                let p = frame.iter().fold(0f32, |a, b| a.max(b.abs())).min(1.);
                if out.samples.is_multiple_of(out.stride) {
                    if out.bars.len() == 8192 {
                        for i in 0..4096 {
                            out.bars[i] = out.bars[2 * i].combine(out.bars[2 * i + 1]);
                        }
                        out.bars.truncate(4096);
                        out.stride *= 2;
                    }
                    out.bars.push(Bar::default());
                }
                let bar = out.bars.last_mut().unwrap();
                bar.peak = bar.peak.max(p);
                bar.energy += f64::from(p * p);
                bar.count += 1;
                out.samples += 1;
            }
        }
        Err("Too many audio packets for a waveform preview".into())
    }
    pub(super) fn duration(&self) -> f32 {
        self.samples as f32 / self.rate as f32
    }
    pub(super) fn render(&self, s: &Settings) -> RgbaImage {
        let (w, h) = (768u32, 256u32);
        let mut canvas = RgbaImage::from_pixel(w, h, Rgba([17, 21, 27, 255]));
        let pos = (s.time / self.duration()).clamp(0., 1.);
        let zoom = s.zoom.max(1.);
        let left = (pos - 0.5 / zoom - s.pan[0]).clamp(0., 1. - 1. / zoom);
        let gain = s.exposure.clamp(-12., 12.).exp2();
        let count = self.samples as f32 / self.stride as f32;
        for x in 0..w {
            let at = left + x as f32 / w as f32 / zoom;
            let i = (at * count).floor() as usize;
            let j = ((at + 1. / (w as f32 * zoom)) * count).ceil() as usize;
            let sample = self.bars[i.min(self.bars.len() - 1)..j.min(self.bars.len())]
                .iter()
                .copied()
                .fold(Bar::default(), Bar::combine);
            let energy = (sample.energy / sample.count.max(1) as f64).sqrt() as f32;
            let peak = (sample.peak * gain).clamp(0., 1.) * 111.;
            let body = (energy * gain).clamp(0., 1.) * 111.;
            for y in 0..h {
                let height = (y as f32 - 127.5).abs();
                let color = if pos > 0. && (at - pos).abs() < 1.1 / (w as f32 * zoom) {
                    [255, 197, 100, 255]
                } else if height <= body {
                    if at <= pos {
                        [249, 179, 92, 255]
                    } else {
                        [123, 230, 207, 255]
                    }
                } else if height <= peak {
                    if at <= pos {
                        [200, 121, 74, 255]
                    } else {
                        [52, 143, 164, 255]
                    }
                } else if height < 1. || x.is_multiple_of(96) {
                    [44, 55, 67, 255]
                } else {
                    continue;
                };
                canvas.put_pixel(x, y, Rgba(color));
            }
        }
        canvas
    }
}
