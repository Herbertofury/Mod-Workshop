//! Kenney PNG sheets mirrored with explicit CC0 provenance by Zuujis.
//! Only the pinned GitHub release serves catalog and file data. Original
//! OpenGameArt pages and archive paths are retained as attribution evidence.
use super::{Pack, hash_hex};
use crate::{
    RemoteAsset, Result, Source, Variant, adapters::initial, check_id, http,
    transfer::validate_path,
};
use reqwest::{StatusCode, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub(super) const RELEASE: [Pack; 1] = [Pack {
    key: "art",
    name: "OpenGameArt Kenney 2D Art",
    repo: "zuujis-cc0/opengameart-kenney-2d-art",
    commit: "bd6afa5afcddfdf5b9ab147dec172a6dbe2ea265",
    proof: "LICENSE",
    proof_hash: "ogEPNDSH0/dhiv/lT3ifVIdgIzHAqNA/SemnxUfPBJk=",
    scope_hash: "373ecc58950f02e53e83109a2b3f39ae2134d75aa8f6a3e8ac66dcae6efc4626",
}];
const README_SHA: &str = "a69ff330fb10128bc0148f7d5067a9e6cbc9e616c538e1986820f58fb48783f1";
const CATALOG_PREFIX: &str = "https://opengameart.org/content/";

pub(super) fn sheet_id(pack: Pack, raw: &str) -> Option<String> {
    let path = raw.replace("%20", " ");
    if !path.ends_with(".png") || path.contains(['@', '\'', '%']) || validate_path(&path).is_err() {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    if !["tilemap", "tile-map", "sheet", "atlas"]
        .iter()
        .any(|k| lower.contains(k))
        || [
            "logo",
            "input-prompts",
            "preview",
            "sample",
            "example",
            "game-icons-fighter",
        ]
        .iter()
        .any(|k| lower.contains(k))
    {
        return None;
    }
    let (slug, relative) = path.split_once('/')?;
    check_id(slug).ok()?;
    if !relative.contains('/') || slug.contains("--") {
        return None;
    }
    let key = format!("{:x}", Sha256::digest(path.as_bytes()));
    let id = format!("{}--{slug}--{}", pack.key, &key[..16]);
    check_id(&id).ok().map(|_| id)
}

fn proof(pack: Pack, name: &str, expected: &str) -> Result<String> {
    let source = Source::OgaKenney;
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
        return Err("OpenGameArt mirror rights or credits changed. Review this release".into());
    }
    String::from_utf8(bytes).map_err(|_| "Invalid release evidence".into())
}

fn credits(readme: &str) -> Result<HashMap<&str, &str>> {
    // Exact structure of the digest-checked, versioned release document.
    let mut titles = HashMap::new();
    for cell in readme.split("<b><a href=\"").skip(1) {
        let (slug, rest) = cell.split_once("\">").ok_or("Missing archive identity")?;
        let (title, source) = rest
            .split_once("</a></b><br><sub>by Kenney · <a href=\"")
            .ok_or("Unverified pack author")?;
        if title.is_empty()
            || title.len() > 130
            || !source.starts_with(&format!("{CATALOG_PREFIX}{slug}\">source</a></sub>"))
            || titles.insert(slug, title).is_some()
        {
            return Err("Ambiguous pack provenance".into());
        }
    }
    if titles.len() != 157 {
        return Err("Incomplete original credits".into());
    }
    Ok(titles)
}

pub(super) fn parse(pack: Pack, body: &Value) -> Result<Vec<RemoteAsset>> {
    let manifest = body
        .as_str()
        .ok_or("Missing OpenGameArt mirror file manifest")?;
    if format!("{:x}", Sha256::digest(manifest.as_bytes())) != pack.scope_hash {
        return Err("Reviewed artwork manifest changed".into());
    }
    let license_hash = hash_hex(pack.proof_hash)?;
    let rights = proof(pack, pack.proof, &license_hash)?;
    if !rights.contains("CC0 1.0 Universal") {
        return Err("Expected the reviewed CC0 dedication".into());
    }
    let readme = proof(pack, "README.md", README_SHA)?;
    let titles = credits(&readme)?;
    let mut lines = manifest.lines();
    if lines.next() != Some("path\tbytes\tsha256\tmd5\tsource") {
        return Err("Unexpected artwork manifest columns".into());
    }
    let mut items = vec![];
    let mut seen = HashSet::new();
    let mut copies = HashMap::<&str, Vec<usize>>::new();
    for row in lines {
        let mut columns = row.split('\t');
        let path = columns.next().ok_or("Missing archive path")?;
        if !path.ends_with(".png") {
            continue;
        }
        let size = columns
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or("Missing sheet length")?;
        if !(1..=512 * 1024).contains(&size) {
            continue;
        }
        let Some(id) = sheet_id(pack, path) else {
            continue;
        };
        let sha = columns.next().ok_or("Missing sheet digest")?;
        let source = columns.nth(1).ok_or("Missing original archive")?;
        let (archive, member) = source
            .split_once(" → ")
            .ok_or("Unverified archive member")?;
        if !seen.insert(id.clone())
            || sha.len() != 64
            || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            || !archive.starts_with("https://opengameart.org/sites/default/files/")
            || !archive.to_ascii_lowercase().ends_with(".zip")
            || http::clean_url(archive)?.query().is_some()
            || !path.ends_with(member)
        {
            return Err(format!("Invalid artwork identity or original file in {id}"));
        }
        let slug = path.split('/').next().ok_or("Missing collection slug")?;
        let title = titles.get(slug).ok_or("Unverified original artist")?;
        let filename = path.rsplit('/').next().ok_or("Missing PNG name")?;
        let stem = filename.trim_end_matches(".png").replace(['_', '-'], " ");
        let name = format!("{title} · {stem}");
        let lower = path.to_ascii_lowercase();
        let kind = if lower.contains("tile") {
            "Tile Sheet"
        } else {
            "Sprite Sheet"
        };
        let mut item = initial(
            Source::OgaKenney,
            &id,
            &name,
            kind,
            &pack.github(pack.proof),
        )?;
        let escaped = path.replace(' ', "%20");
        item.url = pack.github(&escaped);
        let original = format!("{CATALOG_PREFIX}{slug}");
        let url = pack.raw(&escaped);
        item.creator = "Kenney".into();
        item.description = format!(
            "{title} by Kenney. PNG sheet from {member}, distributed by Zuujis from the OpenGameArt release."
        );
        item.tags = ["sprite", "sheet", "2d", "spritesheet"]
            .map(String::from)
            .to_vec();
        if kind == "Tile Sheet" {
            item.tags.extend(["tileset".into(), "tilemap".into()]);
        }
        if ["ui-pack", "icons", "controls", "hud", "cursor"]
            .iter()
            .any(|token| lower.contains(token))
        {
            item.tags.extend(["UI".into(), "interface".into()]);
        }
        if lower.contains("foliage") {
            item.tags.extend(["trees".into(), "forest".into()]);
        }
        item.version = Some(pack.commit.into());
        item.preview_url = Some(url.clone());
        item.metadata = json!({
            "collection":title,"publisher":"Zuujis","creator_url":"https://kenney.nl/",
            "original_provider":"OpenGameArt","original_url":original,"original_id":slug,
            "original_filename":filename,"archive_member":member,"archive_url":archive,
            "source_revision":pack.commit,"relative_path":path,"repository":format!("https://github.com/{}",pack.repo),
            "license_evidence":"reviewed CC0 mirror, release credits and file manifest",
            "license_document_sha256":license_hash,"release_manifest_sha256":pack.scope_hash,"sha256":sha,
            "credit_document":pack.github("README.md"),"credit_document_sha256":README_SHA,
            "license_scope":"Kenney PNG sprite sheets and tile maps",
            "tag_evidence":"inferred from original archive path and collection title",
            "title_evidence":"original pack title and normalized file stem",
        });
        item.variants.push(Variant {
            id: "png".into(),
            format: "png".into(),
            filename: filename.into(),
            url,
            bytes: Some(size),
            ..Default::default()
        });
        copies.entry(sha).or_default().push(items.len());
        items.push(item);
    }
    if items.is_empty() {
        return Err("No verified artwork sheets".into());
    }
    for indices in copies.values().filter(|ids| ids.len() > 1) {
        let refs=indices.iter().map(|&i|{
            let item=&items[i];
            json!({"id":item.id,"name":item.name,"url":item.url,"creator":item.creator,"license":item.license,
                "original_url":item.metadata["original_url"],"archive_member":item.metadata["archive_member"]})
        }).collect::<Vec<_>>();
        for &i in indices {
            items[i].metadata["same_content"] = Value::Array(refs.clone());
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_is_bound_to_a_selected_sheet_in_this_commit() {
        let pack = RELEASE[0];
        let tiny = "tiny-city/kenney_tiny-city/Tilemap/tilemap.png";
        assert_eq!(
            sheet_id(pack, tiny).unwrap(),
            "art--tiny-city--4cb2522d35f3add6"
        );
        let spaces = "platformer-pack-redux-360-assets/Platformer Pack Redux (360 assets)/Spritesheets/spritesheet_hud.png";
        let url = pack.github(&spaces.replace(' ', "%20"));
        assert_eq!(
            crate::identify_url(&url).unwrap(),
            ("oga-kenney".into(), sheet_id(pack, spaces).unwrap())
        );
        for bad in [
            "logo/pack/sheet.png",
            "pack/Tilemap/../tilemap.png",
            "pack/Tilemap/item.exe",
            "pack/Tilemap/code.php.png?x",
            "pack/Tilemap/preview.png",
            "pack/name/item.png",
            "pack/%2ftilemap/item.png",
        ] {
            assert!(sheet_id(pack, bad).is_none(), "{bad}");
        }
        assert!(parse(pack, &Value::String("changed".into())).is_err());
        assert!(credits("<b><a href=\"other\">Uncredited</a>").is_err());
    }
}
