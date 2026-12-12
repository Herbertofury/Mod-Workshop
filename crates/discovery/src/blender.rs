//! Blender's public Remote Asset Libraries v1 protocol. Each reviewed
//! extension archive contains a manifest only. We use its published library
//! URL directly and never install an extension or start Blender.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, require_positive, strings},
    catalog, check_id, http, transfer,
};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
const SOURCE: Source = Source::Blender;
const HOST: &str = "cdn.extensions.blender.org";
const PREFIX: &str = "/asset-libraries/";

#[derive(Clone, Copy)]
pub(super) struct Library {
    pub key: &'static str,
    name: &'static str,
    manifest_zip: &'static str,
    index: &'static str,
}

// Re-review the extension manifest, permissions, license and top-level
// _asset-library-meta.json before changing either digest. No script permission.
pub(super) const LIBRARIES: [Library; 6] = [
    Library {
        key: "rileyb3d",
        name: "rileyb3d Models",
        manifest_zip: "aa1acacfb958c3604e1c8051fdf69982b907c0993b2ea8283a463bbb5f7efd2f",
        index: "56daebf91438d494233c74243b928b5e1062f9f3242840898e512935b6e32bc9",
    },
    Library {
        key: "poly-haven",
        name: "Poly Haven Lite",
        manifest_zip: "2e1b54ec5a2b9818a0e59d282dae0d26a433d32f08f8160558d00766deb6cf25",
        index: "8addbf266b5b7fb5c6d0672a77acc967d744aa45e3bb704082d2202599e17931",
    },
    Library {
        key: "ambientcg",
        name: "ambientCG Lite",
        manifest_zip: "7a61964899d75a205bacf37fa95d2026adadffaf117a1f25ed5c60d57f7c67b0",
        index: "5d28a5a7469606ae8fac423bcc32d8aa829b81459a0770694e2cccc251067dc5",
    },
    Library {
        key: "charge",
        name: "Charge Open Movie Library",
        manifest_zip: "de49bbb7d51c0e25d5c08390867f43d2ed1faf0d2a94a17bd1a7fc2b48076bf4",
        index: "c6158fbbb3de71663396ad5340dbcabff0facbe5f0570693c57235ac4faed517",
    },
    Library {
        key: "cube-diorama",
        name: "Cube Diorama",
        manifest_zip: "a5a34b6a9f7cffd0e4156a7db6b45171334c905a66737856ac7d92241fea4261",
        index: "6b02e9bc5701260bc31bb7019195d35d0bb5ee06f29b78d17e8682b1b580c0e8",
    },
    Library {
        key: "cartesian-caramel-everyday-nodes",
        name: "Cartesian Caramel's Everyday Nodes",
        manifest_zip: "c16a92a8f2c4d9d01eb863a0af6b8dadc5881c6489d28bdba24a4c830a33277f",
        index: "c118c98eed1a384d76ac19f91be41d8b703074a6ab7898f39ca21a841e192224",
    },
];

pub(super) fn library(key: &str) -> Result<Library> {
    LIBRARIES
        .into_iter()
        .find(|p| p.key == key)
        .ok_or_else(|| "Unreviewed Blender library".into())
}

fn digest(reference: &str) -> Result<&str> {
    reference
        .strip_prefix("SHA256:")
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        })
        .ok_or_else(|| "Missing Blender library SHA-256".into())
}

fn route(url: &Url) -> Result<(Library, &str, &str)> {
    if url.host_str() != Some(HOST) {
        return Err("Unexpected Blender file server".into());
    }
    let (key, relative) = url
        .path()
        .strip_prefix(PREFIX)
        .and_then(|s| s.split_once('/'))
        .ok_or("Missing Blender library ID")?;
    let reference = url
        .query()
        .and_then(|s| s.strip_prefix("hash="))
        .ok_or("Missing Blender file hash")?;
    if !relative
        .replace("%20", "")
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"._/-".contains(&c))
        || relative.starts_with('/')
        || relative.contains("//")
    {
        return Err("Unexpected Blender file path".into());
    }
    Ok((library(key)?, relative, digest(reference)?))
}

pub(super) fn verify_catalog(url: &Url, bytes: &[u8]) -> Result<()> {
    let (library, path, hash) = route(url)?;
    if !(path == "_v1/asset-index.json" && hash == library.index
        || path.starts_with("_v1/assets-") && path.ends_with(".json"))
        || format!("{:x}", Sha256::digest(bytes)) != hash
    {
        return Err("Blender library changed since review. Refresh the catalog".into());
    }
    Ok(())
}

pub(super) fn valid_file(url: &Url, preview: bool) -> bool {
    route(url).is_ok_and(|(_, path, _)| {
        if preview {
            path.contains("_thumbnails/") && path.ends_with(".webp")
        } else {
            path.ends_with(".blend")
        }
    })
}

pub(super) fn identify(url: &Url) -> Result<(String, String)> {
    let (lib, path, _) = route(url)?;
    let filename = path
        .rsplit('/')
        .next()
        .ok_or("Missing blend filename")?
        .replace("%20", " ");
    Ok((SOURCE.id().into(), lib.item_id(&filename)?))
}

pub(super) fn preview_digest(id: &str, url: &Url) -> Result<String> {
    let actual = catalog::item(SOURCE, id, false)?;
    if actual.preview_url.as_deref() != Some(url.as_str()) {
        return Err("Blender preview identity changed".into());
    }
    Ok(route(url)?.2.into())
}

#[derive(Default)]
struct FileGroup {
    file: Value,
    members: Vec<Value>,
}

fn take_array(page: &mut Value, key: &str, count: &str) -> Result<Vec<Value>> {
    let Value::Array(array) = page[key].take() else {
        return Err(format!("Missing Blender library {key}"));
    };
    if page[count] != array.len() || array.is_empty() || array.len() > 1_000 {
        return Err(format!("Unexpected Blender library {key} count"));
    }
    Ok(array)
}

impl Library {
    fn url(self, path: &str, hash: &str) -> Result<Url> {
        let url = http::clean_url(&format!(
            "https://{HOST}{PREFIX}{}/{path}?hash={hash}",
            self.key
        ))?;
        route(&url)?;
        Ok(url)
    }

    pub(super) fn index_url(self) -> Result<Url> {
        self.url("_v1/asset-index.json", &format!("SHA256:{}", self.index))
    }

    fn item_id(self, filename: &str) -> Result<String> {
        let stem = filename
            .strip_suffix(".blend")
            .ok_or("Expected a Blender project file")?;
        let id = format!("{}--{}", self.key, stem.replace([' ', '.'], "-"));
        check_id(&id)?;
        Ok(id)
    }

    pub(super) fn parse(self, index: &Value) -> Result<Vec<RemoteAsset>> {
        let pages = index["pages"]
            .as_array()
            .filter(|p| !p.is_empty() && p.len() <= 8)
            .ok_or("Missing Blender catalog pages")?;
        if index["schema_version"] != "1.0.0" {
            return Err("Unsupported Blender library schema".into());
        }
        let mut files = BTreeMap::<String, FileGroup>::new();
        let mut file_count = 0;
        let mut advertised_bytes = 0u64;
        let mut members = 0;
        for (n, page) in pages.iter().enumerate() {
            let path = format!("_v1/assets-{n:05}.json");
            if page["url"] != path {
                return Err("Unexpected Blender catalog page".into());
            }
            let url = self.url(&path, require(page, "hash")?)?;
            let mut body = catalog::fetch_json(SOURCE, &url, None)?
                .ok_or("Missing Blender catalog page")?
                .body;
            for file in take_array(&mut body, "files", "file_count")? {
                // Blender counts a file on each page containing one of its
                // named assets. Verify that total before grouping by path.
                file_count += 1;
                advertised_bytes = advertised_bytes
                    .checked_add(require_positive(&file, "size_in_bytes")?)
                    .ok_or("Blender library byte total overflow")?;
                let path = require(&file, "path")?;
                transfer::validate_path(path)?;
                let group = files.entry(path.to_owned()).or_default();
                if !group.file.is_null() && group.file != file {
                    return Err("Inconsistent Blender file across pages".into());
                }
                group.file = file;
            }
            for asset in take_array(&mut body, "assets", "asset_count")? {
                let paths = asset["files"]
                    .as_array()
                    .filter(|v| v.len() == 1)
                    .ok_or("Unexpected multi-file asset")?;
                let path = paths[0].as_str().ok_or("Missing Blender project name")?;
                let group = files.get_mut(path).ok_or("Missing Blender library file")?;
                group.members.push(asset);
                members += 1;
            }
        }
        if index["file_count"] != file_count
            || index["asset_count"] != members
            || index["asset_size_bytes"] != advertised_bytes
        {
            return Err("Incomplete Blender asset listing".into());
        }
        files
            .into_values()
            .map(|group| self.project(group))
            .collect()
    }

    fn project(self, group: FileGroup) -> Result<RemoteAsset> {
        let path = require(&group.file, "path")?;
        let filename = path.rsplit('/').next().ok_or("Missing Blender filename")?;
        let relative = path.replace(' ', "%20");
        if group
            .file
            .get("url")
            .is_some_and(|other| *other != relative)
        {
            return Err("Unexpected Blender location override".into());
        }
        let reference = require(&group.file, "hash")?;
        let url = self.url(&relative, reference)?;
        if !valid_file(&url, false) {
            return Err("Unexpected Blender file".into());
        }
        let primary = group
            .members
            .iter()
            .find(|row| row["id_type"] == "SCENE")
            .or_else(|| group.members.first())
            .ok_or("Missing Blender asset description")?;
        let mut authors = BTreeSet::new();
        let mut tags = BTreeSet::from(["Blender".to_string(), self.name.to_owned()]);
        let mut names = Vec::new();
        let mut types = BTreeSet::new();
        let mut licenses = BTreeSet::new();
        for member in &group.members {
            let meta = &member["meta"];
            let license = require(meta, "license")?;
            if !matches!(license, "CC0 - Public Domain" | "Creative Commons CC0") {
                return Err("Blender asset license needs review".into());
            }
            licenses.insert(license);
            if let Some(author) = meta["author"].as_str().filter(|v| !v.is_empty()) {
                authors.insert(author);
            }
            tags.extend(strings(&meta["tags"]));
            names.push(require(member, "name")?);
            types.insert(require(member, "id_type")?);
        }
        let kind = match require(primary, "id_type")? {
            "SCENE" => "Scene",
            "NODETREE" => "Geometry Nodes",
            "MATERIAL" => "Material",
            "WORLD" => "World",
            "COLLECTION" | "OBJECT" => "3D Model",
            _ => return Err("Unknown Blender asset category".into()),
        };
        let title = if group.members.len() == 1 || kind == "Scene" {
            require(primary, "name")?.to_owned()
        } else {
            filename.trim_end_matches(".blend").replace('_', " ")
        };
        let page = format!(
            "https://extensions.blender.org/asset-libraries/{}/",
            self.key
        );
        let mut item = initial(SOURCE, &self.item_id(filename)?, &title, kind, &page)?;
        item.url = page;
        item.creator = authors.into_iter().collect::<Vec<_>>().join(", ");
        item.tags = tags.into_iter().collect();
        item.version = Some(digest(reference)?.to_owned());
        let description = primary["meta"]["description"].as_str().unwrap_or_default();
        item.description = if group.members.len() > 1 {
            format!(
                "{} named assets in one Blender file from {}.",
                group.members.len(),
                self.name
            )
        } else {
            description.into()
        };
        let thumbnail = std::iter::once(primary)
            .chain(&group.members)
            .map(|m| &m["thumbnail"])
            .find(|v| !v.is_null());
        if let Some(image) = thumbnail {
            let preview = self.url(require(image, "url")?, require(image, "hash")?)?;
            if !valid_file(&preview, true) {
                return Err("Unexpected Blender preview".into());
            }
            item.preview_url = Some(preview.into());
        }
        item.metadata = json!({
            "provider_id":path,"collection":self.name,"relative_path":path,
            "info_url":self.index_url()?.as_str(),"license_evidence":"reviewed extension manifest and every contained asset",
            "license_scope":"all assets listed for this Blender file","license_labels":licenses,
            "manifest_archive_sha256":self.manifest_zip,"release_manifest_sha256":self.index,
            "license_deed":"https://creativecommons.org/publicdomain/zero/1.0/",
            "sha256":digest(reference)?,"blender_version":group.file["blender_version"],
            "minimum_version":primary["bl_versions"]["min"],"member_count":group.members.len(),
            "members":names,"data_block_types":types,"primary_asset":primary["name"],
            "thumbnail_sha256":thumbnail.and_then(|image|image["hash"].as_str()).and_then(|s|digest(s).ok())
        });
        item.variants.push(Variant {
            id: "blend".into(),
            filename: filename.into(),
            format: "blend".into(),
            url: url.into(),
            bytes: Some(require_positive(&group.file, "size_in_bytes")?),
            ..Default::default()
        });
        Ok(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_catalog_hash_before_page_parsing() {
        let lib = LIBRARIES[0];
        let bytes = b"example catalog";
        let checksum = format!("SHA256:{:x}", Sha256::digest(bytes));
        let page = lib.url("_v1/assets-00000.json", &checksum).unwrap();
        assert!(verify_catalog(&page, bytes).is_ok());
        assert!(verify_catalog(&page, b"changed").is_err());
        assert!(verify_catalog(&lib.index_url().unwrap(), bytes).is_err());
        assert!(lib.url("file.blend", "SHA256:wrong").is_err());
        assert!(
            lib.url("file.blend", &format!("{checksum}&token=test"))
                .is_err()
        );
        let file = lib.url("assets/project.blend", &checksum).unwrap();
        assert_eq!(identify(&file).unwrap().1, "rileyb3d--project");
        assert!(!valid_file(&file, true));
        assert!(!valid_file(&page, false));
        assert!(library("unreviewed").is_err());
    }

    #[test]
    fn one_project_requires_license_for_every_member() {
        let lib = library("cube-diorama").unwrap();
        let project = |second: &str| FileGroup {
            file: json!({"path":"example.blend","hash":format!("SHA256:{}",lib.index),"size_in_bytes":300}),
            members: vec![
                json!({"name":"Wall","id_type":"MATERIAL","meta":{"author":"Studio","license":"CC0 - Public Domain"}}),
                json!({"name":"House","id_type":"SCENE","meta":{"author":"Studio","license":second}}),
            ],
        };
        assert!(lib.project(project("")).is_err());
        assert!(lib.project(project("Noncommercial")).is_err());
        let item = lib.project(project("Creative Commons CC0")).unwrap();
        assert_eq!(item.kind, "Scene");
        assert_eq!(item.name, "House");
        assert_eq!(item.creator, "Studio");
        assert_eq!(item.metadata["members"], json!(["Wall", "House"]));
        assert_eq!(item.variants.len(), 1);
        assert_eq!(item.variants[0].format, "blend");
    }
}
