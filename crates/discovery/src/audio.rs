//! Short public audio previews and the Kenney Interface Sounds catalog.
//! The sound bytes in that catalog serve both playback and file delivery.
//! A listing thumbnail is a derivative of verified PCM, never a placeholder.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, require_positive, strings},
    transfer,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use lewton::inside_ogg::OggStreamReader;
use serde_json::{Value, json};
use std::io::Cursor;

pub(super) const CATALOG: &str = "https://hipdiscovery.github.io/Free-Sound-Effects/catalog.json";
const BASE: &str = "https://hipdiscovery.github.io/Free-Sound-Effects/";
const CREATOR: &str = "https://kenney.nl/assets/interface-sounds";
const SOURCE: Source = Source::FreeSoundEffects;
const MAX_CUE_BYTES: u64 = 256 * 1024;

fn file_name(id: &str) -> Result<String> {
    let (name, sequence) = id
        .strip_prefix("kenney-interface-")
        .and_then(|s| s.split_once('-'))
        .ok_or("Unknown cue collection")?;
    if name.is_empty()
        || !name.bytes().all(|b| b.is_ascii_lowercase())
        || sequence.len() != 3
        || !sequence.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("Unexpected cue identity".into());
    }
    Ok(format!("{name}_{sequence}.ogg"))
}

fn sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

pub(super) fn parse(body: &Value) -> Result<Vec<RemoteAsset>> {
    let pack = body["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["id"] == "kenney-interface")
        .ok_or("Missing Kenney source evidence")?;
    if body["schemaVersion"] != 1
        || pack["url"] != CREATOR
        || pack["creator"] != "Kenney"
        || pack["license"] != "CC0-1.0"
        || pack["licenseUrl"] != "https://creativecommons.org/publicdomain/zero/1.0/"
        || pack["redistributionVerified"] != true
        || pack["bundledLicense"] != "licenses/kenney-interface.txt"
        || !sha256(require(pack, "archiveSha256")?)
    {
        return Err("Sound catalog or license needs review".into());
    }
    let sounds = body["sounds"].as_array().ok_or("Missing sound catalog")?;
    let mut rows = Vec::new();
    for row in sounds.iter().filter(|s| s["sourceId"] == pack["id"]) {
        let id = require(row, "id")?;
        let file = file_name(id)?;
        let path = format!("audio/kenney-interface/{file}");
        let bytes = require_positive(row, "bytes")?;
        let hash = require(row, "sha256")?;
        if row["creator"] != pack["creator"]
            || row["sourceUrl"] != pack["url"]
            || row["license"] != pack["license"]
            || row["originalFilename"] != file
            || row["path"] != path
            || !sha256(hash)
            || bytes > MAX_CUE_BYTES
            || !row["durationSeconds"]
                .as_f64()
                .is_some_and(|v| v > 0.0 && v <= 30.0)
            || !(1..=2).contains(&require_positive(row, "channels")?)
            || !(8_000..=192_000).contains(&require_positive(row, "sampleRate")?)
        {
            return Err("Unverified sound entry in Kenney collection".into());
        }
        let mut asset = initial(
            SOURCE,
            id,
            require(row, "title")?,
            "Sound Effect",
            &format!("{BASE}licenses/kenney-interface.txt"),
        )?;
        asset.creator = require(row, "creator")?.to_owned();
        asset.tags = strings(&row["tags"]);
        asset.version = Some(hash.to_ascii_lowercase());
        asset.metadata = json!({
            "category":row["category"], "durationSeconds":row["durationSeconds"],
            "channels":row["channels"], "sampleRate":row["sampleRate"], "codec":"Vorbis",
            "info_url":CATALOG, "creator_url":"https://kenney.nl/", "original_url":CREATOR,
            "original_filename":file, "collection":pack["title"], "publisher":"Free Sound Effects",
            "source_id":pack["id"], "archive_sha256":pack["archiveSha256"],
            "catalog_updated":body["updated"],"license_checked":pack["checkedOn"],
            "license_evidence":"item, source and bundled original license",
            "license_deed":pack["licenseUrl"], "sha256":asset.version,
            "preview_type":"audio/ogg",
        });
        let url = format!("{BASE}{path}");
        asset.preview_url = Some(url.clone());
        asset.variants.push(Variant {
            id: "ogg".into(),
            filename: file,
            format: "ogg".into(),
            bytes: Some(bytes),
            url,
            ..Default::default()
        });
        rows.push(asset);
    }
    if rows.is_empty() {
        return Err("No verified sounds available".into());
    }
    Ok(rows)
}

pub(super) fn valid_url(url: &reqwest::Url) -> bool {
    url.as_str()
        .strip_prefix(BASE)
        .and_then(|s| s.strip_prefix("audio/kenney-interface/"))
        .and_then(|s| s.strip_suffix(".ogg"))
        .is_some_and(|name| {
            file_name(&format!("kenney-interface-{}", name.replace('_', "-")))
                .is_ok_and(|expected| expected == format!("{name}.ogg"))
        })
}

/// Return a verified Ogg or WAV cue for a playback action. No player is
/// launched. A caller cannot substitute an arbitrary local manifest URL.
pub fn audio_preview(asset: &RemoteAsset) -> Result<Vec<u8>> {
    if Source::parse(&asset.source)? == Source::FreesoundLoops {
        return crate::loops::playback(asset);
    }
    if !matches!(
        Source::parse(&asset.source)?,
        SOURCE | Source::Kenney | Source::OgaKenney | Source::Superpowers | Source::Commons
    ) {
        return Err("No audio preview available for this source".into());
    }
    transfer::verified_clip(asset, "ogg")
}

pub(super) fn is_vorbis(head: &[u8]) -> bool {
    head.starts_with(b"OggS\0\x02")
        && head.get(26) == Some(&1)
        && head.get(28..35) == Some(b"\x01vorbis")
}

fn decode_vorbis(bytes: &[u8]) -> Result<Vec<u16>> {
    let mut decoder =
        OggStreamReader::new(Cursor::new(bytes)).map_err(|_| "Invalid Ogg Vorbis headers")?;
    let channels = decoder.ident_hdr.audio_channels as usize;
    let rate = decoder.ident_hdr.audio_sample_rate as usize;
    if !(1..=2).contains(&channels) || !(8_000..=192_000).contains(&rate) {
        return Err("Preview supports mono or stereo Ogg Vorbis".into());
    }
    let serial = decoder.stream_serial();
    let mut peaks = Vec::new();
    let limit = (rate * 60).min(4_000_000);
    for _ in 0..16_384 {
        let Some(packet) = decoder
            .read_dec_packet_itl()
            .map_err(|_| "Invalid Vorbis audio data")?
        else {
            if peaks.is_empty() {
                return Err("Empty audio clip".into());
            }
            return Ok(peaks);
        };
        if decoder.stream_serial() != serial || peaks.len() + packet.len() / channels > limit {
            return Err("Waveform preview requires a single short clip".into());
        }
        peaks.extend(packet.chunks_exact(channels).map(|frame| {
            frame
                .iter()
                .map(|s| s.unsigned_abs())
                .max()
                .unwrap_or_default()
        }));
    }
    Err("Too many Ogg packets to preview".into())
}

/// Decode bounded, uncompressed 16-bit RIFF PCM without a media process.
/// All integers are little-endian. Chunks include an optional alignment byte.
fn decode_pcm(bytes: &[u8]) -> Result<Vec<u16>> {
    fn word(x: &[u8], n: usize) -> u16 {
        u16::from_le_bytes(x[n..n + 2].try_into().expect("checked length"))
    }
    fn number(x: &[u8], n: usize) -> usize {
        u32::from_le_bytes(x[n..n + 4].try_into().expect("checked length")) as usize
    }
    if bytes.len() < 44
        || !bytes.starts_with(b"RIFF")
        || &bytes[8..12] != b"WAVE"
        || number(bytes, 4) != bytes.len() - 8
    {
        return Err("Expected one complete RIFF WAV".into());
    }
    let mut spec = None;
    let mut data = None;
    let mut remaining = &bytes[12..];
    for _ in 0..128 {
        if remaining.is_empty() {
            break;
        }
        if remaining.len() < 8 {
            return Err("Truncated WAV chunk header".into());
        }
        let size = number(remaining, 4);
        if size > remaining.len() - 8 {
            return Err("Truncated WAV data".into());
        }
        let payload = &remaining[8..8 + size];
        match &remaining[..4] {
            b"fmt " => {
                if spec.is_some() || size < 16 || word(payload, 0) != 1 || word(payload, 14) != 16 {
                    return Err("Expected one PCM 16-bit WAV format".into());
                }
                let channels = word(payload, 2) as usize;
                let rate = number(payload, 4);
                let block = channels * 2;
                if !(1..=2).contains(&channels)
                    || !(8_000..=192_000).contains(&rate)
                    || number(payload, 8) != rate * block
                    || word(payload, 12) as usize != block
                {
                    return Err("Unsupported WAV layout".into());
                }
                spec = Some((rate, block));
            }
            b"data" if data.is_some() => return Err("Multiple WAV data sections".into()),
            b"data" => data = Some(payload),
            _ => (),
        }
        remaining = remaining
            .get(8 + size + size % 2..)
            .ok_or("Truncated WAV alignment byte")?;
    }
    let (rate, block) = spec.ok_or("Missing WAV format")?;
    let data = data.ok_or("Missing WAV samples")?;
    if !remaining.is_empty()
        || data.is_empty()
        || !data.len().is_multiple_of(block)
        || data.len() / block > rate * 60
    {
        return Err("Unsupported WAV length".into());
    }
    Ok(data
        .chunks_exact(block)
        .map(|frame| {
            frame
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs())
                .max()
                .unwrap_or_default()
        })
        .collect())
}

pub(super) const BARS: usize = 120;
const W: usize = 512;
const H: usize = 192;

/// Render a compact waveform PNG from a short PCM WAV or Ogg Vorbis
/// cue. No playback or external process. The vertical scale uses peak level.
pub fn waveform(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() > 4 << 20 {
        return Err("Audio preview exceeds 4 MiB".into());
    }
    let peaks = if is_vorbis(bytes) {
        std::panic::catch_unwind(|| decode_vorbis(bytes))
            .map_err(|_| "Could not decode Vorbis clip")??
    } else if bytes.starts_with(b"RIFF") {
        decode_pcm(bytes)?
    } else {
        return Err("Expected a short Ogg Vorbis or 16-bit PCM WAV clip".into());
    };
    let scale = usize::from(peaks.iter().max().copied().unwrap_or_default()).max(1);
    let mut heights = [0; BARS];
    for (bar, h) in heights.iter_mut().enumerate() {
        let start = peaks.len() * bar / BARS;
        let end = (peaks.len() * (bar + 1) / BARS).max(start + 1);
        let peak = usize::from(peaks[start..end].iter().max().copied().unwrap_or_default());
        *h = (1 + peak * (H / 2 - 12) / scale) as u8;
    }
    render_bars(&heights)
}

pub(super) fn render_envelope(encoded: &str) -> Result<Vec<u8>> {
    let mut bars = [0; BARS];
    if STANDARD.decode_slice(encoded, &mut bars) != Ok(BARS) {
        return Err("Invalid waveform envelope".into());
    }
    render_bars(&bars)
}

pub(super) fn render_bars(heights: &[u8; BARS]) -> Result<Vec<u8>> {
    let mut pixels = vec![0u8; W * H * 4];
    for (bar, h) in heights.iter().enumerate() {
        let height = usize::from(*h);
        if !(1..=H / 2 - 11).contains(&height) {
            return Err("Invalid waveform envelope".into());
        }
        for y in H / 2 - height..H / 2 + height {
            let color = if y < H / 2 {
                [114, 202, 232, 255]
            } else {
                [80, 153, 194, 245]
            };
            for x in 16 + 4 * bar..19 + 4 * bar {
                let i = (y * W + x) * 4;
                pixels[i..i + 4].copy_from_slice(&color);
            }
        }
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, W as u32, H as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut output = encoder.write_header().map_err(|e| e.to_string())?;
        output
            .write_image_data(&pixels)
            .map_err(|e| e.to_string())?;
        output.finish().map_err(|e| e.to_string())?;
    }
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_pcm_and_alignment() {
        let mut bytes=b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data\x04\0\0\0\0\x80\xff\x7f".to_vec();
        assert_eq!(decode_pcm(&bytes).unwrap(), [32768, 32767]);
        assert!(waveform(&bytes).unwrap().starts_with(b"\x89PNG"));
        bytes[40] = 0xff;
        assert!(waveform(&bytes).is_err());
        bytes[40] = 4;
        bytes[34] = 8;
        assert!(waveform(&bytes).is_err());
        assert!(render_bars(&[255; BARS]).is_err());
    }
    #[test]
    fn cue_routes_and_container() {
        assert_eq!(
            file_name("kenney-interface-click-001").unwrap(),
            "click_001.ogg"
        );
        for id in [
            "kenney-interface-",
            "kenney-interface-click-../",
            "kenney-interface-1-123",
            "x",
        ] {
            assert!(file_name(id).is_err());
        }
        assert!(waveform(b"OggS").is_err());
        assert!(parse(&json!({"schemaVersion":1,"sources":[]})).is_err());
    }
}
