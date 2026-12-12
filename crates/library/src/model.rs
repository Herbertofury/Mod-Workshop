use crate::{bad, checksum, filename, hash_valid, relative, safe_text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    io,
    path::Path,
};
use url::Url;
use workshop_core::vault::{Object, Original, Receipt};

/// Permissions are observations, never inferred from "free" or a price.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Rights {
    pub commercial: Option<bool>,
    pub modification: Option<bool>,
    pub redistribution: Option<bool>,
    pub attribution: Option<bool>,
    pub credit: String,
    pub restrictions: String,
    pub evidence_url: String,
    pub document_sha256: String,
    pub observed_at: Option<u64>,
}

/// Public listing facts only. Keep account, payment and signed request data outside the library.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Source {
    pub site: String,
    pub url: String,
    pub creator: String,
    pub creator_url: String,
    pub license: String,
    pub license_url: String,
    pub source_id: String,
    pub title: String,
    pub description: String,
    pub version: String,
    pub download_url: String,
    pub preview_url: String,
    pub filename: String,
    pub tags: Vec<String>,
    pub extra: Value,
    pub evidence: String,
    pub rights: Rights,
    pub file_id: String,
    pub offer_id: String,
    pub variant: String,
    pub publisher: String,
    pub published: String,
    pub updated: String,
    pub game: String,
    pub franchise: String,
    pub mature: bool,
}

fn confidential(name: &str) -> bool {
    let key: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    [
        "password",
        "authorization",
        "cookie",
        "token",
        "signature",
        "secret",
        "credential",
        "apikey",
        "session",
        "accesskey",
        "bearer",
        "payment",
        "cardnumber",
        "xsrf",
        "csrf",
    ]
    .iter()
    .any(|word| key.contains(word))
        || matches!(
            key.as_str(),
            "sig" | "auth" | "key" | "code" | "jwt" | "policy"
        )
}

fn public_url(text: &mut String) -> io::Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let mut u = Url::parse(text).map_err(|_| bad("expected a public HTTP(S) URL"))?;
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some()
    {
        return Err(bad("the library accepts only credential-free HTTP(S) URLs"));
    }
    if u.query_pairs()
        .any(|(k, _)| confidential(&k) || k.to_ascii_lowercase().starts_with("x-amz-"))
    {
        // Preserve the listing URL, never an expiring signed transfer request.
        u.set_query(None);
    }
    if u.fragment()
        .is_some_and(|f| f.contains('=') || confidential(f))
    {
        u.set_fragment(None);
    }
    *text = u.into();
    Ok(())
}

fn clean_extra(v: &mut Value) -> io::Result<()> {
    match v {
        Value::Object(map) => {
            map.retain(|key, _| !confidential(key));
            for field in map.values_mut() {
                clean_extra(field)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                clean_extra(item)?;
            }
        }
        Value::String(s) if s.starts_with("https://") || s.starts_with("http://") => public_url(s)?,
        _ => {}
    }
    Ok(())
}

impl Source {
    pub(crate) fn normalize(mut self, path: &Path) -> io::Result<Self> {
        if self.filename.is_empty() {
            self.filename = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| bad("missing or non-UTF-8 source filename"))?
                .into();
        }
        if !filename(&self.filename) {
            return Err(bad("unsafe source filename"));
        }
        if self.site.trim().is_empty() {
            self.site = "Local".into();
        }
        if self.license.trim().is_empty() {
            self.license = "Unknown".into();
        }
        if self.evidence.trim().is_empty() {
            self.evidence = if self.license == "Unknown" && self.creator.is_empty() {
                "unknown"
            } else {
                "user-provided"
            }
            .into();
        }
        for u in [
            &mut self.url,
            &mut self.creator_url,
            &mut self.license_url,
            &mut self.download_url,
            &mut self.preview_url,
            &mut self.rights.evidence_url,
        ] {
            public_url(u)?;
        }
        if !self.rights.document_sha256.is_empty() && !hash_valid(&self.rights.document_sha256) {
            return Err(bad("invalid license document digest"));
        }
        clean_extra(&mut self.extra)?;
        if ![
            &self.title,
            &self.site,
            &self.creator,
            &self.license,
            &self.version,
            &self.source_id,
        ]
        .iter()
        .all(|s| safe_text(s))
        {
            return Err(bad("source label contains a control character"));
        }
        Ok(self)
    }
    /// An export policy decision based on the recorded item evidence, not a legal opinion.
    pub fn export_allowed(&self) -> bool {
        if self.mature
            || self.rights.redistribution == Some(false)
            || !self.rights.restrictions.trim().is_empty()
            || (self.rights.attribution == Some(true)
                && self.rights.credit.trim().is_empty()
                && self.creator.trim().is_empty())
        {
            return false;
        }
        let license = self.license.trim().to_ascii_lowercase();
        matches!(
            license.as_str(),
            "cc0" | "cc0-1.0" | "cc0 1.0" | "cc0 1.0 universal"
        ) || (self.rights.redistribution == Some(true)
            && !matches!(license.as_str(), "" | "unknown" | "unverified")
            && (!self.rights.evidence_url.is_empty() || !self.rights.document_sha256.is_empty()))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Asset {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub category: String,
    pub format: String,
    pub sha256: String,
    pub path: String,
    pub notes: String,
    pub bytes: u64,
    pub imported_at: u64,
    pub favorite: bool,
    pub linked: bool,
    pub rating: u8,
    pub tags: Vec<String>,
    pub collections: Vec<String>,
    pub projects: Vec<String>,
    pub source: Source,
    pub technical: Value,
    pub revision: u64,
    pub fields: BTreeMap<String, String>,
    pub link_id: String,
    pub derivative: Option<Derivative>,
    pub dependencies: Vec<Dependency>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Dependency {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Target-specific provenance. A derivative is always based on an original.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Derivative {
    pub original_id: String,
    pub original_sha256: String,
    pub target: String,
    pub target_version: String,
    pub recipe: String,
    pub quality_changes: String,
}

impl Asset {
    pub fn object(&self) -> Object {
        Object {
            sha256: self.sha256.clone(),
            bytes: self.bytes,
        }
    }

    /// Reproduce the original vault's exact record hash convention.
    pub fn original_receipt(&self) -> io::Result<Receipt<Original>> {
        if self.derivative.is_some() {
            return Err(bad("derivatives are not original records"));
        }
        let record = Original {
            schema: 1,
            object: self.object(),
            name: self.source.filename.clone(),
            origin: if self.source.site == "Workshop vault" && self.source.url.is_empty() {
                self.source.extra["vault_origin"]
                    .as_str()
                    .unwrap_or(&self.source.site)
                    .to_owned()
            } else if self.source.url.is_empty() {
                self.source.site.clone()
            } else {
                self.source.url.clone()
            },
            rights: self.source.license.clone(),
        };
        Ok(Receipt {
            id: checksum(&serde_json::to_vec(&record)?),
            record,
        })
    }

    pub(crate) fn identity(&self) -> io::Result<String> {
        let source = &self.source;
        // A caption refresh does not create a new source. File, rights or lineage changes do.
        let key = (
            self.schema,
            &self.sha256,
            &self.link_id,
            &self.derivative,
            &self.dependencies,
            (
                &source.site,
                &source.source_id,
                &source.url,
                &source.creator,
                &source.creator_url,
                &source.publisher,
            ),
            (
                &source.filename,
                &source.file_id,
                &source.variant,
                &source.offer_id,
                &source.version,
            ),
            (
                &source.license,
                &source.license_url,
                source.mature,
                &source.rights,
            ),
        );
        Ok(checksum(&serde_json::to_vec(&key)?))
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.schema != 1
            || self.id != self.identity()?
            || self.revision == 0
            || !hash_valid(&self.sha256)
            || !filename(&self.source.filename)
            || self.rating > 5
            || self.linked == self.link_id.is_empty()
            || self
                .dependencies
                .iter()
                .any(|d| !relative(&d.path) || !hash_valid(&d.sha256))
            || (self.linked && !hash_valid(&self.link_id))
            || self.format != extension(&self.source.filename)
            || !relative(&self.path)
            || self.path.starts_with(".modworkshop/")
        {
            return Err(bad("invalid asset identity, path, or schema"));
        }
        if let Some(d) = &self.derivative
            && (!hash_valid(&d.original_id)
                || !hash_valid(&d.original_sha256)
                || d.original_id == self.id)
        {
            return Err(bad("invalid derivative identity"));
        }
        Ok(())
    }

    pub fn matches(&self, query: &str) -> bool {
        crate::search::matches(self, query)
    }
}

/// Only personal metadata can be edited. Use a fresh import for new source or rights evidence.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Edit {
    pub expected_revision: Option<u64>,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub favorite: Option<bool>,
    pub rating: Option<u8>,
    pub tags: Option<Vec<String>>,
    pub collections: Option<Vec<String>>,
    pub projects: Option<Vec<String>>,
    pub fields: Option<BTreeMap<String, String>>,
}

fn labels(values: Vec<String>) -> io::Result<Vec<String>> {
    let mut output = vec![];
    let mut seen = HashSet::new();
    for value in values {
        let item = value.trim();
        if !safe_text(item) {
            return Err(bad("label contains a control character"));
        }
        if !item.is_empty() && seen.insert(item.to_lowercase()) {
            output.push(item.into());
        }
    }
    Ok(output)
}

impl Edit {
    pub(crate) fn apply(self, asset: &mut Asset) -> io::Result<()> {
        if self
            .expected_revision
            .is_some_and(|revision| revision != asset.revision)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "asset changed since it was opened, refresh before editing",
            ));
        }
        if let Some(value) = self.name {
            if value.trim().is_empty() || !safe_text(&value) {
                return Err(bad("invalid display name"));
            }
            asset.name = value.trim().into();
        }
        if let Some(value) = self.notes {
            asset.notes = value
        }
        if let Some(value) = self.favorite {
            asset.favorite = value
        }
        if let Some(value) = self.rating {
            if value > 5 {
                return Err(bad("rating must be from 0 to 5"));
            }
            asset.rating = value;
        }
        if let Some(value) = self.tags {
            asset.tags = labels(value)?;
        }
        if let Some(value) = self.collections {
            asset.collections = labels(value)?;
        }
        if let Some(value) = self.projects {
            asset.projects = labels(value)?;
        }
        if let Some(value) = self.fields {
            asset.fields = value;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct IndexReport {
    pub indexed: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

pub(crate) fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn category(format: &str) -> &'static str {
    match format {
        "fbx" | "obj" | "stl" | "ply" | "glb" | "gltf" | "dae" | "3ds" | "usdz" | "usd"
        | "usdc" | "usda" | "vrm" | "smd" | "dmx" | "nif" | "bbmodel" | "blockymodel"
        | "ajmodel" | "vox" | "abc" => "3D Models",
        "blend" | "scene" | "tscn" | "unity" | "ma" | "mb" | "max" => "Scenes",
        "png" | "jpg" | "jpeg" | "webp" | "tiff" | "tif" | "tga" | "dds" | "bmp" | "avif"
        | "ktx" | "ktx2" | "psd" | "psb" | "kra" | "pcraft" => "Textures",
        "svg" | "ico" | "ai" | "fig" | "riv" => "UI",
        "ase" | "aseprite" | "gif" | "atlas" | "apng" => "Sprites",
        "tsx" | "tmx" | "tmj" | "tsj" | "ldtk" => "Tilemaps",
        "hdr" | "exr" => "HDRIs",
        "wav" | "flac" | "mp3" | "ogg" | "m4a" | "aac" | "aif" | "aiff" | "opus" | "mid"
        | "midi" | "wem" | "xwm" => "Audio",
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" => "Video",
        "ttf" | "otf" | "ttc" | "woff" | "woff2" => "Fonts",
        "anim" | "bvh" | "hkx" | "clip" | "blockyanim" => "Animations",
        "vpd" | "pose" => "Poses",
        "rig" | "skel" | "skeleton" => "Rigs",
        "fx" | "vfx" | "particle" | "pkfx" => "VFX",
        "mtl" | "sbsar" | "sbs" | "mat" | "material" | "tcraft" | "wgsl" | "glsl" | "hlsl"
        | "bgsm" | "bgem" => "Materials",
        "zip" | "7z" | "rar" | "tar" | "gz" | "pack" | "mcpack" | "mcaddon" | "mrpack" => {
            "Asset Packs"
        }
        "esm" | "esp" | "esl" | "bsa" | "ba2" | "package" | "schematic" | "litematic" | "schem"
        | "mcstructure" | "mca" | "jar" => "Game-Specific",
        "pdf" | "txt" | "md" | "csv" | "rtf" | "epub" | "ora" => "References",
        _ => "Unsorted",
    }
}
