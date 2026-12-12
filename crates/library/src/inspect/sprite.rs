//! Animation timing and layered image declarations without decompressing pixel frames.
use crate::{bad, disk::regular};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufReader, Read},
    path::Path,
};
fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |n, &x| n << 8 | u64::from(x))
}
fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, &x| n << 8 | u64::from(x))
}
struct Input {
    source: BufReader<File>,
    size: u64,
    pos: u64,
    left: u32,
}
impl Input {
    fn open(path: &Path) -> io::Result<Self> {
        let file = regular(path)?;
        Ok(Self {
            size: file.metadata()?.len(),
            source: BufReader::new(file),
            pos: 0,
            left: 1_000_000,
        })
    }
    fn read<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        if self.left == 0 || N as u64 > self.size - self.pos {
            return Err(bad("truncated or excessive animation metadata"));
        }
        self.left -= 1;
        let mut b = [0; N];
        self.source.read_exact(&mut b)?;
        self.pos += N as u64;
        Ok(b)
    }
    fn skip(&mut self, n: u64) -> io::Result<()> {
        if n > self.size - self.pos || n > i64::MAX as u64 {
            return Err(bad("animation data outside file"));
        }
        self.source.seek_relative(n as i64)?;
        self.pos += n;
        Ok(())
    }
    fn table(&mut self, flags: u8) -> io::Result<()> {
        if flags & 128 != 0 {
            self.skip(6 << (flags & 7))?;
        }
        Ok(())
    }
    fn sub_blocks(&mut self) -> io::Result<()> {
        loop {
            let n = self.read::<1>()?[0];
            if n == 0 {
                return Ok(());
            }
            self.skip(u64::from(n))?;
        }
    }
}

#[derive(Default)]
struct Timing {
    count: u64,
    ms: f64,
    delays: Vec<u32>,
}
impl Timing {
    fn frame(&mut self, ms: f64) {
        self.ms += ms;
        self.count += 1;
        if self.delays.len() < 512 {
            self.delays.push(ms.round() as u32);
        }
    }
    fn add_to(self, out: &mut Value) {
        if self.count == 0 {
            return;
        }
        out["frames"] = json!(self.count);
        out["animated"] = json!(self.count > 1);
        if self.count > 1 || self.ms > 0. {
            out["duration_ms"] = json!(self.ms.round() as u64);
            out["frame_ms"] = json!(self.delays);
            out["frame_ms_truncated"] = json!(self.count > 512);
            if self.ms > 0. {
                out["fps"] = json!(self.count as f64 * 1000. / self.ms);
            }
        }
    }
}

fn gif(mut input: Input, out: &mut Value) -> io::Result<()> {
    let h = input.read::<13>()?;
    if !matches!(&h[..6], b"GIF87a" | b"GIF89a") {
        return Err(bad("invalid GIF"));
    }
    input.table(h[10])?;
    let mut delay = 0;
    let mut timing = Timing::default();
    loop {
        match input.read::<1>()?[0] {
            0x21 => {
                if input.read::<1>()?[0] == 0xf9 {
                    let gce = input.read::<6>()?;
                    if gce[0] != 4 || gce[5] != 0 {
                        return Err(bad("invalid GIF control block"));
                    }
                    delay = le(&gce[2..4]) * 10;
                } else {
                    input.sub_blocks()?;
                }
            }
            0x2c => {
                let desc = input.read::<9>()?;
                input.table(desc[8])?;
                input.skip(1)?;
                input.sub_blocks()?;
                timing.frame(delay as f64);
                delay = 0;
            }
            0x3b => break,
            _ => return Err(bad("unsupported GIF record")),
        }
    }
    if timing.count == 0 {
        return Err(bad("missing GIF image"));
    }
    out["inspection"] = json!("GIF image descriptors and control blocks");
    timing.add_to(out);
    Ok(())
}
fn png(mut input: Input, out: &mut Value, required: bool) -> io::Result<()> {
    input.skip(8)?;
    let mut frames = None;
    let mut timing = Timing::default();
    while input.pos < input.size {
        let h = input.read::<8>()?;
        let size = be(&h[..4]);
        match &h[4..] {
            b"acTL" if size == 8 => {
                let a = input.read::<8>()?;
                frames = Some(be(&a[..4]));
                out["plays"] = json!(be(&a[4..]));
            }
            b"fcTL" if size == 26 => {
                let a = input.read::<26>()?;
                let den = be(&a[22..24]);
                timing.frame(
                    1000. * be(&a[20..22]) as f64 / if den == 0 { 100. } else { den as f64 },
                );
            }
            b"IDAT" if frames.is_none() => break,
            b"IEND" => break,
            _ => input.skip(size)?,
        }
        input.skip(4)?;
    }
    if let Some(count) = frames {
        if count == 0 || count != timing.count {
            return Err(bad("APNG frame count mismatch"));
        }
        out["inspection"] = json!("PNG animation control chunks");
        timing.add_to(out);
    } else if required {
        return Err(bad("missing PNG animation"));
    }
    Ok(())
}
fn webp(mut input: Input, out: &mut Value) -> io::Result<()> {
    let h = input.read::<12>()?;
    let end = le(&h[4..8]) + 8;
    if &h[..4] != b"RIFF" || &h[8..] != b"WEBP" || end > input.size {
        return Err(bad("invalid WebP container"));
    }
    let mut timing = Timing::default();
    while input.pos < end {
        let h = input.read::<8>()?;
        let n = le(&h[4..]);
        if input.pos + n + n % 2 > end {
            return Err(bad("invalid WebP chunk"));
        }
        match &h[..4] {
            b"ANIM" if n == 6 => out["plays"] = json!(le(&input.read::<6>()?[4..])),
            b"ANMF" if n >= 16 => {
                let a = input.read::<16>()?;
                timing.frame(le(&a[12..15]) as f64);
                input.skip(n - 16)?;
            }
            _ => input.skip(n)?,
        }
        input.skip(n % 2)?;
    }
    if timing.count > 0 {
        out["inspection"] = json!("WebP animation frames");
        timing.add_to(out);
    }
    Ok(())
}

fn aseprite(mut input: Input) -> io::Result<Value> {
    let h = input.read::<128>()?;
    let frames = le(&h[6..8]);
    let w = le(&h[8..10]);
    let height = le(&h[10..12]);
    let depth = le(&h[12..14]);
    if le(&h[..4]) != input.size
        || le(&h[4..6]) != 0xa5e0
        || frames == 0
        || w == 0
        || height == 0
        || !matches!(depth, 8 | 16 | 32)
    {
        return Err(bad("invalid Aseprite header"));
    }
    let mut timing = Timing::default();
    let (mut layers, mut cels, mut tags, mut slices, mut sets) = (0, 0, 0, 0, 0);
    for _ in 0..frames {
        let start = input.pos;
        let a = input.read::<16>()?;
        let end = start + le(&a[..4]);
        if le(&a[4..6]) != 0xf1fa || end < input.pos || end > input.size {
            return Err(bad("invalid Aseprite frame"));
        }
        let chunks = match le(&a[12..16]) {
            0 => le(&a[6..8]),
            n => n,
        };
        timing.frame(le(&a[8..10]) as f64);
        for _ in 0..chunks {
            let chunk = input.read::<6>()?;
            let size = le(&chunk[..4]);
            if size < 6 || input.pos + size - 6 > end {
                return Err(bad("invalid Aseprite chunk"));
            }
            let mut bytes = size - 6;
            match le(&chunk[4..]) {
                0x2004 => layers += 1,
                0x2005 => cels += 1,
                0x2018 if bytes >= 2 => {
                    tags += le(&input.read::<2>()?);
                    bytes -= 2;
                }
                0x2022 => slices += 1,
                0x2023 => sets += 1,
                _ => {}
            }
            input.skip(bytes)?;
        }
        input.skip(end - input.pos)?;
    }
    let mut out = json!({"inspection":"Aseprite frame and chunk headers","width":w,"height":height,"bits_per_pixel":depth,"layers":layers,"cels":cels,"tags":tags,"slices":slices,"tilesets":sets,
        "grid_width":le(&h[40..42]),"grid_height":le(&h[42..44])});
    timing.add_to(&mut out);
    Ok(out)
}

pub(super) fn inspect(path: &Path, format: &str) -> io::Result<Value> {
    let mut input = Input::open(path)?;
    if matches!(format, "ase" | "aseprite") {
        return aseprite(input);
    }
    let h = input.read::<26>()?;
    let version = be(&h[4..6]);
    let channels = be(&h[12..14]);
    let height = be(&h[14..18]);
    let width = be(&h[18..22]);
    let bits = be(&h[22..24]);
    if &h[..4] != b"8BPS"
        || !matches!(version, 1 | 2)
        || !(1..=56).contains(&channels)
        || !matches!(bits, 1 | 8 | 16 | 32)
        || width == 0
        || height == 0
    {
        return Err(bad("invalid Photoshop document header"));
    }
    Ok(
        json!({"inspection":"Photoshop file header","version":version,"channels":channels,"height":height,"width":width,
        "bits_per_channel":bits,"bits_per_pixel":channels*bits,"color_mode":be(&h[24..])}),
    )
}

pub(super) fn timing(path: &Path, format: &str, out: &mut Value) -> io::Result<()> {
    match format {
        "gif" => gif(Input::open(path)?, out),
        "png" | "apng" => png(Input::open(path)?, out, format == "apng"),
        "webp" => webp(Input::open(path)?, out),
        _ => Ok(()),
    }
}
