//! Asset-specific projection of official public APIs. Search hits never grant
//! download authority: the item and selected file are resolved again on use.
use crate::catalog::{Page, fetch_json};
use crate::{RemoteAsset, Result, Source, Variant, check_id, http, now, transfer};
use reqwest::Url;
use serde_json::{Value, json};
use std::collections::HashSet;

const AMBIENT_FIELDS: &str = "type,title,url,shortDescription,longDescription,tags,thumbnails,downloads,downloadStatistics,maps,dimensions,releaseDate,technique,colors";

pub(super) fn require<'a>(row: &'a Value, key: &str) -> Result<&'a str> {
    row[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing {key} in source metadata"))
}

pub(super) fn require_positive(row: &Value, key: &str) -> Result<u64> {
    row[key]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("Expected a positive {key} in source metadata"))
}

pub(super) fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect()
}

pub(super) fn initial(
    source: Source,
    id: &str,
    name: &str,
    kind: &str,
    license_url: &str,
) -> Result<RemoteAsset> {
    source.check_id(id)?;
    Ok(RemoteAsset {
        id: id.to_owned(),
        name: name.to_owned(),
        kind: kind.to_owned(),
        source: source.id().to_owned(),
        source_name: source.name().to_owned(),
        license: "CC0-1.0".into(),
        license_url: license_url.into(),
        observed_at: now(),
        free: true,
        url: source.page_url(id),
        ..Default::default()
    })
}

fn checked_preview(source: Source, row: &Value) -> Option<String> {
    row.as_str()
        .filter(|url| transfer::preview_url(source, url).is_ok())
        .map(str::to_owned)
}

fn poly_asset(id: &str, row: &Value) -> Result<RemoteAsset> {
    let kind = match row["type"].as_u64() {
        Some(0) => "HDRI",
        Some(1) => "Texture",
        Some(2) => "3D Model",
        _ => return Err("Unrecognized Poly Haven asset type".into()),
    };
    let mut asset = initial(
        Source::PolyHaven,
        id,
        require(row, "name")?,
        kind,
        "https://polyhaven.com/license",
    )?;
    if let Some(authors) = row["authors"].as_object() {
        asset.creator = authors.keys().cloned().collect::<Vec<_>>().join(", ");
    }
    asset.tags = strings(&row["tags"]);
    asset.version = row["files_hash"].as_str().map(str::to_owned);
    asset.published = row["date_published"].as_u64().map(|t| t.to_string());
    asset.description = row["description"].as_str().unwrap_or_default().to_owned();
    asset.preview_url = checked_preview(Source::PolyHaven, &row["thumbnail_url"]);
    asset.metadata = json!({
        "authors":row["authors"],"category":row["category"],"categories":row["categories"],
        "attributes":row["attributes"],"dimensions":row["dimensions"],"max_resolution":row["max_resolution"],
        "polycount":row["polycount"],"date_published":row["date_published"],"files_hash":row["files_hash"],
        "download_count":row["download_count"],"lods":row["lods"],"texel_density":row["texel_density"],
        "license_evidence":"provider asset policy","api_credit":"Poly Haven",
        "info_url":format!("https://api.polyhaven.com/info/{id}"),
    });
    Ok(asset)
}

fn poly_file(id: &str, item: &Value, relative: Option<&str>) -> Result<Variant> {
    let raw = require(item, "url")?;
    let url = transfer::file_url(Source::PolyHaven, raw)?;
    let name = relative
        .or_else(|| url.path_segments()?.next_back())
        .ok_or("Missing source filename")?;
    transfer::validate_path(name)?;
    let format = name
        .rsplit_once('.')
        .ok_or("Missing file extension")?
        .1
        .to_ascii_lowercase();
    let md5 = require(item, "md5")?;
    if md5.len() != 32 || !md5.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid provider checksum".into());
    }
    let mut variant = Variant {
        id: id.to_owned(),
        filename: name.into(),
        format,
        bytes: Some(require_positive(item, "size")?),
        md5: Some(md5.to_ascii_lowercase()),
        url: raw.into(),
        includes: Vec::new(),
    };
    if let Some(inc) = item.get("include").filter(|v| !v.is_null()) {
        if relative.is_some() {
            return Err("Unexpected nested file set".into());
        }
        for (dependency, info) in inc.as_object().ok_or("Invalid Poly Haven file set")? {
            variant
                .includes
                .push(poly_file(dependency, info, Some(dependency))?);
        }
    }
    Ok(variant)
}

fn poly_variants(files: &Value) -> Result<Vec<Variant>> {
    fn walk(node: &Value, prefix: &str, depth: usize, variants: &mut Vec<Variant>) -> Result<()> {
        if node.get("url").is_some() {
            if prefix.is_empty() {
                return Err("File identity missing".into());
            }
            variants.push(poly_file(prefix, node, None)?);
        } else {
            if depth > 4 {
                return Err("Unknown file selection hierarchy".into());
            }
            for (k, value) in node
                .as_object()
                .ok_or("Malformed Poly Haven file manifest")?
            {
                if k.is_empty() || k.contains('/') || k.chars().any(char::is_control) {
                    return Err("Ambiguous variant key".into());
                }
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}/{k}")
                };
                walk(value, &key, depth + 1, variants)?;
            }
        }
        Ok(())
    }
    let mut variants = Vec::new();
    walk(files, "", 0, &mut variants)?;
    Ok(variants)
}

fn ambient_asset(row: &Value) -> Result<RemoteAsset> {
    let id = require(row, "id")?;
    let source = Source::AmbientCg;
    let kind = match require(row, "type")? {
        "material" => "Material",
        "hdri" => "HDRI",
        "3d-model" => "3D Model",
        "plain-image" => "Image",
        "decal" => "Decal",
        "atlas" => "Atlas",
        "brush" => "Brush",
        "terrain" => "Terrain",
        "hdri-element" => "HDRI Element",
        "substance" => "Substance",
        _ => return Err("Unknown ambientCG asset type".into()),
    };
    let mut asset = initial(
        source,
        id,
        require(row, "title")?,
        kind,
        "https://docs.ambientcg.com/license/",
    )?;
    if require(row, "url")? != asset.url {
        return Err("Mismatched ambientCG asset URL".into());
    }
    asset.tags = strings(&row["tags"]);
    asset.description = ["longDescription", "shortDescription"]
        .iter()
        .find_map(|k| row[*k].as_str().filter(|s| !s.is_empty()))
        .unwrap_or_default()
        .to_owned();
    asset.published = row["releaseDate"].as_str().map(str::to_owned);
    asset.preview_url = checked_preview(source, &row["thumbnails"]["256-PNG"]);
    // v3 does not give a personal author on these records. Preserve the
    // provider's own credit and let the creator stay unknown.
    asset.metadata = json!({
        "publisher":"ambientCG", "credit":format!("{} from ambientCG.com, CC0 1.0",asset.name),
        "type":row["type"],"shortDescription":row["shortDescription"],"technique":row["technique"],
        "maps":row["maps"],"dimensions":row["dimensions"],"colors":row["colors"],
        "download_count":row["downloadStatistics"]["total"].as_u64(),
        "download_statistics":row["downloadStatistics"],
        "releaseDate":row["releaseDate"],
        "license_evidence":"provider asset policy",
        "info_url":format!("https://ambientcg.com/api/v3/assets?id={id}"),
    });
    let downloads = row["downloads"]
        .as_array()
        .ok_or("Missing ambientCG downloads")?;
    let mut keys: HashSet<String> = HashSet::new();
    for entry in downloads {
        let attrs = require(entry, "attributes")?;
        let ext = require(entry, "extension")?;
        let filename = format!("{id}_{attrs}.{ext}");
        transfer::validate_path(&filename)?;
        let raw = require(entry, "url")?;
        if raw != format!("https://ambientcg.com/get?file={filename}") {
            return Err("Mismatched ambientCG file ID".into());
        }
        transfer::file_url(source, raw)?;
        let key = if downloads
            .iter()
            .any(|other| other["attributes"] == attrs && other["extension"] != ext)
        {
            format!("{attrs}.{ext}")
        } else {
            attrs.into()
        };
        if !keys.insert(key.clone()) {
            return Err("Duplicate ambientCG file key".into());
        }
        asset.variants.push(Variant {
            id: key,
            filename,
            format: ext.to_ascii_lowercase(),
            bytes: Some(require_positive(entry, "size")?),
            url: raw.into(),
            ..Default::default()
        });
    }
    order_variants(&mut asset);
    Ok(asset)
}

fn three_d_asset(row: &Value) -> Result<RemoteAsset> {
    let source = Source::ThreeDAssets;
    let slug = require(row, "slug")?;
    if row["status"] != "published"
        || row["license"]["slug"] != "cc0-1.0"
        || row["license"]["attributionRequired"] != false
        || row["license"]["url"] != "https://creativecommons.org/publicdomain/zero/1.0/"
    {
        return Err("This listing needs a manual publication or license review".into());
    }
    let mut asset = initial(
        source,
        slug,
        require(row, "title")?,
        "3D Model",
        "https://3dassets.dev/license",
    )?;
    let id = require(row, "id")?;
    if !id.bytes().all(|b| b.is_ascii_digit()) || require(row, "url")? != asset.url {
        return Err("Unexpected 3DAssets.dev identifier".into());
    }
    let url = require(row, "cdnUrl")?;
    let path = transfer::file_url(source, url)?;
    let version = path
        .path()
        .strip_prefix(&format!("/assets/{id}/"))
        .and_then(|s| s.strip_suffix("/model.glb"))
        .filter(|v| v.starts_with('v') && v.len() > 1 && v[1..].bytes().all(|b| b.is_ascii_digit()))
        .ok_or("Mismatched 3DAssets.dev file version")?;
    asset.version = Some(version.into());
    asset.creator = row["contributor"]["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| row["contributor"]["username"].as_str())
        .unwrap_or_default()
        .into();
    asset.tags = row["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["title"].as_str().map(str::to_owned))
        .collect();
    asset.description = row["description"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| row["summary"].as_str())
        .unwrap_or_default()
        .into();
    asset.published = row["publishedAt"].as_str().map(str::to_owned);
    asset.preview_url = checked_preview(source, &row["thumbnailUrl"])
        .filter(|u| u == &format!("https://cdn.3dassets.dev/assets/{id}/{version}/thumb.webp"));
    let username = row["contributor"]["username"]
        .as_str()
        .filter(|s| check_id(s).is_ok());
    asset.metadata = json!({
        "provider_id":id,"category":row["category"]["title"],"stats":row["stats"],"summary":row["summary"],
        "aiGenerated":row["aiGenerated"],"aiModel":row["aiModel"],"updatedAt":row["updatedAt"],"downloads":row["downloads"],
        "download_count":row["downloads"].as_u64(),"publishedAt":row["publishedAt"],
        "contributor":username,"creator_url":username.map(|s|format!("https://3dassets.dev/u/{s}")),
        "license_evidence":"item license","license_slug":row["license"]["slug"],"license_deed":row["license"]["url"],
        "info_url":format!("https://3dassets.dev/api/v1/assets/{slug}"),"original_filename":"model.glb",
        "representation":"Provider-optimized GLB"
    });
    asset.variants.push(Variant {
        id: "glb".into(),
        filename: format!("{slug}.glb"),
        format: "glb".into(),
        bytes: Some(require_positive(&row["stats"], "fileSize")?),
        url: url.into(),
        ..Default::default()
    });
    Ok(asset)
}

/// Best source representation first. A lower-quality file always has a distinct
/// ID. The requester can inspect exact file sizes and choose one explicitly.
fn order_variants(asset: &mut RemoteAsset) {
    use std::cmp::Reverse;
    let kind = asset.kind.as_str();
    asset.variants.sort_by_cached_key(|v| {
        let id = v.id.to_ascii_lowercase();
        let primary = match kind {
            "3D Model" | "Texture" => match v.format.as_str() {
                "blend" => 5,
                "gltf" | "glb" => 4,
                "fbx" => 3,
                "usd" | "usdc" => 2,
                _ if id.starts_with("diffuse/") => 1,
                _ => 0,
            },
            "HDRI" if id.starts_with("hdri/") => 1,
            _ => 0,
        };
        let pixels = id
            .split(['/', '-', '.'])
            .filter_map(|s| s.strip_suffix('k')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        let quality = if id.starts_with("hq-") {
            2
        } else if id.starts_with("lq-") {
            0
        } else {
            1
        };
        let lossless = id.ends_with("png") || id.ends_with("exr");
        (Reverse((primary, quality, pixels, lossless)), id)
    });
}

pub(super) fn search_url(source: Source, query: &str, limit: usize, offset: usize) -> Result<Url> {
    match source {
        Source::PolyHaven => http::clean_url("https://api.polyhaven.com/assets"),
        Source::FreeSoundEffects => http::clean_url(crate::audio::CATALOG),
        Source::FreesoundLoops => http::clean_url(crate::loops::RECORD),
        Source::Commons => crate::commons::index(false),
        Source::Kitbitz => http::clean_url(crate::kitbitz::ENDPOINT),
        Source::Kitpile => http::clean_url(crate::kitpile::INDEX),
        Source::HuggingFace => crate::huggingface::dataset(query)?.index_url(),
        Source::Blender => crate::blender::library(query)?.index_url(),
        Source::Kenney
        | Source::Superpowers
        | Source::KayKit
        | Source::GithubIcons
        | Source::OgaKenney
        | Source::OgaQuaternius
        | Source::Godot => crate::github::pack(source, query)?.index_url(),
        Source::AmbientCg => {
            let mut url = http::clean_url("https://ambientcg.com/api/v3/assets")?;
            url.query_pairs_mut()
                .append_pair("include", AMBIENT_FIELDS)
                .append_pair("q", query)
                .append_pair("limit", &limit.to_string())
                .append_pair("offset", &offset.to_string());
            Ok(url)
        }
        Source::ThreeDAssets => {
            let mut url = http::clean_url("https://3dassets.dev/api/v1/assets")?;
            let page = offset / limit + 1;
            url.query_pairs_mut()
                .append_pair("limit", &limit.to_string())
                .append_pair("page", &page.to_string());
            if !query.is_empty() {
                url.query_pairs_mut().append_pair("q", query);
            }
            Ok(url)
        }
    }
}

pub(super) fn parse_page(
    source: Source,
    key: &str,
    body: &Value,
    offset: usize,
    limit: usize,
) -> Result<Page> {
    let (items, total) = match source {
        Source::Kitpile => {
            let rows = crate::kitpile::catalog(body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::Blender => {
            let rows = crate::blender::library(key)?.parse(body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::HuggingFace => {
            let rows = crate::huggingface::dataset(key)?.parse(body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::Kenney
        | Source::Superpowers
        | Source::KayKit
        | Source::GithubIcons
        | Source::OgaKenney
        | Source::OgaQuaternius
        | Source::Godot => {
            let rows = crate::github::pack(source, key)?.parse(source, body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::FreeSoundEffects => {
            let rows = crate::audio::parse(body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::Commons => {
            let rows = crate::commons::parse(body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::FreesoundLoops => {
            let rows = crate::loops::parse(body)?;
            let count = rows.len();
            (rows, count)
        }
        Source::PolyHaven => {
            let all = body
                .as_object()
                .filter(|v| !v.is_empty())
                .ok_or("Missing Poly Haven catalog")?;
            let items = all
                .iter()
                .map(|(key, v)| poly_asset(key, v))
                .collect::<Result<Vec<_>>>()?;
            (items, all.len())
        }
        Source::AmbientCg | Source::ThreeDAssets | Source::Kitbitz => {
            let (key, count_key) = match source {
                Source::AmbientCg => ("assets", "totalResults"),
                Source::ThreeDAssets => ("data", "total"),
                _ => ("results", "total"),
            };
            let total = body[count_key]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or("Missing provider result count")?;
            let rows = body[key].as_array().ok_or("Missing provider results")?;
            if source == Source::ThreeDAssets
                && (body["page"] != offset / limit + 1 || body["limit"] != limit)
            {
                return Err("3DAssets.dev did not return the requested page".into());
            }
            if rows.len() > limit
                || rows.len() > total.saturating_sub(offset)
                || rows.is_empty() && offset < total
            {
                return Err("Inconsistent provider page. Refresh to continue".into());
            }
            let items = rows
                .iter()
                .map(|row| match source {
                    Source::AmbientCg => ambient_asset(row),
                    Source::ThreeDAssets => three_d_asset(row),
                    _ => crate::kitbitz::project(row, require(body, "version")?),
                })
                .collect::<Result<Vec<_>>>()?;
            (items, total)
        }
    };
    let mut seen = HashSet::new();
    if items.iter().any(|a| !seen.insert(a.id.as_str())) {
        return Err("Duplicate listing in provider page".into());
    }
    Ok(Page::new(source, items, total))
}

pub(super) fn details(source: Source, id: &str) -> Result<RemoteAsset> {
    let load = |raw: &str| {
        fetch_json(source, &http::clean_url(raw)?, None)?
            .map(|response| response.body)
            .ok_or_else(|| "Missing asset details".to_string())
    };
    let asset = match source {
        Source::FreeSoundEffects
        | Source::FreesoundLoops
        | Source::Commons
        | Source::Kenney
        | Source::Superpowers
        | Source::KayKit
        | Source::GithubIcons
        | Source::Godot
        | Source::OgaKenney
        | Source::OgaQuaternius
        | Source::HuggingFace
        | Source::Blender => crate::catalog::item(source, id, true)?,
        Source::Kitbitz => crate::kitbitz::details(id)?,
        Source::Kitpile => crate::kitpile::details(id)?,
        Source::PolyHaven => {
            let row = load(&format!("https://api.polyhaven.com/info/{id}"))?;
            if row["staging"] == true {
                return Err("Poly Haven listing is not published".into());
            }
            let mut asset = poly_asset(id, &row)?;
            let files = load(&format!("https://api.polyhaven.com/files/{id}"))?;
            asset.variants = poly_variants(&files)?;
            order_variants(&mut asset);
            asset
        }
        Source::AmbientCg => {
            let json = load(&format!(
                "https://ambientcg.com/api/v3/assets?id={id}&include={AMBIENT_FIELDS}"
            ))?;
            if json["totalResults"] != 1 {
                return Err("No matching public asset found".into());
            }
            ambient_asset(&json["assets"][0])?
        }
        Source::ThreeDAssets => {
            let json = load(&format!("https://3dassets.dev/api/v1/assets/{id}"))?;
            let mut item = three_d_asset(&json["data"])?;
            if item.id != id {
                return Err("Unexpected item identity returned by source".into());
            }
            // The site's stats refer to a listing. Some published, optimized
            // GLBs differ by a few bytes. Plan against the immutable versioned
            // CDN object, preserving that original observation separately.
            transfer::resolve_glb(&mut item)?;
            item
        }
    };
    if asset.id != id {
        return Err("Unexpected item identity returned by source".into());
    }
    Ok(asset)
}
