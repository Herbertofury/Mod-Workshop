//! A reviewed GitHub commit and path scope are required. The public jsDelivr
//! flat index supplies file sizes and SHA-256 without cloning any repository.
//! Original files come directly from the publisher's specific GitHub commit.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, require_positive},
    check_id,
    transfer::validate_path,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
mod godot;
mod kaykit;
mod oga;
mod superpowers;
pub(super) use kaykit::BANNER as KAYKIT_BANNER;
pub use kaykit::glb_preview;

#[derive(Clone, Copy)]
pub(super) struct Pack {
    pub key: &'static str,
    name: &'static str,
    repo: &'static str,
    commit: &'static str,
    proof: &'static str,
    proof_hash: &'static str,
    scope_hash: &'static str,
}

const ICONS: [Pack; 3] = [
    Pack {
        key: "pinhead",
        name: "Pinhead",
        repo: "waysidemapping/pinhead",
        commit: "413724164277403b9390a64ed5bcd307521eecc2",
        proof: "LICENSE",
        proof_hash: "ogEPNDSH0/dhiv/lT3ifVIdgIzHAqNA/SemnxUfPBJk=",
        scope_hash: "9826b1ffd2bce00e63414158c6650937f609ec5076660537c3e923ecebff0251",
    },
    Pack {
        key: "maki",
        name: "Maki",
        repo: "mapbox/maki",
        commit: "28e2a3602e4bde033a1dd388e86e9c117b425e34",
        proof: "LICENSE.txt",
        proof_hash: "Nv/Z3AhdUpp+YOEnbXOuWgMLAgMT5sVAhZOmrirzlnM=",
        scope_hash: "9bd94cb1c92943544387ecd4906400100b7ecdf33fb33fc196aa04430dd51e27",
    },
    Pack {
        key: "temaki",
        name: "Temaki",
        repo: "rapideditor/temaki",
        commit: "f2bb5387ae32d54aefc370959caf5e3ba783930c",
        proof: "LICENSE.md",
        proof_hash: "Mum3bGiGs7F8epbsD75vuWt+v0HN0fNE8ot0hjH5W4s=",
        scope_hash: "c2dc7ab306a405bc305bad66224a22da7db6073d5f55626260c178ea0534ec56",
    },
];

const KENNEY: [Pack; 3] = [
    Pack {
        key: "match3",
        name: "Match 3",
        repo: "KenneyNL/Starter-Kit-Match-3",
        commit: "4ddb3d2a50cbf247c79cafe9e7884d7d8f99c012",
        proof: "README.md",
        proof_hash: "weEML2A8fNRBgKw6AQeWGzANQTwVcsDGZTqIJT0f4nE=",
        scope_hash: "880a2d1d7eb1a8c4bb04ad65159f22d86d11e411cf0bc0b6ce9dd5dc9e351083",
    },
    Pack {
        key: "platformer",
        name: "3D Platformer",
        repo: "KenneyNL/Starter-Kit-3D-Platformer",
        commit: "3fa8a04b1c01ab23db43123d4ce814a34c3fc7f0",
        proof: "README.md",
        proof_hash: "2PUdFy1Y5i0okQWloVYeAuVMzMTG0SFUchabxQ/y+R8=",
        scope_hash: "223378d7fe680f500874f63321c71bac48826433f9d125f65b48595f050a6c00",
    },
    Pack {
        key: "city",
        name: "City Builder",
        repo: "KenneyNL/Starter-Kit-City-Builder",
        commit: "4535092b740b378b700efd9df9e27a631815b84a",
        proof: "README.md",
        proof_hash: "DW+akNIXdli1bEfUy8TXWbFR+MOgmyRYbaRQyWneaX0=",
        scope_hash: "a8e19aac6681a03c1104d021800d4476a8ee20c7e8958a8b61a80e61e07669ab",
    },
];

pub(super) fn packs(source: Source) -> &'static [Pack] {
    match source {
        Source::Kenney => &KENNEY,
        Source::GithubIcons => &ICONS,
        Source::OgaKenney => &oga::RELEASE,
        Source::OgaQuaternius => &oga::QUATERNIUS,
        Source::Godot => &godot::RELEASE,
        Source::KayKit => &kaykit::RELEASE,
        Source::Superpowers => &superpowers::RELEASE,
        _ => &[],
    }
}

/// Reviewed (key, repository, exact commit) triples shared with the CLI broker.
pub fn github_packs() -> Vec<(&'static str, &'static str, &'static str)> {
    crate::SOURCES
        .into_iter()
        .flat_map(packs)
        .map(|pack| (pack.key, pack.repo, pack.commit))
        .collect()
}

pub(super) fn pack(source: Source, key: &str) -> Result<Pack> {
    packs(source)
        .iter()
        .find(|entry| entry.key == key)
        .copied()
        .ok_or_else(|| "Unreviewed release".into())
}

fn hash_hex(b64: &str) -> Result<String> {
    let mut bytes = [0u8; 32];
    if STANDARD.decode_slice(b64, &mut bytes) != Ok(32) {
        return Err("Invalid release digest".into());
    }
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in bytes {
        write!(&mut hex, "{byte:02x}").expect("String write");
    }
    Ok(hex)
}

pub(super) fn godot_preview(url: &Url) -> bool {
    godot::preview(url)
}

fn proof(source: Source, pack: Pack, name: &str, expected: &str) -> Result<String> {
    use crate::http;
    use reqwest::{StatusCode, header};
    http::allowed(source)?;
    let url = http::clean_url(&pack.raw(name))?;
    let response = http::client()?
        .get(url)
        .header(header::ACCEPT, "text/plain")
        .send()
        .map_err(http::request_error)?;
    if response.status() != StatusCode::OK {
        return Err(http::status_error(source, &response));
    }
    let bytes = http::bounded_bytes(response, 64 << 10)?;
    if format!("{:x}", Sha256::digest(&bytes)) != expected {
        return Err("Publisher rights or credits changed. Review this release".into());
    }
    String::from_utf8(bytes).map_err(|_| "Invalid release evidence".into())
}

impl Pack {
    pub fn index_url(self) -> Result<Url> {
        if self.key == superpowers::RELEASE[0].key {
            return crate::http::clean_url(&superpowers::index(self));
        }
        if let Some(address) = godot::index(self) {
            return crate::http::clean_url(&address);
        }
        if oga::RELEASE
            .iter()
            .chain(&oga::QUATERNIUS)
            .any(|release| release.key == self.key)
        {
            return crate::http::clean_url(&self.raw("MANIFEST.tsv"));
        }
        // All components here are compile-time constants. The @ separates
        // the repository name and commit in jsDelivr's path syntax.
        Url::parse(&format!(
            "https://data.jsdelivr.com/v1/package/gh/{}@{}/flat",
            self.repo, self.commit
        ))
        .map_err(|_| "Invalid release manifest location".into())
    }
    fn github(self, path: &str) -> String {
        format!(
            "https://github.com/{}/blob/{}/{}",
            self.repo, self.commit, path
        )
    }
    fn raw(self, path: &str) -> String {
        format!(
            "https://raw.githubusercontent.com/{}/{}/{}",
            self.repo, self.commit, path
        )
    }

    fn path_id(self, source: Source, path: &str) -> Option<String> {
        if source == Source::Superpowers {
            return superpowers::member_id(self, path);
        }
        if source == Source::KayKit {
            return kaykit::member_id(self, path);
        }
        if source == Source::Godot {
            return godot::member_id(self, path);
        }
        if matches!(source, Source::OgaKenney | Source::OgaQuaternius) {
            return oga::member_id(self, path);
        }
        let (base, ext) = path.rsplit_once('.')?;
        if validate_path(path).is_err()
            || base.contains("--")
            || !base.split('/').all(|s| check_id(s).is_ok())
        {
            return None;
        }
        let name = match source {
            Source::GithubIcons if ext == "svg" => {
                base.strip_prefix("icons/").filter(|s| !s.contains('/'))?
            }
            Source::Kenney
                if (base.starts_with("sprites/") && ext == "png")
                    || (base.starts_with("sounds/")
                        && !base[7..].contains('/')
                        && ext == "ogg") =>
            {
                base
            }
            _ => return None,
        };
        let id = format!("{}--{}", self.key, name.replace('/', "--"));
        check_id(&id).ok().map(|_| id)
    }

    pub fn parse(self, source: Source, body: &Value) -> Result<Vec<RemoteAsset>> {
        if source == Source::Superpowers {
            return superpowers::parse(self, body);
        }
        if source == Source::Godot {
            return godot::parse(self, body);
        }
        if matches!(source, Source::OgaKenney | Source::OgaQuaternius) {
            return oga::parse(self, body);
        }
        let files = body["files"].as_array().ok_or("Missing release manifest")?;
        let proof = format!("/{}", self.proof);
        if !files
            .iter()
            .any(|row| row["name"] == proof && row["hash"] == self.proof_hash)
        {
            return Err("The reviewed license document changed".into());
        }
        let mut entries = BTreeMap::new();
        for file in files {
            let Some(path) = file["name"].as_str().and_then(|s| s.strip_prefix('/')) else {
                continue;
            };
            let Some(id) = self.path_id(source, path) else {
                continue;
            };
            let bytes = require_positive(file, "size")?;
            let sha = require(file, "hash")?;
            if entries.insert(path, (id, bytes, sha)).is_some() {
                return Err("Duplicate release entry".into());
            }
        }
        // Bind the exact reviewed file names, sizes and provider SHA-256
        // values. Ignore repository tooling and other unrelated entries.
        let mut digest = Sha256::new();
        for (path, (_, bytes, hash)) in &entries {
            digest.update(format!("/{path} {bytes} {hash}\n"));
        }
        if format!("{:x}", digest.finalize()) != self.scope_hash {
            return Err("Release manifest differs from the reviewed file set".into());
        }
        if source == Source::KayKit {
            return kaykit::parse(self, entries);
        }
        let mut items = Vec::with_capacity(entries.len());
        for (path, (id, bytes, hash)) in entries {
            let file = path.rsplit('/').next().ok_or("Missing original filename")?;
            let (stem, format) = file.rsplit_once('.').ok_or("Missing format")?;
            let title = stem.replace(['_', '-'], " ");
            let (kind, labels) = match format {
                "svg" => ("UI Icon", "ui map icon marker pictogram"),
                "ogg" => ("Sound Effect", "sound audio sfx"),
                "png" if path.contains("/tiles/") => ("Tile", "tile sprite 2d"),
                "png" if path.contains("/cursors/") => ("UI Cursor", "cursor sprite ui"),
                "png" if path.contains("/particles/") => ("Particle", "particle sprite vfx"),
                "png" => ("Sprite", "sprite 2d"),
                _ => return Err("Unsupported release file".into()),
            };
            let mut asset = initial(source, &id, &title, kind, &self.github(self.proof))?;
            asset.creator = match source {
                Source::Kenney => "Kenney",
                Source::GithubIcons if self.key == "maki" => "Mapbox",
                _ => "",
            }
            .into();
            asset.tags = labels.split_whitespace().map(str::to_owned).collect();
            asset.tags.push(self.name.into());
            asset.url = self.github(path);
            asset.version = Some(self.commit.into());
            let url = self.raw(path);
            // Avoid pulling oversized originals just to fill a gallery cell.
            if bytes <= 512 * 1024 {
                asset.preview_url = Some(url.clone());
            }
            asset.metadata = json!({
                "collection":self.name,"repository":format!("https://github.com/{}",self.repo),
                "source_revision":self.commit, "relative_path":path,"original_filename":file,
                "publisher": self.repo.split('/').next(), "info_url":self.index_url()?.as_str(),
                "license_evidence":"reviewed release document and file set",
                "license_document_sha256":hash_hex(self.proof_hash)?,
                "license_scope":if source==Source::Kenney {"sprites and sounds only"} else {"map icon SVGs only"},
                "release_manifest_sha256":self.scope_hash,"sha256":hash_hex(hash)?,
                "tag_evidence":"inferred from file name and reviewed folder",
                "title_evidence":"original file stem with word separators normalized",
            });
            if source == Source::Kenney {
                asset.metadata["creator_url"] = "https://github.com/KenneyNL".into();
            }
            asset.variants.push(Variant {
                id: format.into(),
                format: format.into(),
                filename: file.into(),
                url,
                bytes: Some(bytes),
                ..Default::default()
            });
            items.push(asset);
        }
        Ok(items)
    }
}

pub(super) fn identify(path: &str) -> Result<(String, String)> {
    for source in crate::SOURCES {
        for p in packs(source) {
            if let Some(relative) = path.strip_prefix(&format!("/{}/blob/{}/", p.repo, p.commit))
                && let Some(id) = p.path_id(source, relative)
            {
                return Ok((source.id().into(), id));
            }
        }
    }
    Err("Use an exact file link from a supported GitHub release".into())
}

pub(super) fn valid_url(source: Source, url: &Url) -> bool {
    url.host_str() == Some("raw.githubusercontent.com")
        && url.query().is_none()
        && packs(source).iter().any(|p| {
            url.path()
                .strip_prefix(&format!("/{}/{}/", p.repo, p.commit))
                .is_some_and(|relative| {
                    p.path_id(source, relative).is_some()
                        || (matches!(source, Source::OgaKenney | Source::OgaQuaternius)
                            && oga::attachment(*p, relative))
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_folders_only() {
        let pack = KENNEY[0];
        let source = Source::Kenney;
        let id = pack
            .path_id(source, "sprites/tiles/tile-grass.png")
            .unwrap();
        assert_eq!(id, "match3--sprites--tiles--tile-grass");
        for path in [
            "LICENSE",
            "scripts/main.gd",
            "sprites/../x.png",
            "sprites/item.png.import",
            "icon.png",
            "sounds/code.exe",
            "sprites/CON.png",
            "screenshots/screenshot.png",
        ] {
            assert!(pack.path_id(source, path).is_none());
        }
        let link = pack.github("sprites/tiles/tile-grass.png");
        let identity = crate::identify_url(&link).unwrap();
        assert_eq!(identity, ("kenney".into(), id));
        assert!(crate::identify_url(&link.replace(pack.commit, "main")).is_err());
        assert!(
            pack.parse(
                source,
                &json!({"files":[{"name":"/README.md","hash":pack.proof_hash}]})
            )
            .is_err()
        );
    }
}
