//! Seek-only container inspection. Skip media payloads and cap recursion, tracks and header reads.
use crate::{bad, disk::regular};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::Path,
};
fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, &x| n << 8 | u64::from(x))
}
fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |n, &x| n << 8 | u64::from(x))
}
fn fourcc(b: &[u8]) -> Value {
    if b.iter().all(|x| x.is_ascii_graphic() || *x == 32) {
        json!(String::from_utf8_lossy(b))
    } else {
        Value::Null
    }
}
struct Reader {
    source: BufReader<File>,
    left: u32,
    tracks: Vec<Value>,
}
impl Reader {
    fn read<const N: usize>(&mut self, pos: u64, end: u64) -> io::Result<[u8; N]> {
        if pos > end || end - pos < N as u64 || self.left == 0 {
            return Err(bad("truncated or excessive media header"));
        }
        self.left -= 1;
        let mut data = [0; N];
        self.source.seek(SeekFrom::Start(pos))?;
        self.source.read_exact(&mut data)?;
        Ok(data)
    }
    fn track(&mut self, track: Value) -> io::Result<()> {
        if self.tracks.len() >= 128 {
            return Err(bad("too many media tracks"));
        }
        self.tracks.push(track);
        Ok(())
    }

    fn iso(&mut self, mut pos: u64, end: u64, depth: u8, out: &mut Value) -> io::Result<()> {
        if depth > 7 {
            return Err(bad("excessive movie box nesting"));
        }
        while pos < end {
            let header = self.read::<8>(pos, end)?;
            let mut start = pos + 8;
            let size = match be(&header[..4]) {
                0 => end - pos,
                1 => {
                    let wide = self.read::<8>(start, end)?;
                    start += 8;
                    be(&wide)
                }
                other => other,
            };
            if size < start - pos || size > end - pos {
                return Err(bad("invalid movie box size"));
            }
            pos += size;
            match &header[4..] {
                b"moov" | b"mdia" | b"minf" | b"stbl" => self.iso(start, pos, depth + 1, out)?,
                b"trak" => {
                    let mut track = json!({});
                    self.iso(start, pos, depth + 1, &mut track)?;
                    if track["kind"] == "video" {
                        if let (Some(frames), Some(ms)) =
                            (track["samples"].as_u64(), track["duration_ms"].as_u64())
                            && ms > 0
                        {
                            track["fps"] = json!(frames as f64 * 1000. / ms as f64);
                        }
                        track["frames"] = track["samples"].clone();
                    }
                    self.track(track)?;
                }
                b"mvhd" | b"mdhd" => {
                    let version = self.read::<1>(start, pos)?[0];
                    let (scale, ticks) = match version {
                        0 => {
                            let a = self.read::<8>(start + 12, pos)?;
                            (be(&a[..4]), be(&a[4..]))
                        }
                        1 => {
                            let a = self.read::<12>(start + 20, pos)?;
                            (be(&a[..4]), be(&a[4..]))
                        }
                        _ => return Err(bad("unsupported movie header version")),
                    };
                    if scale > 0
                        && ticks
                            != if version == 0 {
                                u32::MAX as u64
                            } else {
                                u64::MAX
                            }
                    {
                        out["duration_ms"] = json!(ticks.checked_mul(1000).map(|t| t / scale));
                    }
                }
                b"tkhd" if pos - start >= 8 => {
                    let a = self.read::<8>(pos - 8, pos)?;
                    if be(&a[..2]) > 0 && be(&a[4..6]) > 0 {
                        out["width"] = json!(be(&a[..2]));
                        out["height"] = json!(be(&a[4..6]));
                    }
                }
                b"hdlr" if depth == 3 => {
                    let kind = self.read::<4>(start + 8, pos)?;
                    out["kind"] = json!(match &kind {
                        b"vide" => "video",
                        b"soun" => "audio",
                        _ => "other",
                    });
                }
                b"stsd" if pos - start >= 16 => {
                    let a = self.read::<16>(start, pos)?;
                    if be(&a[4..8]) == 0 {
                        continue;
                    }
                    let n = be(&a[8..12]);
                    if n < 8 || n > pos - start - 8 {
                        return Err(bad("invalid sample description"));
                    }
                    out["codec"] = fourcc(&a[12..16]);
                    if out["kind"] == "audio" && n >= 36 {
                        let d = self.read::<12>(start + 32, pos)?;
                        out["channels"] = json!(be(&d[..2]));
                        out["sample_rate"] = json!(be(&d[8..10]));
                    }
                    if out["kind"] == "video" && n >= 36 {
                        let d = self.read::<4>(start + 40, pos)?;
                        out["width"] = json!(be(&d[..2]));
                        out["height"] = json!(be(&d[2..]));
                    }
                }
                b"stsz" | b"stz2" => out["samples"] = json!(be(&self.read::<4>(start + 8, pos)?)),
                _ => {}
            }
        }
        Ok(())
    }

    fn avi(&mut self, mut pos: u64, end: u64, depth: u8, out: &mut Value) -> io::Result<()> {
        if depth > 3 {
            return Err(bad("excessive AVI list nesting"));
        }
        while pos < end {
            let h = self.read::<8>(pos, end)?;
            let start = pos + 8;
            let size = le(&h[4..]);
            if size > end - start {
                return Err(bad("invalid AVI chunk size"));
            }
            let last = start + size;
            pos = last + size % 2;
            match &h[..4] {
                b"LIST" => match &self.read::<4>(start, last)? {
                    b"hdrl" => self.avi(start + 4, last, depth + 1, out)?,
                    b"strl" => {
                        let mut track = json!({});
                        self.avi(start + 4, last, depth + 1, &mut track)?;
                        self.track(track)?;
                    }
                    _ => {}
                },
                b"avih" => {
                    let d = self.read::<40>(start, last)?;
                    let us = le(&d[..4]);
                    let frames = le(&d[16..20]);
                    out["width"] = json!(le(&d[32..36]));
                    out["height"] = json!(le(&d[36..40]));
                    out["frames"] = json!(frames);
                    if us > 0 {
                        out["fps"] = json!(1e6 / us as f64);
                        out["duration_ms"] = json!(frames * us / 1000);
                    }
                }
                b"strh" => {
                    let d = self.read::<36>(start, last)?;
                    out["kind"] = json!(match &d[..4] {
                        b"vids" => "video",
                        b"auds" => "audio",
                        _ => "other",
                    });
                    out["codec"] = fourcc(&d[4..8]);
                    let (scale, rate, count) = (le(&d[20..24]), le(&d[24..28]), le(&d[32..36]));
                    if out["kind"] == "video" && scale > 0 && rate > 0 {
                        out["fps"] = json!(rate as f64 / scale as f64);
                        out["frames"] = json!(count);
                        out["duration_ms"] =
                            json!((scale * count).checked_mul(1000).map(|v| v / rate));
                    }
                }
                b"strf" if out["kind"] == "audio" => {
                    let d = self.read::<16>(start, last)?;
                    out["encoding_code"] = json!(le(&d[..2]));
                    out["channels"] = json!(le(&d[2..4]));
                    out["sample_rate"] = json!(le(&d[4..8]));
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn vint(&mut self, pos: &mut u64, end: u64, size: bool) -> io::Result<Option<u64>> {
        let first = self.read::<1>(*pos, end)?[0];
        *pos += 1;
        let count = first.leading_zeros();
        if count >= 8 || (!size && count >= 4) {
            return Err(bad("invalid EBML integer"));
        }
        let mut value = u64::from(if size { first & (0x7f >> count) } else { first });
        for _ in 0..count {
            value = (value << 8) | u64::from(self.read::<1>(*pos, end)?[0]);
            *pos += 1;
        }
        Ok(if size && value == (1u64 << (7 * (count + 1))) - 1 {
            None
        } else {
            Some(value)
        })
    }

    fn matroska(&mut self, mut pos: u64, end: u64, depth: u8, out: &mut Value) -> io::Result<()> {
        if depth > 6 {
            return Err(bad("excessive EBML element nesting"));
        }
        let mut scale = 1_000_000;
        let mut duration = None;
        while pos < end {
            let id = self
                .vint(&mut pos, end, false)?
                .ok_or_else(|| bad("missing EBML element identifier"))?;
            let size = self.vint(&mut pos, end, true)?;
            if size.is_none() && !matches!(id, 0x18538067 | 0x1f43b675) {
                return Err(bad("unknown EBML header size"));
            }
            let size = size.unwrap_or(end - pos);
            if size > end - pos {
                return Err(bad("invalid EBML element bounds"));
            }
            let start = pos;
            pos += size;
            match id {
                0x18538067 | 0x1549a966 | 0x1654ae6b | 0xe0 | 0xe1 => {
                    self.matroska(start, pos, depth + 1, out)?
                }
                0xae => {
                    let mut track = json!({});
                    self.matroska(start, pos, depth + 1, &mut track)?;
                    self.track(track)?;
                }
                0x1f43b675 if !self.tracks.is_empty() => break, // first Cluster
                0xb0 | 0xba | 0x83 | 0xd7 | 0x23e383 | 0x2ad7b1 | 0x9f | 0x6264
                    if (1..=8).contains(&size) =>
                {
                    let mut data = [0; 8];
                    for i in 0..size {
                        data[i as usize] = self.read::<1>(start + i, pos)?[0];
                    }
                    let n = be(&data[..size as usize]);
                    match id {
                        0x2ad7b1 => scale = n,
                        0xb0 => out["width"] = json!(n),
                        0xba => out["height"] = json!(n),
                        0x83 => {
                            out["kind"] = json!(match n {
                                1 => "video",
                                2 => "audio",
                                _ => "other",
                            })
                        }
                        0x23e383 if n > 0 && out["kind"] == "video" => {
                            out["fps"] = json!(1e9 / n as f64)
                        }
                        0x9f => out["channels"] = json!(n),
                        0x6264 => out["bits_per_sample"] = json!(n),
                        _ => {}
                    }
                }
                0x86 if (1..=64).contains(&size) => {
                    let mut data = [0; 64];
                    for i in 0..size {
                        data[i as usize] = self.read::<1>(start + i, pos)?[0];
                    }
                    out["codec"] = fourcc(&data[..size as usize]);
                }
                0x4489 | 0xb5 if size == 4 || size == 8 => {
                    let n = if size == 4 {
                        f32::from_be_bytes(self.read::<4>(start, pos)?) as f64
                    } else {
                        f64::from_be_bytes(self.read::<8>(start, pos)?)
                    };
                    if !n.is_finite() || n <= 0. {
                        return Err(bad("invalid EBML media timing"));
                    }
                    if id == 0xb5 {
                        out["sample_rate"] = json!(n.round() as u64)
                    } else {
                        duration = Some(n)
                    }
                }
                _ => {}
            }
        }
        if let Some(t) = duration {
            let ms = t * scale as f64 / 1e6;
            if ms.is_finite() && ms <= u64::MAX as f64 {
                out["duration_ms"] = json!(ms.round() as u64);
            }
        }
        Ok(())
    }
}

pub(super) fn inspect(path: &Path, format: &str) -> io::Result<Value> {
    let file = regular(path)?;
    let size = file.metadata()?.len();
    let mut reader = Reader {
        source: BufReader::new(file),
        left: 200_000,
        tracks: Vec::new(),
    };
    let mut out = json!({});
    match format {
        "mkv" | "webm" => {
            if reader.read::<4>(0, size)? != [0x1a, 0x45, 0xdf, 0xa3] {
                return Err(bad("missing EBML header"));
            }
            reader.matroska(0, size, 0, &mut out)?;
            out["inspection"] = json!("Matroska segment info and tracks");
        }
        "avi" => {
            let h = reader.read::<12>(0, size)?;
            let end = le(&h[4..8]) + 8;
            if &h[..4] != b"RIFF" || &h[8..] != b"AVI " || end > size {
                return Err(bad("invalid AVI RIFF header"));
            }
            reader.avi(12, end, 0, &mut out)?;
            out["inspection"] = json!("AVI stream headers");
        }
        _ => {
            reader.iso(0, size, 0, &mut out)?;
            out["inspection"] = json!("ISO media movie and sample descriptions");
        }
    }
    if reader.tracks.is_empty() {
        return Err(bad("missing media tracks"));
    }
    for kind in ["video", "audio"] {
        let Some(track) = reader.tracks.iter().find(|t| t["kind"] == kind) else {
            continue;
        };
        out[format!("{kind}_codec")] = track["codec"].clone();
        let fields: &[&str] = if kind == "video" {
            &["width", "height", "frames", "fps"]
        } else {
            &["sample_rate", "channels"]
        };
        for &key in fields {
            if !track[key].is_null() {
                out[key] = track[key].clone();
            }
        }
        if out["duration_ms"].is_null() {
            out["duration_ms"] = track["duration_ms"].clone();
        }
    }
    out["tracks"] = Value::Array(reader.tracks);
    Ok(out)
}
