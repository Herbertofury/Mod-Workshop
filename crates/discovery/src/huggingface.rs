//! Reviewed CodePawl and KinemIQ datasets on the Hugging Face Hub. No repository code,
//! dataset scripts, Python, moving branch or arbitrary user-provided repo.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, require_positive},
    check_id, http, transfer,
};
use reqwest::{StatusCode, Url, blocking::Response, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SOURCE: Source = Source::HuggingFace;
const ROOT: &str = "https://huggingface.co";
const DEED: &str = "https://creativecommons.org/publicdomain/zero/1.0/";
const MOTION_ID: &str = "kinemiq--free-game-animations";
const MOTION_CARD: &str = "888eaced74e0ceee6731d455a0e5477612b8b54a81c1496d5675d7fb164ec0f3";
// Reviewed ZIP choices are offered whole. No automatic extraction of a
// remote archive for an individual clip or a gallery thumbnail.
const ARCHIVES: [(&str, &str, u64, &str); 2] = [
    (
        "fbx",
        "KinemIQ_Free_Animations_CC0_FBX.zip",
        2_590_904,
        "4ecea37e2117a762c8d2be10c7e0f06d9c7c9005af0f9caa64c8ce5d424efb0e",
    ),
    (
        "glb",
        "KinemIQ_Free_Animations_CC0_GLB.zip",
        2_224_141,
        "64ca5ab4a92c9da079c5e88ca509391b0a58a24ccf2a1307b16e2f0fc6b23ffc",
    ),
];

#[derive(Clone, Copy)]
pub(super) struct Dataset {
    pub key: &'static str,
    revision: &'static str,
    author: &'static str,
    homepage: &'static str,
    manifest: &'static str,
    license: &'static str,
}

pub(super) const DATASETS: [Dataset; 3] = [
    Dataset {
        key: "quaternius",
        revision: "9e12c244ad281d644b94e01f23c07bc0f4b46709",
        author: "Quaternius",
        homepage: "https://quaternius.com",
        manifest: "479bd95c1e7d6a6f6758994fbd5faac957626b9bdd67069f91d42a58faf9b1cc",
        license: "c2ae47f3729e459fb62228080e34cda85d426d762e22b4311d81e424957ec0f1",
    },
    Dataset {
        key: "kenney",
        revision: "baae8d764f2e9ce3c7a2ac4849c5f3405026100f",
        author: "Kenney",
        homepage: "https://kenney.nl",
        manifest: "b5ca1c2641b8bc545de3ad01e6ccfadeaf0c3518043f1c01265c028d2d569164",
        license: "fcc1802b084d24969e83d7747d66c38ede644cb16327df07c950a56e705ea838",
    },
    Dataset {
        key: "kinemiq",
        revision: "6a6edb571a1be3441d777298aa0e6eb078228d94",
        author: "Quaternius, KinemIQ",
        homepage: "https://kinemiq.app/free-game-animations/",
        manifest: MOTION_CARD,
        license: MOTION_CARD,
    },
];

pub(super) fn dataset(key: &str) -> Result<Dataset> {
    DATASETS
        .into_iter()
        .find(|d| d.key == key)
        .ok_or_else(|| "Unreviewed Hub dataset".into())
}

impl Dataset {
    fn repository(self) -> String {
        if self.key == "kinemiq" {
            "/datasets/Kinemiq/free-game-animations".into()
        } else {
            format!("/datasets/codepawl/{}-glb", self.key)
        }
    }
    fn prefix(self, route: &str) -> String {
        format!("{}/{route}/{}/", self.repository(), self.revision)
    }
    fn url(self, route: &str, path: &str) -> String {
        format!("{ROOT}{}{path}", self.prefix(route))
    }
    pub(super) fn index_url(self) -> Result<Url> {
        let path = if self.key == "kinemiq" {
            "README.md"
        } else {
            "metadata.jsonl"
        };
        http::clean_url(&self.url("raw", path))
    }

    pub(super) fn parse(self, body: &Value) -> Result<Vec<RemoteAsset>> {
        let manifest = body.as_str().ok_or("Missing Hub release manifest")?;
        if format!("{:x}", Sha256::digest(manifest.as_bytes())) != self.manifest {
            return Err("Hub catalog changed since license review".into());
        }
        if self.key == "kinemiq" {
            return Ok(vec![self.motion_pack(manifest)?]);
        }
        manifest
            .lines()
            .map(|line| {
                let row: Value =
                    serde_json::from_str(line).map_err(|_| "Malformed model catalog row")?;
                self.project(&row)
            })
            .collect()
    }

    fn motion_pack(self, card: &str) -> Result<RemoteAsset> {
        if !card.lines().any(|line| line == "license: cc0-1.0")
            || !ARCHIVES.iter().all(|(_, file, _, _)| card.contains(file))
        {
            return Err("Review KinemIQ license or release files".into());
        }
        let mut item = initial(
            SOURCE,
            MOTION_ID,
            "KinemIQ Free Game Animations",
            "Animation Pack",
            &self.url("blob", "README.md"),
        )?;
        item.creator = self.author.into();
        item.url = item.license_url.clone();
        item.version = Some(self.revision.into());
        item.description = "35 retargeted humanoid animations and a mannequin on a shared 66-bone rig at 30 fps. Choose the FBX or GLB archive.".into();
        item.tags = "animated animation dance idle jump climb walk run sprint sit humanoid mannequin rigged blender unity unreal godot fbx glb"
            .split_whitespace().map(str::to_owned).collect();
        let mut hashes = serde_json::Map::new();
        for (id, filename, bytes, hash) in ARCHIVES {
            item.variants.push(Variant {
                id: id.into(),
                format: "zip".into(),
                filename: filename.into(),
                bytes: Some(bytes),
                url: self.url("resolve", filename),
                ..Default::default()
            });
            hashes.insert(id.into(), hash.into());
        }
        item.metadata = json!({
            "provider_id":"Kinemiq/free-game-animations","creator_url":self.homepage,
            "original_url":"https://quaternius.com/packs/universalanimationlibrary.html",
            "publisher":"KinemIQ","credit":"Motion by Quaternius, retargeted and exported by KinemIQ",
            "repository":format!("{ROOT}{}",self.repository()),"source_revision":self.revision,
            "info_url":self.index_url()?.as_str(),"collection":"Universal Animation Library",
            "license_evidence":"reviewed KinemIQ release card and exact archive checksums",
            "license_document_sha256":self.license,"license_deed":DEED,
            "license_scope":"35 CC0 animations and mannequin in the two listed archives",
            "animated":true,"rigged":true,"bones":66,"frames_per_second":30,"clip_count":35,
            "variant_sha256":hashes
        });
        Ok(item)
    }

    fn project(self, row: &Value) -> Result<RemoteAsset> {
        if row["kind"] != "model"
            || row["license"] != "CC0-1.0"
            || row["authors"] != self.author
            || row["asset_id"] != row["id"]
        {
            return Err("Model license, author or identity needs review".into());
        }
        let kit = require(row, "kit_slug")?;
        let collection = require(row, "kit")?;
        check_id(kit)?;
        let original = match self.key {
            "quaternius" => format!("{}/packs/{kit}.html", self.homepage),
            "kenney" => format!("{}/assets/{kit}", self.homepage),
            _ => return Err("Unknown model creator".into()),
        };
        let preview = require(row, "thumbnail")?;
        let stem = preview
            .strip_prefix("thumbs/")
            .and_then(|s| s.strip_suffix(".webp"))
            .ok_or("Invalid Hub thumbnail")?;
        check_id(stem)?;
        if row["source_url"] != original
            || !stem.starts_with(&format!("{kit}__"))
            || !require(row, "id")?.starts_with(&format!("{kit}/"))
            || row["file_name"] != row["files"]["engine"]
        {
            return Err("Unverified model origin or file identity".into());
        }
        let key = format!("{}--{stem}", self.key);
        let mut item = initial(
            SOURCE,
            &key,
            require(row, "title")?,
            "3D Model",
            &self.url("blob", "LICENSES.md"),
        )?;
        item.creator = self.author.into();
        item.preview_url = Some(self.url("resolve", preview));
        item.url = self.url("blob", require(row, "file_name")?);
        item.version = Some(self.revision.into());
        item.description = format!(
            "{collection} by {}. Converted to GLB by CodePawl.",
            self.author
        );
        item.tags = vec![collection.into(), kit.into()];
        if row["animated"] == true {
            item.tags.push("animation".into());
        }
        for flag in ["animated", "rigged"] {
            if row[flag] == true {
                item.tags.push(flag.into());
            }
        }
        item.metadata = json!({
            "provider_id":row["id"], "creator_url":self.homepage, "original_url":original,
            "publisher":"CodePawl", "credit":format!("3D models by {} ({}), CC0 1.0",self.author,self.homepage),
            "repository":format!("{ROOT}{}",self.repository()), "source_revision":self.revision,
            "info_url":self.index_url()?.as_str(),"collection":collection,
            "license_evidence":"item, reviewed dataset license and pinned model catalog",
            "license_document_sha256":self.license,"release_manifest_sha256":self.manifest,
            "license_deed":DEED,"license_scope":"converted GLB models",
            "triangles":row["triangles"],"size_units":row["size_units"],"animated":row["animated"],
            "rigged":row["rigged"], "clips":row["clips"], "extensions":row["extensions"],
            "validator":"Hub X-Linked-ETag (LFS SHA-256 or Git blob SHA-1) and X-Linked-Size"
        });
        let filename = format!("{stem}.glb");
        transfer::validate_path(&filename)?;
        for (id, folder) in [("engine", "engine"), ("web", "objects")] {
            let path = format!("{folder}/{stem}/{filename}");
            if row["files"][id] != path {
                return Err("Unexpected file in model conversion".into());
            }
            item.variants.push(Variant {
                id: id.into(),
                format: "glb".into(),
                bytes: Some(require_positive(row, &format!("{id}_bytes"))?),
                filename: filename.clone(),
                url: self.url("resolve", &path),
                ..Default::default()
            });
        }
        Ok(item)
    }
}

fn route(path: &str, service: &str, preview: bool) -> Result<(Dataset, String)> {
    for pack in DATASETS {
        let Some(relative) = path.strip_prefix(&pack.prefix(service)) else {
            continue;
        };
        if pack.key == "kinemiq" {
            if !preview
                && (service == "blob" && relative == "README.md"
                    || ARCHIVES.iter().any(|(_, file, _, _)| *file == relative))
            {
                return Ok((pack, MOTION_ID.into()));
            }
            return Err("Expected a reviewed KinemIQ archive".into());
        }
        let stem = if preview {
            relative
                .strip_prefix("thumbs/")
                .and_then(|s| s.strip_suffix(".webp"))
        } else {
            relative
                .strip_prefix("engine/")
                .or_else(|| relative.strip_prefix("objects/"))
                .and_then(|s| s.split_once('/'))
                .filter(|(dir, name)| *name == format!("{dir}.glb"))
                .map(|(dir, _)| dir)
        }
        .ok_or("Unexpected Hub file location")?;
        check_id(stem)?;
        if !stem.contains("__") {
            return Err("Missing Hub model ID".into());
        }
        return Ok((pack, format!("{}--{stem}", pack.key)));
    }
    Err("Expected a model at a reviewed Hugging Face dataset revision".into())
}

pub(super) fn identify(path: &str) -> Result<(String, String)> {
    route(path, "blob", false).map(|(_, id)| (SOURCE.id().into(), id))
}

pub(super) fn file_id(url: &Url, preview: bool) -> Result<String> {
    if url.host_str() != Some("huggingface.co") || url.query().is_some() {
        return Err("Expected a public Hugging Face model address".into());
    }
    route(url.path(), "resolve", preview).map(|(_, id)| id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LinkedHash {
    Lfs(String),
    GitBlob(String),
}

pub(super) fn git_digest(size: u64) -> sha1::Sha1 {
    sha1::Sha1::new().chain_update(format!("blob {size}\0"))
}

impl LinkedHash {
    pub fn verifies(&self, bytes: &[u8]) -> bool {
        match self {
            Self::Lfs(sha) => *sha == format!("{:x}", Sha256::digest(bytes)),
            Self::GitBlob(sha) => {
                *sha == format!(
                    "{:x}",
                    git_digest(bytes.len() as u64)
                        .chain_update(bytes)
                        .finalize()
                )
            }
        }
    }
}

/// The resolver is the source of the actual byte checksum. The CDN ETag
/// identifies its storage object and can differ from that checksum.
pub(super) fn redirect(response: &Response, expected: Option<u64>) -> Result<(Url, LinkedHash)> {
    if !matches!(
        response.status(),
        StatusCode::FOUND | StatusCode::TEMPORARY_REDIRECT
    ) {
        return Err(http::status_error(SOURCE, response));
    }
    let (pack, _) = route(response.url().path(), "resolve", expected.is_none())?;
    let headers = response.headers();
    let read = |name: &str| headers.get(name).and_then(|s| s.to_str().ok());
    let size = read("x-linked-size")
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or("Missing Hub file length")?;
    if read("x-repo-commit") != Some(pack.revision)
        || size == 0
        || expected.map_or(size > 512 * 1024, |n| n != size)
    {
        return Err("Hub file length or repository revision changed".into());
    }
    let sha = read("x-linked-etag")
        .and_then(|s| s.strip_prefix('"')?.strip_suffix('"'))
        .ok_or("Missing Hub content checksum")?
        .to_ascii_lowercase();
    let location = headers
        .get(header::LOCATION)
        .and_then(|s| s.to_str().ok())
        .ok_or("Missing Hub delivery route")?;
    if pack.key == "kinemiq"
        && !ARCHIVES.iter().any(|(_, file, bytes, hash)| {
            *bytes == size && *hash == sha && response.url().as_str() == pack.url("resolve", file)
        })
    {
        return Err("KinemIQ archive differs from the reviewed release".into());
    }
    if response.status() == StatusCode::TEMPORARY_REDIRECT {
        // Small files stored as ordinary Git blobs have a same-origin
        // resolve-cache response. Rebuild the pinned raw URL ourselves.
        let file = response
            .url()
            .path()
            .strip_prefix(&pack.prefix("resolve"))
            .ok_or("Unexpected model path")?;
        let cache = format!(
            "/api/resolve-cache/{}/{}/{}",
            pack.repository().trim_start_matches('/'),
            pack.revision,
            file.replace('/', "%2F")
        );
        if !hex(&sha, 40) || location.split('?').next() != Some(&cache) {
            return Err("Unexpected Hub Git delivery route".into());
        }
        return Ok((
            http::clean_url(&pack.url("raw", file))?,
            LinkedHash::GitBlob(sha),
        ));
    }
    let url = http::clean_url(location)?;
    if !cdn(&url) || !hex(&sha, 64) {
        return Err("Unexpected Hub delivery route".into());
    }
    Ok((url, LinkedHash::Lfs(sha)))
}

fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|c| c.is_ascii_hexdigit())
}

fn cdn(url: &Url) -> bool {
    let Some((repo, object)) = url
        .path()
        .strip_prefix("/xet-bridge-us/")
        .and_then(|s| s.split_once('/'))
    else {
        return false;
    };
    url.host_str() == Some("us.aws.cdn.hf.co") && hex(repo, 24) && hex(object, 64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_blob_hash_includes_header_and_decimal_length() {
        let hash = LinkedHash::GitBlob("ce013625030ba8dba906f756967f9e9ca394464a".into());
        assert!(hash.verifies(b"hello\n"));
        assert!(!hash.verifies(b"hello"));
    }

    #[test]
    fn exact_reviewed_dataset_paths_only() {
        let p = DATASETS[0];
        let stem = "farmbuildings__Barn";
        let path = format!("engine/{stem}/{stem}.glb");
        let page = Url::parse(&p.url("blob", &path)).unwrap();
        let id = "quaternius--farmbuildings__Barn";
        assert_eq!(identify(page.path()).unwrap().1, id);
        let raw = p.url("resolve", &path);
        let file = Url::parse(&raw).unwrap();
        assert_eq!(file_id(&file, false).unwrap(), id);
        assert!(file_id(&file, true).is_err());
        for wrong in [
            raw.replace(p.revision, "main"),
            raw.replace("huggingface.co", "example.com"),
            raw.replace("Barn.glb", "Other.glb"),
            format!("{raw}?test=1"),
        ] {
            assert!(file_id(&Url::parse(&wrong).unwrap(), false).is_err());
        }
        assert!(p.parse(&json!("unreviewed catalog")).is_err());
        assert!(
            p.project(&json!({"kind":"model","license":"CC-BY-4.0","authors":"Quaternius"}))
                .is_err()
        );
        let good = format!(
            "https://us.aws.cdn.hf.co/xet-bridge-us/{}/{}",
            "1".repeat(24),
            "a".repeat(64)
        );
        assert!(cdn(&Url::parse(&good).unwrap()));
        assert!(!cdn(&Url::parse(&good.replace("us.aws.", "")).unwrap()));
    }
}
