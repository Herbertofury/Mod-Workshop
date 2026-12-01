//! Immutable artifact observations shared by every profile. Never executes or installs packages.
//! CurseForge whitespace-stripped MurmurHash2 matches the prior Minecraft Mod Vault oracle.
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

const CHUNK: usize = 128 * 1024;
const M: u32 = 0x5bd1e995;
const METADATA_BYTES: u64 = 16 * 1024 * 1024;
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
fn retained(b: u8) -> bool { !matches!(b, 9 | 10 | 13 | 32) }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    pub bytes: u64,
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
    pub curseforge_fingerprint: u32,
    pub curseforge_normalized_bytes: u64,
}
struct Murmur2 { h: u32, tail: [u8; 4], used: usize }
impl Murmur2 {
    fn new(len: u64) -> Self { Self { h: 1 ^ len as u32, tail: [0; 4], used: 0 } }
    fn push(&mut self, b: u8) {
        self.tail[self.used] = b;
        self.used += 1;
        if self.used == 4 {
            let mut k = u32::from_le_bytes(self.tail).wrapping_mul(M);
            k ^= k >> 24;
            k = k.wrapping_mul(M);
            self.h = self.h.wrapping_mul(M) ^ k;
            self.used = 0;
        }
    }
    fn finish(mut self) -> u32 {
        if self.used > 0 {
            for i in 0..self.used { self.h ^= u32::from(self.tail[i]) << (8 * i); }
            self.h = self.h.wrapping_mul(M);
        }
        self.h ^= self.h >> 13;
        self.h = self.h.wrapping_mul(M);
        self.h ^ (self.h >> 15)
    }
}

/// Two streaming passes on the same handle: the normalized length is part of Murmur2's seed.
/// Rehash on pass two so changed content cannot silently get mixed identity evidence.
pub fn fingerprint<R: Read + Seek>(input: &mut R) -> io::Result<Fingerprint> {
    input.seek(SeekFrom::Start(0))?;
    let (mut h1, mut h256, mut h512) = (Sha1::new(), Sha256::new(), Sha512::new());
    let mut buf = vec![0u8; CHUNK];
    let (mut total, mut normalized) = (0u64, 0u64);
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 { break; }
        let chunk = &buf[..n];
        h1.update(chunk); h256.update(chunk); h512.update(chunk);
        total = total.checked_add(n as u64).ok_or_else(|| invalid("artifact size overflow"))?;
        normalized = normalized.checked_add(chunk.iter().filter(|&&b| retained(b)).count() as u64).ok_or_else(|| invalid("normalized size overflow"))?;
    }
    let sha256 = format!("{:x}", h256.finalize());
    let mut m = Murmur2::new(normalized);
    let mut verify = Sha256::new();
    let mut second = 0u64;
    input.seek(SeekFrom::Start(0))?;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 { break; }
        let chunk = &buf[..n];
        verify.update(chunk);
        second = second.checked_add(n as u64).ok_or_else(|| invalid("artifact size overflow"))?;
        for &b in chunk { if retained(b) { m.push(b); } }
    }
    if second != total || format!("{:x}", verify.finalize()) != sha256 {
        return Err(invalid("artifact changed while fingerprinting; retry on a stable source"));
    }
    Ok(Fingerprint { bytes: total, sha1: format!("{:x}", h1.finalize()), sha256,
        sha512: format!("{:x}", h512.finalize()), curseforge_fingerprint: m.finish(),
        curseforge_normalized_bytes: normalized })
}
pub fn fingerprint_file(path: &Path) -> io::Result<Fingerprint> {
    let mut file = File::open(path)?;
    if !file.metadata()?.is_file() { return Err(invalid("artifact must be a regular file")); }
    fingerprint(&mut file)
}

#[derive(Debug, Serialize)]
pub struct ArchiveEntry { pub path: String, pub bytes: u64, pub directory: bool, pub issues: Vec<String> }
#[derive(Debug, Serialize)]
pub struct ManifestObservation {
    pub path: String,
    pub family: String,
    pub text: Option<String>,
    pub json: Option<serde_json::Value>,
    pub issue: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct ArchiveObservation {
    pub fingerprint: Fingerprint,
    pub entries: Vec<ArchiveEntry>,
    pub manifests: Vec<ManifestObservation>,
    pub unsafe_or_ambiguous_entries: usize,
    pub executable_content_not_run: bool,
}
fn safe_archive_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.chars().any(|c| matches!(c, '\\' | '\0' | ':')) &&
        name.trim_end_matches('/').split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}
fn manifest_family(path: &str) -> Option<(&'static str, bool)> {
    match path.to_ascii_lowercase().as_str() {
        "fabric.mod.json" => Some(("fabric", true)),
        "quilt.mod.json" => Some(("quilt", true)),
        "meta-inf/mods.toml" => Some(("forge-metadata", false)),
        "meta-inf/neoforge.mods.toml" => Some(("neoforge-metadata", false)),
        "mcmod.info" => Some(("legacy-mod-metadata", true)),
        "plugin.yml" => Some(("bukkit-plugin-metadata", false)),
        "paper-plugin.yml" => Some(("paper-plugin-metadata", false)),
        "bungee.yml" => Some(("bungee-plugin-metadata", false)),
        "velocity-plugin.json" => Some(("velocity-plugin-metadata", true)),
        "pack.mcmeta" => Some(("java-pack-metadata", true)),
        "modrinth.index.json" => Some(("modrinth-pack-index", true)),
        "manifest.json" => Some(("unclassified-manifest", true)),
        _ if path.to_ascii_lowercase().ends_with("/manifest.json") => Some(("nested-manifest", true)),
        _ => None,
    }
}
fn classify_json_manifest(default: &str, value: &serde_json::Value) -> String {
    if matches!(default, "unclassified-manifest" | "nested-manifest") {
        if value["header"]["uuid"].is_string() && value["modules"].is_array() {
            return "bedrock-pack-manifest".into();
        }
        if value["minecraft"].is_object() && value["files"].is_array() {
            return "curseforge-pack-manifest".into();
        }
    }
    default.into()
}

/// Inventory every ZIP entry and retain the original text of recognized manifests.
/// No extraction, shell, scripts or executable code. Unknown formats stay unknown.
/// Oversized or malformed manifests are explicit findings, not silently truncated metadata.
pub fn inspect_archive(path: &Path) -> io::Result<ArchiveObservation> {
    let mut file = File::open(path)?;
    if !file.metadata()?.is_file() { return Err(invalid("archive must be a regular file")); }
    let fp = fingerprint(&mut file)?;
    file.seek(SeekFrom::Start(0))?;
    let mut entries = Vec::new();
    let mut manifests = Vec::new();
    let mut seen = HashSet::new();
    {
        let mut zip = zip::ZipArchive::new(&mut file).map_err(|e| invalid(e.to_string()))?;
        for idx in 0..zip.len() {
            let mut entry = zip.by_index(idx).map_err(|e| invalid(format!("archive entry {idx}: {e}")))?;
            let name = entry.name().to_owned();
            let bytes = entry.size();
            let directory = entry.is_dir();
            let mut issues = Vec::new();
            if !safe_archive_name(&name) { issues.push("unsafe-path".into()); }
            if !seen.insert(name.trim_end_matches('/').to_ascii_lowercase()) { issues.push("duplicate-or-case-collision".into()); }
            if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) { issues.push("symlink".into()); }
            if !directory && issues.is_empty() && let Some((family, parse_json)) = manifest_family(&name) {
                let mut observation = ManifestObservation { path: name.clone(), family: family.into(), text: None, json: None, issue: None };
                if bytes > METADATA_BYTES {
                    observation.issue = Some("manifest exceeds safe read budget; original retained, review explicitly".into());
                } else {
                    let mut raw = Vec::new();
                    match (&mut entry).take(METADATA_BYTES + 1).read_to_end(&mut raw) {
                        Ok(_) if raw.len() as u64 == bytes => match String::from_utf8(raw) {
                            Ok(text) => {
                                if parse_json {
                                    match serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) {
                                        Ok(value) => { observation.family = classify_json_manifest(family, &value); observation.json = Some(value); }
                                        Err(e) => observation.issue = Some(format!("invalid JSON: {e}")),
                                    }
                                }
                                observation.text = Some(text);
                            }
                            Err(_) => observation.issue = Some("manifest is not UTF-8; original retained".into()),
                        },
                        Ok(_) => observation.issue = Some("manifest declared size differs from observed bytes".into()),
                        Err(e) => observation.issue = Some(format!("manifest read failed: {e}")),
                    }
                }
                manifests.push(observation);
            }
            entries.push(ArchiveEntry { path: name, bytes, directory, issues });
        }
    }
    // Avoid presenting mixed evidence if an external editor changed the file during inspection.
    file.seek(SeekFrom::Start(0))?;
    let mut h = Sha256::new();
    let mut count = 0u64;
    let mut buf = vec![0u8; CHUNK];
    loop { let n = file.read(&mut buf)?; if n == 0 { break; } h.update(&buf[..n]); count = count.checked_add(n as u64).ok_or_else(|| invalid("artifact size overflow"))?; }
    if count != fp.bytes || format!("{:x}", h.finalize()) != fp.sha256 { return Err(invalid("artifact changed during archive inspection")); }
    let unsafe_or_ambiguous_entries = entries.iter().filter(|e| !e.issues.is_empty()).count();
    Ok(ArchiveObservation { fingerprint: fp, entries, manifests, unsafe_or_ambiguous_entries, executable_content_not_run: true })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    #[test]
    fn matches_exact_go_oracle_vectors() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!("../tests/fixtures/mmv-fingerprint-vectors.json")).unwrap();
        for c in cases {
            let size = c["size"].as_u64().unwrap() as usize;
            let seed = c["seed"].as_u64().unwrap() as usize;
            let pattern = c["pattern"].as_str().unwrap();
            let data: Vec<u8> = (0..size).map(|i| match pattern {
                "whitespace" => [9, 10, 13, 32][i % 4],
                "mixed" => ((i * 73 + seed * 19 + (i / 17)) % 256) as u8,
                _ => ((i + seed) % 256) as u8,
            }).collect();
            let expected: Fingerprint = serde_json::from_value(c["expected"].clone()).unwrap();
            assert_eq!(fingerprint(&mut Cursor::new(data)).unwrap(), expected, "{c}");
        }
    }
    #[test]
    fn preserves_every_entry_and_flags_collisions_without_extracting() {
        let f = tempfile::NamedTempFile::new().unwrap();
        {
            let mut writer = zip::ZipWriter::new(f.reopen().unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file("fabric.mod.json", opts).unwrap();
            writer.write_all(br#"{"id":"fixture","unknown":{"keep":true}}"#).unwrap();
            writer.start_file("pack/manifest.json", opts).unwrap();
            writer.write_all(br#"{"header":{"uuid":"fixture"},"modules":[]}"#).unwrap();
            writer.start_file("asset/A.txt", opts).unwrap(); writer.write_all(b"a").unwrap();
            writer.start_file("asset/a.txt", opts).unwrap(); writer.write_all(b"b").unwrap();
            writer.finish().unwrap();
        }
        let out = inspect_archive(f.path()).unwrap();
        assert_eq!(out.entries.len(), 4);
        assert_eq!(out.unsafe_or_ambiguous_entries, 1);
        assert_eq!(out.manifests[0].json.as_ref().unwrap()["unknown"]["keep"], true);
        assert_eq!(out.manifests[1].family, "bedrock-pack-manifest");
        assert!(out.executable_content_not_run);
        assert!(!safe_archive_name("../escape")); assert!(!safe_archive_name("C:/escape"));
    }
}
