//! Read the Blender block directory. Never resolve ID pointers, linked libraries or script data.
#![forbid(unsafe_code)]
fn bad(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
use image::RgbaImage;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, BufReader, Read, Seek},
};

const MAX_DECODED: u64 = 256 << 20;
const MAX_BLOCKS: u64 = 1_000_000;
const MAX_THUMB: u32 = 2048;

struct Header {
    version: u16,
    big: bool,
    size: usize,
}
impl Header {
    fn parse(reader: &mut impl Read) -> io::Result<Self> {
        let mut bytes = [0u8; 17];
        reader.read_exact(&mut bytes[..12])?;
        if &bytes[..7] != b"BLENDER" {
            return Err(bad("missing Blender signature"));
        }
        let (order, version, size) = match bytes[7] {
            b'-' | b'_' => (8, &bytes[9..12], if bytes[7] == b'_' { 20 } else { 24 }),
            b'1' if bytes[8] == b'7' && &bytes[9..12] == b"-01" => {
                reader.read_exact(&mut bytes[12..])?;
                (12, &bytes[13..17], 32)
            }
            _ => return Err(bad("unsupported Blender header version")),
        };
        if !version.iter().all(u8::is_ascii_digit) || !matches!(bytes[order], b'v' | b'V') {
            return Err(bad("invalid Blender header"));
        }
        Ok(Header {
            version: version.iter().fold(0, |n, x| 10 * n + u16::from(x - b'0')),
            big: bytes[order] == b'V',
            size,
        })
    }
    fn word(&self, bytes: &[u8]) -> u32 {
        let word = bytes[..4].try_into().unwrap();
        if self.big {
            u32::from_be_bytes(word)
        } else {
            u32::from_le_bytes(word)
        }
    }
    fn len(&self, bytes: &[u8; 32]) -> u64 {
        if self.size != 32 {
            return self.word(&bytes[4..]).into();
        }
        let len = bytes[16..24].try_into().unwrap();
        if self.big {
            u64::from_be_bytes(len)
        } else {
            u64::from_le_bytes(len)
        }
    }
}

/// Decode the first self-contained TEST block in trusted bytes or an initial file prefix.
/// The decoded prefix is capped at 32 MiB to bound discovery work on compressed input.
pub fn thumbnail(bytes: &[u8]) -> io::Result<RgbaImage> {
    decode(io::Cursor::new(bytes), true, 32 << 20)?
        .1
        .ok_or_else(|| bad("No Blender thumbnail found in the inspected prefix"))
}

/// Inspect a seekable source. With pixels enabled, decoding stops after the first valid preview.
pub fn inspect(file: impl Read + Seek, pixels: bool) -> io::Result<(Value, Option<RgbaImage>)> {
    decode(file, pixels, MAX_DECODED)
}

fn decode(
    mut file: impl Read + Seek,
    pixels: bool,
    limit: u64,
) -> io::Result<(Value, Option<RgbaImage>)> {
    file.rewind()?;
    let mut sig = [0; 4];
    file.read_exact(&mut sig)?;
    file.rewind()?;
    let (source, compression): (Box<dyn Read + '_>, _) = match sig {
        [0x28, 0xb5, 0x2f, 0xfd] => {
            let mut reader = zstd::Decoder::new(file)?;
            reader.window_log_max(25)?;
            (Box::new(reader), "Zstandard")
        }
        [0x1f, 0x8b, 8, _] => (Box::new(flate2::read::MultiGzDecoder::new(file)), "gzip"),
        _ => (Box::new(file), "none"),
    };
    let mut reader = BufReader::new(source).take(limit);
    let header = Header::parse(&mut reader)?;
    let mut summary = json!({"inspection":"Blender data blocks","version":format!("{}.{}",header.version/100,header.version%100),
        "pointer_bits":if header.size==20{32}else{64},"byte_order":if header.big{"big"}else{"little"},"compression":compression,
        "block_header_bytes":header.size,"complete":false});
    let mut counts = BTreeMap::<&str, u64>::new();
    let mut thumbnail = None;
    let mut blocks = 0;
    while blocks < MAX_BLOCKS && reader.limit() >= header.size as u64 {
        let mut block = [0u8; 32];
        reader.read_exact(&mut block[..8])?;
        if &block[..4] == b"ENDB" {
            summary["complete"] = json!(true);
            break;
        }
        reader.read_exact(&mut block[8..header.size])?;
        let mut len = header.len(&block);
        if len > reader.limit() {
            break;
        }
        blocks += 1;
        match &block[..4] {
            b"TEST" if len >= 8 => {
                let mut dims = [0; 8];
                reader.read_exact(&mut dims)?;
                len -= 8;
                let (w, h) = (header.word(&dims), header.word(&dims[4..]));
                if w > 0 && h > 0 && w <= MAX_THUMB && h <= MAX_THUMB && len == u64::from(w * h * 4)
                {
                    summary["thumbnail"] = json!({"width":w,"height":h});
                    if pixels {
                        let mut rgba = RgbaImage::new(w, h);
                        reader.read_exact(&mut rgba)?;
                        image::imageops::flip_vertical_in_place(&mut rgba);
                        thumbnail = Some(rgba);
                        break;
                    }
                }
            }
            b"REND" if len >= 8 && summary["frame_start"].is_null() => {
                let mut range = [0; 8];
                reader.read_exact(&mut range)?;
                len -= 8;
                summary["frame_start"] = json!(header.word(&range) as i32);
                summary["frame_end"] = json!(header.word(&range[4..]) as i32);
            }
            b"DNA1" => summary["schema_present"] = json!(true),
            [a, b, 0, 0] | [0, 0, a, b] => {
                let name = match &[*a, *b] {
                    b"OB" => "objects",
                    b"ME" => "meshes",
                    b"MA" => "materials",
                    b"SC" => "scenes",
                    b"IM" => "images",
                    b"CA" => "cameras",
                    b"LA" => "lights",
                    b"AR" => "armatures",
                    b"AC" => "animations",
                    b"TE" => "textures",
                    b"SO" => "sounds",
                    b"CU" => "curves",
                    b"GR" => "collections",
                    b"LI" => "linked_libraries",
                    b"TX" => "text_blocks",
                    b"NT" => "node_trees",
                    b"WO" => "worlds",
                    b"KE" => "shape_keys",
                    _ => "other_ids",
                };
                *counts.entry(name).or_default() += 1;
            }
            _ => {}
        }
        if io::copy(&mut reader.by_ref().take(len), &mut io::sink())? != len {
            return Err(bad("truncated Blender data block"));
        }
    }
    summary["blocks"] = json!(blocks);
    for (k, n) in counts {
        summary[k] = json!(n)
    }
    if summary["complete"] != true {
        summary["inspection_note"] = json!("partial block directory at the inspection limit");
    }
    Ok((summary, thumbnail))
}
