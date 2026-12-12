//! Selected CC0 WAV members from the Freesound Loop Dataset v1.0.
//! Only exact ranges from this open, immutable Zenodo record are read.
//! Neither a user-supplied URL nor a ZIP path can drive a network request.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, strings},
    audio, http,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::bufread::DeflateDecoder;
use reqwest::{StatusCode, Url, header};
use serde_json::{Value, json, value::RawValue};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    io::Read,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

pub(super) const RECORD: &str = "https://zenodo.org/api/records/3967852";
const FILE: &str = "https://zenodo.org/api/records/3967852/files/FSL10K.zip/content";
const DOI: &str = "10.5281/zenodo.3967852";
const RELEASE: &str = "2020-07-30";
const ARCHIVE_BYTES: u64 = 8_841_802_341;
const ARCHIVE_MD5: &str = "md5:c260a1203a82c1dda80ec1de75e5e23f";
const SOURCE: Source = Source::FreesoundLoops;
const CC0: &str = "https://creativecommons.org/publicdomain/zero/1.0/";
const META_RANGE: (u64, usize) = (8_837_574_961, 836_690);
const META_SHA: &str = "0d2632004bd9be56f4c492bd6e746ac2386d66e401b85547630ccebff199e5ee";
const JSON_BYTES: usize = 10_494_557;
const JSON_SHA: &str = "c97b51b7e827c002d2535e572f4bf6b6289d6edce390ea5a673c02045e213bce";

struct Member {
    id: &'static str,
    author: &'static str,
    name: &'static str,
    path: &'static str,
    start: u64,
    span: usize,
    size: usize,
    crc: u32,
    frames: usize,
    packed_sha: &'static str,
    sha: &'static str,
    // 120 peak-height bins from this exact PCM. Showing a waveform in the
    // gallery needs no WAV request. Explicit playback verifies the real file.
    bars: &'static str,
}
const SELECTED: [Member; 8] = [
    Member {
        id: "323459",
        author: "ArcTis",
        name: "Hardcore Kick 1 - Loop 175 BPM",
        path: "audio/wav/323459_5355382.wav.wav",
        start: 3465971429,
        span: 4158,
        size: 121038,
        crc: 428132712,
        frames: 60480,
        packed_sha: "72dc48b8c95181b675e48dc41e1b460b0f7b91d36ffd0ade966c8ac25b6de474",
        sha: "9577a11f48e71e60fefb704f299cd4fb0ef81c0e1a41018dea3908077843fa83",
        bars: "VSsrKysrKysrKysrKysrKysrKysrKysrKysrKysrVSsrKysrKysrKysrKysrKysrKysrKysrKysrKysrVSsrKysrKysrKysrKysrKysrKysrKysrKysrKysrVSsrKysrKysrKysrKysrKysrKysrKysrKysrKysr",
    },
    Member {
        id: "337827",
        author: "hardwareshaba",
        name: "Kick_Short_Tail_174_Bpm_02.wav",
        path: "audio/wav/337827_2540244.wav.wav",
        start: 3683758850,
        span: 10262,
        size: 30492,
        crc: 3741913667,
        frames: 15207,
        packed_sha: "61850644273399ed6c48e7994c509c74c3f83d8796e9c37c02ed5ccf89319615",
        sha: "7025b40d30eb14880fc7518641a494361342d8c477b52768da113531693cf8a7",
        bars: "UFJVNENBQTIhPi5GRikyMRAPDhMTFwwMDBcXDhcWCwwMBwMDAwEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB",
    },
    Member {
        id: "393417",
        author: "waveplay_old",
        name: "120 bpm reverbed snare/hat drum loop",
        path: "audio/wav/393417_1676145.wav.wav",
        start: 4378019394,
        span: 74626,
        size: 88320,
        crc: 273599747,
        frames: 44100,
        packed_sha: "96edc101f04462a5509eefc8166ce810d977f8179d919b187d8af5fdcd6419a9",
        sha: "f186c3cb5e7c2d810be6585eca07ece08f26d914f76454970898839425c4173e",
        bars: "AgICAgICAgECAQEBAQEBAQFSS0RINCwnHBwTDgkGBAMCAgICAgICAgICAgIBAQFVVVVUVFROQ0BAMi4cExEMCgkJCAkICAcIBwcGBwg5NzEtKyonHRoSDAoIBQQEBAMDAwMEAwMDAwIDAwICAgIDAgICAgICAgIC",
    },
    Member {
        id: "70072",
        author: "DanielsonIII",
        name: "Analog Beats 3.wav",
        path: "audio/wav/70072_395040.wav.wav",
        start: 7859938626,
        span: 77351,
        size: 151672,
        crc: 2572869725,
        frames: 75797,
        packed_sha: "3056f162bab3eb3ecd4c36a3b181e8e90e394994198e99a673afb969bbad40e3",
        sha: "000d20b4f59eb2142fd4d3a025e0048b02f6a230f6b86baa5213a28f8e525e74",
        bars: "KCUPEQgKAwIBAQEBAQEBMikUFAkHBAMBAQEBAQEEOycUFAgGAwEBAQEBAQEJGwkCAQEBAQEBAQEBAQENIgoCAQEBAQEBAQEBAQEOKyYUDgsHAwIBAQEBAQEcVRsdFAwFAiIkDRQKCgUcHgoHBggJBwoJCg0LDQ8O",
    },
    Member {
        id: "350858",
        author: "sandufi",
        name: "glitch loop.wav",
        path: "audio/wav/350858_4190217.wav.wav",
        start: 3872733640,
        span: 83457,
        size: 392078,
        crc: 783350437,
        frames: 196000,
        packed_sha: "ceec23fc3f130dc96ad8f3a54c069fbe97ceb1a3ee8b76985197937fc4e42c5c",
        sha: "4ee4178e6642ce9ca5dc51a97108ac59ddbbd6b6ad13941821dc56454e374882",
        bars: "TlUBLy8aFxcBAQEBAQEBAQEBAQEBAT48JAEXFRYVAQEBAQEBAS8tGwE0NA8BAQE0NDQ0ATQ0ATQvLw0BAQEBAQEBAQEBODYSAQEBAQEBAQEBAQEBLhkXF0A9PT09PUI1OQIBAQE4OBABAQEBIQ8BATMzMAE5IBwc",
    },
    Member {
        id: "242717",
        author: "goldendiaphragm",
        name: "188-darbuka-doumbek groove loop 188 bpm.wav",
        path: "audio/wav/242717_2146894.wav.wav",
        start: 2357589268,
        span: 90003,
        size: 112674,
        crc: 2032311241,
        frames: 56298,
        packed_sha: "7811c4cdaf4377d2859645d34a3163d8bae4adbfdb3b09207e7749a85bdb83c8",
        sha: "c5120ddc34ba4ee16dbbb04e6ce39b2be19748258aef8734665d5db10903e5be",
        bars: "IhcLCQkICAcHBwcHBQgLEAgHBgUEBAQDBAMDAwICHQ4JBwcHBgYGBgYGBwoKVTIfFQgHBQUEBAQDAwMDRBoPCwoJCQgIBwcHBgYGUSAZEQkKCQkIBwcHBwgIRUwaFgoIBgYFBAQEBAMDIxYIBAQDBgVCIhEJCQgG",
    },
    Member {
        id: "348849",
        author: "newagesoup",
        name: "191bpm_little-boops-LOOP.wav",
        path: "audio/wav/348849_4067257.wav.wav",
        start: 3835130151,
        span: 183831,
        size: 480044,
        crc: 4289875654,
        frames: 239963,
        packed_sha: "e8b2710f7463f67d58f63fd45946e615d33b7b96c9d31fa3798e7d9b99e81a2d",
        sha: "2b1c89998e1a2b51df82f74c37d8f8f672bfe4e781dc740860aa58ffd6646a3d",
        bars: "Kh0BOSQRKS05KRUBAUtUMAEBATIvKRgBNCABMisaATUdDzQpMCITAQFQSRYBATEqJyIWHi4cAUc6JjMuGQEqIUobAQEBVD0PAQE4IjUdATcmDwFVNAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEB",
    },
    Member {
        id: "150088",
        author: "Vicces1212",
        name: "Dubstep wobbles 140bpm",
        path: "audio/wav/150088_1006546.wav.wav",
        start: 511995941,
        span: 302207,
        size: 302286,
        crc: 2023828122,
        frames: 151104,
        packed_sha: "0acf82aaa651297821182e5da4d482859c6ebdde683a089614b640a3af01884e",
        sha: "9ff49c2e4640b18935d511b4cefab6852336f80d075b30356cc608b08e116540",
        bars: "VFRTVFNRVFRNU1RUUFNUVE1UVFRTVFRUVFNUU1NUVFNFVE5NU1JTVFJUU1FSVFRUU1RTVFJUVFRTVFRSU1NTVFRUU1NOU1RUUFJUVFNSVFNTTlRSVFRUU1NSVFVTVFRRUlRSU1RUVFRSVFNUU1JUU1RTVFRUVFRU",
    },
];

impl Member {
    fn url(&self) -> String {
        format!(
            "https://freesound.org/people/{}/sounds/{}/",
            self.author, self.id
        )
    }
    fn variant(&self) -> Variant {
        Variant {
            id: "wav".into(),
            filename: format!("freesound-{}.wav", self.id),
            bytes: Some(self.size as u64),
            format: "wav".into(),
            url: self.url(),
            ..Default::default()
        }
    }

    fn asset(&self, row: &Value, credits: &str) -> Result<RemoteAsset> {
        let votes = row["num_ratings"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or("Missing historical vote count")?;
        let average = row["avg_rating"]
            .as_f64()
            .filter(|v| (0.0..=5.).contains(v))
            .ok_or("Missing historical rating")?;
        let downloads = row["num_downloads"]
            .as_u64()
            .ok_or("Missing historical download count")?;
        if row["id"].as_u64().map(|v| v.to_string()).as_deref() != Some(self.id)
            || row["name"] != self.name
            || row["username"] != self.author
            || row["type"] != "wav"
            || row["license"] != "http://creativecommons.org/publicdomain/zero/1.0/"
        {
            return Err("Freesound asset license, artist or identity changed".into());
        }
        let mut asset = initial(SOURCE, self.id, self.name, "Music Loop", CC0)?;
        asset.creator = self.author.into();
        asset.url = self.url();
        asset.version = Some("FSLD-1.0".into());
        asset.published = Some(RELEASE.into());
        asset.tags = strings(&row["tags"]);
        asset
            .tags
            .extend(["loop".into(), "audio".into(), "music".into()]);
        let bpm = row["annotations"]["bpm"]
            .as_u64()
            .ok_or("Missing tempo annotation")?;
        asset.tags.push(format!("{bpm} BPM"));
        asset.description = format!(
            "{bpm} BPM · {credits}. Ratings and downloads are historical values from the 2020 dataset."
        );
        // The public sound page identifies the preview and variant. The full
        // multi-gigabyte archive URL is intentionally absent from all records.
        asset.preview_url = Some(self.url());
        asset.metadata = json!({
            "collection":"Freesound Loop Dataset","original_url":self.url(),
            "creator_url":format!("https://freesound.org/people/{}/",self.author),
            "publisher":"Music Technology Group, Universitat Pompeu Fabra",
            "info_url":RECORD,"credit":credits,"dataset_license":"CC-BY-4.0",
            "dataset_license_url":"https://creativecommons.org/licenses/by/4.0/",
            "dataset_url":format!("https://doi.org/{DOI}"),"dataset_version":"1.0",
            "published_scope":"Dataset release. Original upload date unavailable.",
            "metrics_release_date":RELEASE,"metrics_scope":"Historical Freesound snapshot in FSLD 1.0",
            "user_rating":average,"rating_min":0,"rating_max":5,"rating_count":votes,
            "download_count":downloads,"pack":row["pack_name"],"bpm":bpm,
            "license_deed":CC0,"license_evidence":"CC0 sound in the release metadata.json",
            "license_scope":"Individual WAV only. Cite the dataset if reusing its metadata.",
            "sha256":self.sha,"archive_md5":ARCHIVE_MD5,"archive_member":self.path,
            "member_range_bytes":self.span,"preview_type":"audio/wav",
            "durationSeconds":self.frames as f64/44100.,"sampleRate":44100,"channels":1,"bits_per_sample":16,
            "codec":"PCM","delivery":"Selected ZIP member by bounded HTTP range"
        });
        asset.variants.push(self.variant());
        Ok(asset)
    }
}

fn member(id: &str) -> Result<&'static Member> {
    SELECTED
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| "This sound requires manual review".into())
}

pub(super) fn identify(url: &Url) -> Result<&'static str> {
    SELECTED
        .iter()
        .find(|m| m.url() == url.as_str())
        .map(|m| m.id)
        .ok_or_else(|| "Use the manual Freesound route for other sound pages".into())
}

#[derive(Default)]
struct Requests {
    recent: VecDeque<Instant>,
    wait_until: Option<Instant>,
}
static BUDGET: OnceLock<Mutex<Requests>> = OnceLock::new();

/// Stay under the documented guest limits even when many workers refresh.
pub(super) fn reserve() -> Result<()> {
    http::allowed(SOURCE)?;
    let mut state = BUDGET
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    while state
        .recent
        .front()
        .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(3600))
    {
        state.recent.pop_front();
    }
    if state.wait_until.is_some_and(|t| now < t)
        || state.recent.len() >= 1200
        || state
            .recent
            .iter()
            .rev()
            .nth(23)
            .is_some_and(|t| now.duration_since(*t) < Duration::from_secs(60))
    {
        return Err("Zenodo request budget reached. Please retry later".into());
    }
    state.recent.push_back(now);
    Ok(())
}
pub(super) fn note_limits(headers: &header::HeaderMap) {
    if headers
        .get("x-ratelimit-remaining")
        .is_some_and(|v| v == "0")
    {
        let delay = headers
            .get("x-ratelimit-reset")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| v.saturating_sub(crate::now()))
            .unwrap_or(60)
            .max(1);
        BUDGET
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .wait_until = Instant::now().checked_add(Duration::from_secs(delay));
    }
}

fn range_ok(status: StatusCode, headers: &header::HeaderMap, start: u64, n: usize) -> bool {
    let expected = format!("bytes {start}-{}/{ARCHIVE_BYTES}", start + n as u64 - 1);
    status == StatusCode::PARTIAL_CONTENT
        && headers
            .get(header::CONTENT_RANGE)
            .is_some_and(|h| h == expected.as_str())
        && headers
            .get(header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<usize>().ok())
            == Some(n)
        && headers
            .get(header::CONTENT_ENCODING)
            .is_none_or(|v| v == "identity")
        && headers
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v == "application/octet-stream" || v == "application/zip")
}

fn read_exact_range(start: u64, n: usize, expected: &str) -> Result<Vec<u8>> {
    if !(1..=1 << 20).contains(&n)
        || start
            .checked_add(n as u64)
            .is_none_or(|end| end > ARCHIVE_BYTES)
    {
        return Err("Invalid loop byte range".into());
    }
    reserve()?;
    let response = http::client()?
        .get(FILE)
        .header(header::ACCEPT_ENCODING, "identity")
        .header(
            header::RANGE,
            format!("bytes={start}-{}", start + n as u64 - 1),
        )
        .send()
        .map_err(http::request_error)?;
    note_limits(response.headers());
    if !response.status().is_success() {
        return Err(http::status_error(SOURCE, &response));
    }
    // Refuse a full-body 200, a missing size, or a changed range before
    // reading a single byte of the response body.
    if !range_ok(response.status(), response.headers(), start, n) {
        return Err("Zenodo did not confirm the exact selected file range".into());
    }
    let data = http::bounded_bytes(response, n as u64)?;
    if data.len() != n || format!("{:x}", Sha256::digest(&data)) != expected {
        return Err("Freesound range checksum mismatch".into());
    }
    Ok(data)
}

fn inflate(data: &[u8], bytes: usize, expected: &str) -> Result<Vec<u8>> {
    if bytes > JSON_BYTES {
        return Err("Loop data exceeds its size budget".into());
    }
    let mut decoder = DeflateDecoder::new(data);
    let mut out = Vec::with_capacity(bytes);
    decoder
        .by_ref()
        .take(bytes as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| "Invalid loop compression")?;
    if out.len() != bytes
        || decoder.total_in() != data.len() as u64
        || format!("{:x}", Sha256::digest(&out)) != expected
    {
        return Err("Decoded loop checksum mismatch".into());
    }
    Ok(out)
}

fn snapshot(credit: &str) -> Result<Vec<RemoteAsset>> {
    let compressed = read_exact_range(META_RANGE.0, META_RANGE.1, META_SHA)?;
    let bytes = inflate(&compressed, JSON_BYTES, JSON_SHA)?;
    // Skip unrelated values without constructing metadata for other licenses.
    let raw: HashMap<&str, &RawValue> =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid Freesound metadata")?;
    SELECTED
        .iter()
        .map(|m| {
            let value = raw.get(m.id).ok_or("Missing reviewed loop")?;
            let row: Value =
                serde_json::from_str(value.get()).map_err(|_| "Invalid reviewed loop metadata")?;
            m.asset(&row, credit)
        })
        .collect()
}

pub(super) fn parse(record: &Value) -> Result<Vec<RemoteAsset>> {
    let metadata = &record["metadata"];
    if record["id"] != 3967852
        || record["status"] != "published"
        || record["doi"] != DOI
        || metadata["access_right"] != "open"
        || metadata["publication_date"] != RELEASE
        || metadata["version"] != "1.0"
        || metadata["license"]["id"] != "cc-by-4.0"
        || !record["files"].as_array().is_some_and(|files| {
            files.iter().any(|f| {
                f["key"] == "FSL10K.zip"
                    && f["size"] == ARCHIVE_BYTES
                    && f["checksum"] == ARCHIVE_MD5
                    && f["links"]["self"] == FILE
            })
        })
    {
        return Err(
            "Freesound dataset release, metadata rights or archive identity changed".into(),
        );
    }
    let authors = metadata["creators"]
        .as_array()
        .ok_or("Missing dataset attribution")?
        .iter()
        .map(|v| v["name"].as_str().ok_or("Missing author name"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if authors.len() != 10 {
        return Err("Unexpected dataset authorship".into());
    }
    let credit = format!(
        "Freesound Loop Dataset v1.0 by {} (2020), https://doi.org/{DOI}, CC BY 4.0. Selected metadata and computed waveforms",
        authors.join(", ")
    );
    static VERIFIED: OnceLock<Vec<RemoteAsset>> = OnceLock::new();
    if VERIFIED.get().is_none() {
        let rows = snapshot(&credit)?;
        let _ = VERIFIED.set(rows);
    }
    let mut rows = VERIFIED
        .get()
        .ok_or("Freesound metadata unavailable")?
        .clone();
    for row in &mut rows {
        row.observed_at = crate::now();
        if row.metadata["credit"] != credit {
            return Err("Dataset credit changed".into());
        }
    }
    Ok(rows)
}

fn reviewed(asset: &RemoteAsset) -> Result<&'static Member> {
    let m = member(&asset.id)?;
    if asset.source != SOURCE.id()
        || asset.url != m.url()
        || asset.preview_url.as_deref() != Some(asset.url.as_str())
        || asset.version.as_deref() != Some("FSLD-1.0")
        || asset.metadata["sha256"] != m.sha
    {
        return Err("Refresh the verified sound listing".into());
    }
    Ok(m)
}
pub(super) fn waveform(asset: &RemoteAsset) -> Result<Vec<u8>> {
    let m = reviewed(asset)?;
    let mut bars = [0; audio::BARS];
    if STANDARD.decode_slice(m.bars, &mut bars) != Ok(audio::BARS) {
        return Err("Invalid loop waveform".into());
    }
    audio::render_bars(&bars)
}
pub(super) fn playback(asset: &RemoteAsset) -> Result<Vec<u8>> {
    let m = reviewed(asset)?;
    let actual = crate::catalog::item(SOURCE, m.id, false)?;
    if reviewed(&actual)?.id != m.id {
        return Err("Unknown sound".into());
    }
    file(&m.variant())
}

pub(super) fn file(selected: &Variant) -> Result<Vec<u8>> {
    let m = member(identify(&http::clean_url(&selected.url)?)?)?;
    if *selected != m.variant() {
        return Err("Unverified audio selection".into());
    }
    let packed = read_exact_range(m.start, m.span, m.packed_sha)?;
    let offset = 30 + m.path.len();
    if packed.len() <= offset
        || !packed.starts_with(b"PK\x03\x04")
        || packed[6..10] != [0, 0, 8, 0]
        || packed[14..18] != m.crc.to_le_bytes()
        || packed[18..22] != ((m.span - offset) as u32).to_le_bytes()
        || packed[22..26] != (m.size as u32).to_le_bytes()
        || packed[26..28] != (m.path.len() as u16).to_le_bytes()
        || packed[28..30] != [0, 0]
        || &packed[30..offset] != m.path.as_bytes()
    {
        return Err("Unexpected Freesound archive member".into());
    }
    let bytes = inflate(&packed[offset..], m.size, m.sha)?;
    if crc32fast::hash(&bytes) != m.crc {
        return Err("Freesound ZIP checksum mismatch".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_exact_partial_responses_and_licensed_members() {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::CONTENT_RANGE,
            format!("bytes 40-49/{ARCHIVE_BYTES}").parse().unwrap(),
        );
        headers.insert(header::CONTENT_LENGTH, "10".parse().unwrap());
        headers.insert(
            header::CONTENT_TYPE,
            "application/octet-stream".parse().unwrap(),
        );
        assert!(range_ok(StatusCode::PARTIAL_CONTENT, &headers, 40, 10));
        assert!(!range_ok(StatusCode::OK, &headers, 40, 10));
        assert!(!range_ok(StatusCode::PARTIAL_CONTENT, &headers, 41, 10));
        headers.insert(header::CONTENT_ENCODING, "gzip".parse().unwrap());
        assert!(!range_ok(StatusCode::PARTIAL_CONTENT, &headers, 40, 10));
        assert!(parse(&json!({})).is_err());
        for m in &SELECTED {
            assert!(m.span < 1 << 19 && m.size < 1 << 19);
            assert!(m.asset(&json!({"license":"cc-by-nc","num_ratings":10,"avg_rating":4,"num_downloads":30}),"").is_err());
            assert_eq!(identify(&http::clean_url(&m.url()).unwrap()).unwrap(), m.id);
            let mut bars = [0; audio::BARS];
            assert_eq!(STANDARD.decode_slice(m.bars, &mut bars), Ok(audio::BARS));
            assert!(audio::render_bars(&bars).unwrap().starts_with(b"\x89PNG"));
        }
    }
}
