//! Preview a linear-light environment with exposure, reversible orbit and tone mapping.
use super::{Result, Settings, msg};
use crate::mesh::Lighting;
use glam::Vec3;
use image::{ImageDecoder, ImageFormat, ImageReader, Rgb32FImage, Rgba, RgbaImage};
use std::{
    f32::consts::{PI, TAU},
    io::Cursor,
};
pub(super) struct Panorama(Rgb32FImage, std::sync::OnceLock<Lighting>);
impl Panorama {
    pub(super) fn decode(bytes: &[u8], ext: &str) -> Result<Self> {
        let fmt = if ext == "hdr" {
            // Read dimensions using the normal strict header parser. For high resolution
            // RGBE maps, consume one compressed scanline at a time directly into the mip.
            let mut data = Cursor::new(bytes);
            let dimensions = image::codecs::hdr::HdrDecoder::new(&mut data)
                .map_err(msg)?
                .dimensions();
            if u64::from(dimensions.0) * u64::from(dimensions.1) > 16_777_216 {
                return stream_rgb_e(&bytes[data.position() as usize..], dimensions)
                    .map(|map| Self(map, Default::default()));
            }
            ImageFormat::Hdr
        } else {
            ImageFormat::OpenExr
        };
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        limits.max_alloc = Some(288 << 20);
        let mut reader = ImageReader::with_format(Cursor::new(bytes), fmt);
        reader.limits(limits);
        let mut image = reader.decode().map_err(msg)?.into_rgb32f();
        if image.width() == 0 || image.height() == 0 {
            return Err("Empty lighting environment".into());
        }
        if image.width() > 2048 || image.height() > 2048 {
            let scale = 2048. / image.width().max(image.height()) as f32;
            image = linear_average(
                &image,
                (image.width() as f32 * scale).round().max(1.) as u32,
                (image.height() as f32 * scale).round().max(1.) as u32,
            );
        }
        Ok(Self(image, Default::default()))
    }
    pub(super) fn lighting(&self) -> Lighting {
        *self.1.get_or_init(|| {
            // Summarize all source pixels first, so a small bright source is not missed.
            let sky = linear_average(&self.0, 128, 64);
            let mut harmonics = [Vec3::ZERO; 9];
            let mut total = 0.;
            for (i, j, pixel) in sky.enumerate_pixels() {
                let longitude = ((i as f32 + 0.5) / 128. - 0.5) * TAU;
                let latitude = (0.5 - (j as f32 + 0.5) / 64.) * PI;
                let (sin, cos) = longitude.sin_cos();
                let (y, weight) = latitude.sin_cos();
                let x = weight * sin;
                let z = weight * cos;
                let color = Vec3::from_array(
                    pixel
                        .0
                        .map(|v| if v.is_finite() { v.clamp(0., 1e12) } else { 0. }),
                );
                let basis = [
                    1.,
                    x,
                    y,
                    z,
                    x * y,
                    y * z,
                    3. * z * z - 1.,
                    x * z,
                    x * x - y * y,
                ];
                for (v, b) in harmonics.iter_mut().zip(basis) {
                    *v += color * (b * weight)
                }
                total += weight
            }
            // Real SH basis normalization and clamped-cosine convolution for orders 0, 1 and 2.
            let factors = [1., 2., 2., 2., 3.75, 3.75, 0.3125, 3.75, 0.9375];
            Lighting(std::array::from_fn(|i| {
                (harmonics[i] * (factors[i] / total)).extend(0.).to_array()
            }))
        })
    }
    fn sample(&self, u: f32, v: f32) -> Vec3 {
        let (w, h) = self.0.dimensions();
        let x = (u * w as f32 - 0.5).rem_euclid(w as f32);
        let y = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
        let ix = (x as u32).min(w - 1);
        let iy = (y as u32).min(h - 1);
        let sample =
            |a, b| Vec3::from_array(self.0.get_pixel(a, b).0).clamp(Vec3::ZERO, Vec3::splat(1e16));
        let row = |j| sample(ix, j).lerp(sample((ix + 1) % w, j), x.fract());
        row(iy).lerp(row((iy + 1).min(h - 1)), y.fract())
    }
    pub(super) fn render(&self, s: &Settings) -> RgbaImage {
        let ratio = self.0.height() as f32 / self.0.width() as f32;
        let (w, h) = if s.sphere {
            (640, 640)
        } else if ratio > 1. {
            ((720. / ratio).round().max(1.) as u32, 720)
        } else {
            (720, (720. * ratio).round().max(1.) as u32)
        };
        let gain = s.exposure.clamp(-16., 16.).exp2();
        let (sin, cos) = s.pitch.clamp(-PI * 0.5, PI * 0.5).sin_cos();
        RgbaImage::from_fn(w, h, |x, y| {
            let nx = ((x as f32 + 0.5) / w as f32 - 0.5 - s.pan[0]) / s.zoom;
            let ny = ((y as f32 + 0.5) / h as f32 - 0.5 - s.pan[1]) / s.zoom;
            let (u, v) = if s.sphere {
                let z = cos + ny * 2. * sin;
                let dy = ny * 2. * cos - sin;
                let x = nx * 2.;
                (
                    0.5 + (x.atan2(z) + s.yaw) / TAU,
                    0.5 + dy.atan2(x.hypot(z)) / PI,
                )
            } else {
                let v = 0.5 + ny - s.pitch / PI;
                if !(0.0..=1.).contains(&v) {
                    return Rgba([0; 4]);
                }
                (0.5 + nx + s.yaw / TAU, v)
            };
            let linear = self.sample(u, v) * gain;
            let value = linear / (Vec3::ONE + linear);
            let [r, g, b] = value.to_array().map(|x| {
                let srgb = if x <= 0.0031308 {
                    12.92 * x
                } else {
                    1.055 * x.powf(1. / 2.4) - 0.055
                };
                (srgb * 255. + 0.5) as u8
            });
            Rgba([r, g, b, 255])
        })
    }
}

/// Average radiance directly. Integer-thumbnail rounding would lift a black sky by 0.5.
fn linear_average(input: &Rgb32FImage, w: u32, h: u32) -> Rgb32FImage {
    let (width, height) = input.dimensions();
    Rgb32FImage::from_fn(w, h, |x, y| {
        let x0 = x * width / w;
        let x1 = ((x + 1) * width / w).max(x0 + 1);
        let y0 = y * height / h;
        let y1 = ((y + 1) * height / h).max(y0 + 1);
        let mut sum = Vec3::ZERO;
        for row in y0..y1 {
            for col in x0..x1 {
                let rgb = input[(col, row)].0;
                sum += Vec3::from_array(
                    rgb.map(|v| if v.is_finite() { v.clamp(0., 1e12) } else { 0. }),
                )
            }
        }
        image::Rgb((sum / ((x1 - x0) * (y1 - y0)) as f32).to_array())
    })
}
/// Modern Radiance runs are stored per channel. Box-filter in linear light before display.
/// Full-size RGB32F storage for a 16K x 8K image would exceed 1.5 GiB.
fn stream_rgb_e(mut data: &[u8], (w, h): (u32, u32)) -> Result<Rgb32FImage> {
    if !(8..=16384).contains(&w)
        || !(1..=16384).contains(&h)
        || u64::from(w) * u64::from(h) > 134_217_728
    {
        return Err("Environment exceeds the interactive resolution limit".into());
    }
    let width = w as usize;
    let height = h as usize;
    let stride = width.max(height).div_ceil(2048);
    let cols = width.div_ceil(stride);
    let rows = height.div_ceil(stride);
    let mut out = Rgb32FImage::new(cols as u32, rows as u32);
    let mut raw = vec![0u8; 4 * width];
    let scale: [f32; 256] = std::array::from_fn(|n| {
        if n == 0 {
            0.
        } else {
            2f32.powi(n as i32 - 136)
        }
    });
    for y in 0..height {
        if !data.starts_with(&[2, 2, (w >> 8) as u8, w as u8]) {
            return Err("Invalid or unsupported large Radiance scanline".into());
        }
        data = &data[4..];
        for channel in raw.chunks_exact_mut(width) {
            let mut x = 0;
            while x < width {
                let (&code, rest) = data.split_first().ok_or("Short Radiance channel")?;
                let count = if code > 128 { code - 128 } else { code } as usize;
                if count == 0 || count > width - x {
                    return Err("Invalid Radiance run".into());
                }
                let target = &mut channel[x..x + count];
                if code > 128 {
                    let (&sample, tail) = rest.split_first().ok_or("Short Radiance run")?;
                    target.fill(sample);
                    data = tail
                } else {
                    let (literal, tail) = rest
                        .split_at_checked(count)
                        .ok_or("Short Radiance literal")?;
                    target.copy_from_slice(literal);
                    data = tail
                }
                x += count;
            }
        }
        let start = y / stride * cols * 3;
        for (col, p) in out.as_flat_samples_mut().samples[start..start + cols * 3]
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .enumerate()
        {
            for x in col * stride..((col + 1) * stride).min(width) {
                let f = scale[raw[x + width * 3] as usize];
                p[0] += (raw[x] as f32 * f).min(1e16);
                p[1] += (raw[x + width] as f32 * f).min(1e16);
                p[2] += (raw[x + width * 2] as f32 * f).min(1e16)
            }
            if (y + 1).is_multiple_of(stride) || y + 1 == height {
                let n = ((width - col * stride).min(stride) * (y % stride + 1)) as f32;
                for channel in p {
                    *channel /= n
                }
            }
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn averaging_preserves_black_and_float_radiance() {
        for source in [[0., 0., 0.], [0.125, 2., 3.5]] {
            let sky = Rgb32FImage::from_pixel(32, 16, image::Rgb(source));
            for (width, height) in [(10, 6), (64, 32)] {
                let sampled = linear_average(&sky, width, height);
                assert!(sampled.pixels().all(|p| p.0 == source))
            }
        }
    }
    #[test]
    fn scanline_literals_and_runs_are_checked() {
        let line = [
            2, 2, 0, 8, 8, 1, 2, 3, 4, 5, 6, 7, 8, 136, 13, 136, 7, 136, 136,
        ];
        let image = stream_rgb_e(&line, (8, 1)).unwrap();
        assert_eq!(image[(7, 0)].0, [8., 13., 7.]);
        for end in 0..line.len() {
            assert!(stream_rgb_e(&line[..end], (8, 1)).is_err())
        }
        let mut bad = line;
        bad[4] = 0;
        assert!(stream_rgb_e(&bad, (8, 1)).is_err());
        bad[4] = 137;
        assert!(stream_rgb_e(&bad, (8, 1)).is_err())
    }
}
