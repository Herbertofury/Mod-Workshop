//! Read sample counts and timing from audio headers. No waveform decoding or tag interpretation.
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
fn stats(codec: &str, rate: u64, channels: u64, count: Option<u64>) -> io::Result<Value> {
    if rate == 0 || rate > 3_000_000 || !(1..=256).contains(&channels) {
        return Err(bad("invalid sample rate or channel count"));
    }
    let ms = count.and_then(|c| c.checked_mul(1000)).map(|s| s / rate);
    Ok(
        json!({"codec":codec,"sample_rate":rate,"channels":channels,"samples":count,"duration_ms":ms}),
    )
}
fn flac(mut file: File) -> io::Result<Value> {
    let mut h = [0; 42];
    file.read_exact(&mut h)?;
    if &h[..4] != b"fLaC" || h[4] & 127 != 0 || be(&h[5..8]) != 34 {
        return Err(bad("missing FLAC STREAMINFO"));
    }
    let info = be(&h[18..26]);
    let count = info & 0xf_ffff_ffff;
    let mut out = stats(
        "FLAC",
        info >> 44,
        ((info >> 41) & 7) + 1,
        (count != 0).then_some(count),
    )?;
    out["bits_per_sample"] = json!(((info >> 36) & 31) + 1);
    out["inspection"] = json!("FLAC STREAMINFO");
    Ok(out)
}

fn aiff(mut file: File) -> io::Result<Value> {
    let mut h = [0; 12];
    file.read_exact(&mut h)?;
    let len = be(&h[4..8]) + 8;
    if &h[..4] != b"FORM" || !matches!(&h[8..], b"AIFF" | b"AIFC") || len > file.metadata()?.len() {
        return Err(bad("invalid AIFF form"));
    }
    let mut pos = 12;
    for _ in 0..4096 {
        if pos + 8 > len {
            break;
        }
        let mut chunk = [0; 8];
        file.read_exact(&mut chunk)?;
        let n = be(&chunk[4..]);
        pos += 8 + n + n % 2;
        if pos > len {
            return Err(bad("truncated AIFF chunk"));
        }
        if &chunk[..4] == b"COMM" && n >= 18 {
            let mut data = [0; 22];
            file.read_exact(&mut data[..n.min(22) as usize])?;
            let exponent = be(&data[8..10]) as i32 - 16383;
            let fraction = be(&data[10..18]);
            if !(0..=21).contains(&exponent) || fraction >> 63 != 1 {
                return Err(bad("invalid AIFF extended sample rate"));
            }
            let rate = (fraction as f64 * 2f64.powi(exponent - 63)).round() as u64;
            let codec = if &h[8..] == b"AIFC" && n >= 22 {
                std::str::from_utf8(&data[18..22]).unwrap_or("AIFC")
            } else {
                "PCM"
            };
            let mut out = stats(codec, rate, be(&data[..2]), Some(be(&data[2..6])))?;
            out["bits_per_sample"] = json!(be(&data[6..8]));
            out["inspection"] = json!("AIFF common chunk");
            return Ok(out);
        }
        file.seek(SeekFrom::Start(pos))?;
    }
    Err(bad("missing AIFF common chunk"))
}

fn ogg(mut file: File) -> io::Result<Value> {
    let mut h = [0; 27];
    file.read_exact(&mut h)?;
    if &h[..5] != b"OggS\0" || h[5] & 2 == 0 || h[26] == 0 {
        return Err(bad("missing Ogg beginning of stream"));
    }
    let mut seg = [0; 255];
    file.read_exact(&mut seg[..h[26] as usize])?;
    let mut id = [0; 30];
    let len = seg[0].min(30) as usize;
    file.read_exact(&mut id[..len])?;
    let (codec, rate, channels, skip) = if len >= 19 && &id[..8] == b"OpusHead" {
        ("Opus", 48000, u64::from(id[9]), le(&id[10..12]))
    } else if len == 30 && &id[..7] == b"\x01vorbis" && le(&id[7..11]) == 0 && id[29] & 1 == 1 {
        ("Vorbis", le(&id[12..16]), u64::from(id[11]), 0)
    } else {
        return Err(bad("unsupported Ogg stream identification"));
    };
    // One Ogg page is at most 65,307 bytes. Report unknown length for chained streams
    // or absent EOS, never guess from a bitrate.
    let mut tail = vec![0; file.metadata()?.len().min(65536) as usize];
    file.seek(SeekFrom::End(-(tail.len() as i64)))?;
    file.read_exact(&mut tail)?;
    let count = tail.windows(27).enumerate().rev().find_map(|(i, page)| {
        if &page[..5] != b"OggS\0" || page[5] & 4 == 0 || page[14..18] != h[14..18] {
            return None;
        }
        let start = i + 27;
        let end = start + page[26] as usize;
        let n: usize = tail.get(start..end)?.iter().map(|&x| x as usize).sum();
        let granule = le(&page[6..14]);
        (end + n == tail.len() && granule <= i64::MAX as u64)
            .then(|| granule.checked_sub(skip))
            .flatten()
    });
    let mut out = stats(codec, rate, channels, count)?;
    out["inspection"] = json!("Ogg identification and final granule");
    if codec == "Opus" {
        out["pre_skip"] = json!(skip);
        out["input_rate"] = json!(le(&id[12..16]));
    } else {
        let nominal = le(&id[20..24]);
        if (1..=i32::MAX as u64).contains(&nominal) {
            out["bitrate"] = json!(nominal);
        }
    }
    Ok(out)
}

struct Frame {
    rate: u64,
    channels: u64,
    bytes: u64,
    samples: u64,
}
fn frame(h: &[u8; 7], aac: bool) -> io::Result<Frame> {
    if h[0] != 255 || h[1] & 0xe0 != 0xe0 {
        return Err(bad("missing audio frame sync"));
    }
    if aac {
        let rates = [
            96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
        ];
        if h[1] & 0xf6 != 0xf0 {
            return Err(bad("invalid ADTS header"));
        }
        let rate = *rates
            .get(((h[2] >> 2) & 15) as usize)
            .ok_or_else(|| bad("unknown ADTS rate"))?;
        let cc = ((h[2] & 1) << 2) | (h[3] >> 6);
        let channels = if cc == 7 { 8 } else { cc.into() };
        let bytes = (be(&h[3..6]) >> 5) & 8191;
        let samples = 1024 * (u64::from(h[6] & 3) + 1);
        return Ok(Frame {
            rate,
            channels,
            bytes,
            samples,
        });
    }
    let version = (h[1] >> 3) & 3;
    let idx = (h[2] >> 2) & 3;
    if version == 1 || h[1] & 6 != 2 || idx == 3 {
        return Err(bad("invalid MPEG Layer III header"));
    }
    let rate = [44100u64, 48000, 32000][idx as usize]
        >> match version {
            3 => 0,
            2 => 1,
            _ => 2,
        };
    let kbps = if version == 3 {
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
        ]
    } else {
        [
            0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
        ]
    }[(h[2] >> 4) as usize];
    let samples = if version == 3 { 1152 } else { 576 };
    let bytes = samples * 125 * kbps / rate + u64::from((h[2] >> 1) & 1);
    let channels = if h[3] >> 6 == 3 { 1 } else { 2 };
    Ok(Frame {
        rate,
        channels,
        bytes,
        samples,
    })
}

fn gapless(bytes: &[u8], frame: &Frame) -> Option<(u64, u64)> {
    let start = 4 + match (frame.samples == 1152, frame.channels == 1) {
        (true, true) => 17,
        (true, false) => 32,
        (false, true) => 9,
        (false, false) => 17,
    };
    let tag = bytes.get(start..)?;
    if !matches!(tag.get(..4)?, b"Xing" | b"Info") {
        return None;
    }
    let flags = be(tag.get(4..8)?);
    if flags & 1 == 0 {
        return None;
    }
    let frames = be(tag.get(8..12)?);
    let offset = 12
        + (if flags & 2 != 0 { 4 } else { 0 })
        + (if flags & 4 != 0 { 100 } else { 0 })
        + (if flags & 8 != 0 { 4 } else { 0 });
    let trim = if let Some(info) = tag.get(offset..offset + 24)
        && matches!(&info[..4], b"LAME" | b"Lavc" | b"Lavf")
    {
        let t = be(&info[21..24]);
        (t >> 12) + (t & 4095)
    } else {
        0
    };
    Some((frames, trim))
}

fn framed(file: File, aac: bool) -> io::Result<Value> {
    let size = file.metadata()?.len();
    let mut input = BufReader::new(file);
    let mut id = [0; 10];
    input.read_exact(&mut id)?;
    let mut pos = 0;
    if &id[..3] == b"ID3" {
        if id[6..].iter().any(|&x| x >= 128) {
            return Err(bad("invalid ID3 size"));
        }
        pos = 10 + id[6..].iter().fold(0u64, |n, &x| n << 7 | u64::from(x));
        if id[3] == 4 && id[5] & 16 != 0 {
            pos += 10
        }
    }
    input.seek(SeekFrom::Start(pos))?;
    let mut first = None;
    let mut count = 0;
    let mut total = 0;
    let mut gap = None;
    while pos + 7 <= size && count < 1_000_000 {
        let mut h = [0; 7];
        input.read_exact(&mut h)?;
        if &h[..3] == b"TAG" && size - pos == 128 {
            pos = size;
            break;
        }
        if &h[..3] == b"APE" || &h[..3] == b"ID3" {
            break;
        }
        let f = frame(&h, aac)?;
        if f.bytes < 7 || f.bytes > size - pos {
            return Err(bad("truncated audio frame"));
        }
        let props = (f.rate, f.channels);
        if *first.get_or_insert(props) != props {
            return Err(bad("inconsistent audio frame format"));
        }
        if count == 0 && !aac {
            let mut head = vec![0; f.bytes as usize];
            head[..7].copy_from_slice(&h);
            input.read_exact(&mut head[7..])?;
            gap = gapless(&head, &f);
        } else {
            input.seek_relative((f.bytes - 7) as i64)?;
        }
        pos += f.bytes;
        count += 1;
        if count > 1 || gap.is_none() {
            total += f.samples;
        }
    }
    let (rate, channels) = first.ok_or_else(|| bad("no audio frames"))?;
    if let Some((frames, trim)) = gap
        && frames + 1 == count
    {
        total = total
            .checked_sub(trim)
            .ok_or_else(|| bad("invalid gapless trim"))?;
    }
    let complete = size == pos;
    let mut out = stats(
        if aac { "AAC" } else { "MP3" },
        rate,
        channels,
        complete.then_some(total),
    )?;
    out["inspection"] = json!(if aac {
        "ADTS audio frames"
    } else {
        "MPEG Layer III frames"
    });
    out["complete"] = json!(complete);
    out["audio_frames"] = json!(count - u64::from(gap.is_some()));
    Ok(out)
}

pub(super) fn inspect(path: &Path, format: &str) -> io::Result<Value> {
    let file = regular(path)?;
    match format {
        "flac" => flac(file),
        "aiff" | "aif" => aiff(file),
        "ogg" | "opus" => ogg(file),
        "mp3" | "aac" => framed(file, format == "aac"),
        _ => Err(bad("unsupported audio format")),
    }
}
