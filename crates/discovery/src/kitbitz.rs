//! Kitbitz's documented, stateless, public MCP endpoint. Fixed read-only
//! requests only. No dynamic tool execution, credential or session forwarding.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, strings},
    check_id, http, transfer,
};
use reqwest::{StatusCode, Url, header};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(super) const ENDPOINT: &str = "https://mcp.kitbitz.art/";
const PROTOCOL: &str = "2025-06-18";
const SITE: &str = "https://kitbitz.art";
const SOURCE: Source = Source::Kitbitz;
const REPOSITORY: &str = "https://github.com/CaptExcellent/kits-library-assets";
const LICENSE: &str = "https://creativecommons.org/publicdomain/zero/1.0/";

fn post(body: Value) -> Result<Value> {
    http::allowed(SOURCE)?;
    let response = http::client()?
        .post(ENDPOINT)
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::CONTENT_TYPE, "application/json")
        .header("MCP-Protocol-Version", PROTOCOL)
        .body(body.to_string())
        .send()
        .map_err(http::request_error)?;
    if response.headers().contains_key("mcp-session-id") {
        return Err("Kitbitz now requires session handling. Review access".into());
    }
    if body.get("id").is_none() && response.status() == StatusCode::ACCEPTED {
        return Ok(Value::Null);
    }
    if response.status() != StatusCode::OK {
        return Err(http::status_error(SOURCE, &response));
    }
    if response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .and_then(|v| v.split(';').next())
        != Some("application/json")
    {
        return Err("Kitbitz did not return JSON metadata".into());
    }
    let bytes = http::bounded_bytes(response, 2 << 20)?;
    let mut rpc: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Malformed Kitbitz response")?;
    if rpc["jsonrpc"] != "2.0"
        || rpc["id"] != body["id"]
        || !rpc["result"].is_object()
        || rpc["result"]["isError"] == true
        || !rpc["error"].is_null()
    {
        return Err("Kitbitz could not resolve this request. Refresh the listing".into());
    }
    Ok(rpc["result"].take())
}

fn initialize() -> Result<()> {
    static READY: Mutex<bool> = Mutex::new(false);
    let mut ready = READY.lock().unwrap_or_else(|e| e.into_inner());
    if !*ready {
        let hello = post(
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":PROTOCOL,"capabilities":{},
                "clientInfo":{"name":"ModWorkshop","version":env!("CARGO_PKG_VERSION")}
            }}),
        )?;
        if hello["protocolVersion"] != PROTOCOL
            || hello["serverInfo"]["name"] != "kitbitz"
            || !hello["capabilities"]["tools"].is_object()
            || !hello["capabilities"]["resources"].is_object()
        {
            return Err("Incompatible Kitbitz API. Check the provider documentation".into());
        }
        post(json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}))?;
        *ready = true;
    }
    Ok(())
}

fn resource(uri: &str) -> Result<Value> {
    initialize()?;
    let answer =
        post(json!({"jsonrpc":"2.0","id":2,"method":"resources/read","params":{"uri":uri}}))?;
    let item = &answer["contents"][0];
    if item["uri"] != uri || item["mimeType"] != "application/json" {
        return Err("Mismatched public Kitbitz resource".into());
    }
    serde_json::from_str(require(item, "text")?)
        .map_err(|_| "Invalid Kitbitz catalog record".into())
}

fn revision() -> Result<String> {
    static EVIDENCE: Mutex<Option<(Instant, String)>> = Mutex::new(None);
    let mut evidence = EVIDENCE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, version)) = &*evidence
        && at.elapsed() < Duration::from_secs(90)
    {
        return Ok(version.clone());
    }
    let summary = resource("kits://catalog/summary")?;
    let rev = require(&summary["source"], "assetRevision")?;
    if summary["schemaVersion"] != 1
        || summary["license"]["id"] != "CC0-1.0"
        || summary["license"]["url"] != LICENSE
        || summary["source"]["assetRepository"] != REPOSITORY
        || rev.len() != 40
        || !rev.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Review Kitbitz catalog ownership or license changes".into());
    }
    *evidence = Some((Instant::now(), rev.to_owned()));
    Ok(rev.to_owned())
}

pub(super) fn search(query: &str, limit: usize, offset: usize) -> Result<Value> {
    if query.chars().count() > 200 || offset > u32::MAX as usize {
        return Err("Use up to 200 search characters and a valid Kitbitz offset".into());
    }
    let rev = revision()?;
    let mut result = post(json!({
        "jsonrpc":"2.0", "id":3, "method":"tools/call",
        "params":{"name":"search_illustrations","arguments":{
            "query":query,"limit":limit,"cursor":format!("v1:{offset}")
        }}
    }))?;
    let mut body = result["structuredContent"].take();
    let count = body["results"]
        .as_array()
        .ok_or("Missing Kitbitz search results")?
        .len();
    let total = body["total"]
        .as_u64()
        .ok_or("Missing Kitbitz result count")?;
    let end = offset + count;
    if (end as u64) < total && body["nextCursor"] != format!("v1:{end}") {
        return Err("Kitbitz pagination changed. Refresh this search".into());
    }
    body["version"] = rev.into();
    Ok(body)
}

fn kit_ok(kit: &str) -> bool {
    kit.ends_with("-kit") && kit.len() > 4 && kit.len() <= 60 && check_id(kit).is_ok()
}

pub(super) fn check_asset_id(id: &str) -> Result<(&str, &str)> {
    let (kit, file) = id
        .split_once(':')
        .ok_or("Expected Kitbitz asset ID including kit")?;
    if id.len() > 240
        || !kit_ok(kit)
        || file.contains('/')
        || transfer::validate_path(file).is_err()
    {
        return Err("Malformed Kitbitz asset ID".into());
    }
    Ok((kit, file))
}

pub(super) fn link_alias(path: &str) -> Result<String> {
    let (kit, slug) = path
        .strip_prefix("/illustrations/")
        .and_then(|s| s.split_once('/'))
        .ok_or("Expected a public Kitbitz illustration URL")?;
    if !kit_ok(kit)
        || check_id(slug).is_err()
        || !slug.rsplit_once('-').is_some_and(|(name, hash)| {
            !name.is_empty() && hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit())
        })
    {
        return Err("Expected a public Kitbitz illustration slug".into());
    }
    Ok(format!("{kit}__{slug}"))
}

/// Listing pages use friendly slugs distinct from the official stable asset
/// IDs. Resolve a pasted slug against the provider's own kit metadata.
pub(super) fn resolve_alias(alias: &str) -> Result<String> {
    let (kit, slug) = alias.split_once("__").ok_or("Invalid Kitbitz listing")?;
    let path = format!("/illustrations/{kit}/{slug}");
    if link_alias(&path)? != alias {
        return Err("Mismatched illustration alias".into());
    }
    let response = resource(&format!("kits://kit/{kit}"))?;
    let url = format!("{SITE}{path}");
    let mut rows = response["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["detailUrl"] == url && row["kit"] == kit);
    let row = rows.next().ok_or("Unknown Kitbitz listing URL")?;
    if rows.next().is_some() {
        return Err("Ambiguous illustration URL".into());
    }
    let id = require(row, "assetId")?;
    if check_asset_id(id)?.0 != kit {
        return Err("Mismatched illustration identity".into());
    }
    Ok(id.to_owned())
}

/// Decode only the expected safe filename escapes. No second decoding or
/// URL-as-path joining. Every path stays under one documented asset origin.
pub(super) fn file_parts(url: &Url) -> Result<(&str, String)> {
    let (kit, encoded) = url
        .path()
        .strip_prefix("/kits/")
        .and_then(|s| s.split_once('/'))
        .ok_or("Unexpected Kitbitz file path")?;
    if url.host_str() != Some("assets.kitbitz.art")
        || url.query().is_some()
        || !kit_ok(kit)
        || encoded.contains('/')
        || !encoded.ends_with(".png") && !encoded.ends_with(".svg")
    {
        return Err("Unexpected Kitbitz file URL".into());
    }
    let name = encoded
        .replace("%20", " ")
        .replace("%40", "@")
        .replace("%27", "'")
        .replace("%28", "(")
        .replace("%29", ")");
    transfer::validate_path(&name)?;
    Ok((kit, name))
}

fn original_name(name: &str) -> &str {
    name.strip_suffix("@2x")
        .or_else(|| name.strip_suffix("@3x"))
        .unwrap_or(name)
}

pub(super) fn file_matches(id: &str, url: &Url) -> bool {
    let Ok((kit, stem)) = check_asset_id(id) else {
        return false;
    };
    let Ok((folder, file)) = file_parts(url) else {
        return false;
    };
    folder == kit
        && file
            .rsplit_once('.')
            .is_some_and(|(base, _)| original_name(base) == original_name(stem))
}

pub(super) fn project(row: &Value, version: &str) -> Result<RemoteAsset> {
    let id = require(row, "assetId")?;
    let (kit, _) = check_asset_id(id)?;
    let url = require(row, "detailUrl")?;
    let path = url.strip_prefix(SITE).ok_or("Invalid Kitbitz site")?;
    if !link_alias(path)?.starts_with(&format!("{kit}__")) || row["kit"] != kit {
        return Err("Mismatched illustration kit".into());
    }
    let kind = match row["assetKind"].as_str() {
        Some("tile") => "Tile",
        Some("character" | "object") => "Sprite",
        _ => "Illustration",
    };
    let mut asset = initial(
        SOURCE,
        id,
        require(row, "name")?,
        kind,
        "https://kitbitz.art/docs/license",
    )?;
    asset.url = url.into();
    asset.version = Some(version.into());
    asset.description = row["description"].as_str().unwrap_or_default().into();
    asset.tags = strings(&row["tags"]);
    asset.preview_url = row["previewUrl"]
        .as_str()
        .filter(|s| transfer::preview_url(SOURCE, s).is_ok_and(|u| file_matches(id, &u)))
        .map(str::to_owned);
    asset.metadata = json!({
        "provider_id":id, "publisher":"Kitbitz","credit":"Kitbitz", "info_url":ENDPOINT,
        "license_evidence":"catalog summary and provider illustration license",
        "license_deed":LICENSE,"license_scope":"original artwork only",
        "repository":REPOSITORY,"source_revision":version,"kit":kit,
        "category":row["category"],"canonicalType":row["canonicalType"],"collections":row["collections"],
        "assetKind":row["assetKind"],"material":row["material"],"primaryColor":row["primaryColor"],
        "secondaryColor":row["secondaryColor"],"orientation":row["orientation"],
        "scale":row["scale"],"brightness":row["brightness"],"dimensions":row["dimensions"],
        "environments":row["environments"],"scenes":row["scenes"],"aliases":row["aliases"],
        "formats":if row["formats"]["svg"].is_boolean(){row["formats"].clone()}else{Value::Null}
    });
    Ok(asset)
}

pub(super) fn details(id: &str) -> Result<RemoteAsset> {
    check_asset_id(id)?;
    let rev = revision()?;
    let result = post(json!({"jsonrpc":"2.0","id":4,"method":"tools/call",
        "params":{"name":"get_illustration","arguments":{"assetId":id}}}))?;
    let row = &result["structuredContent"]["asset"];
    if row["assetId"] != id {
        return Err("Unexpected Kitbitz illustration identity".into());
    }
    let mut item = project(row, &rev)?;
    let mut unavailable = Vec::new();
    for (key, format) in [
        ("svg", "svg"),
        ("png3x", "png"),
        ("png2x", "png"),
        ("png1x", "png"),
    ] {
        let Some(raw) = row["formats"][key].as_str() else {
            continue;
        };
        let url = transfer::file_url(SOURCE, raw)?;
        if !file_matches(id, &url) || !url.path().ends_with(&format!(".{format}")) {
            return Err("Illustration file belongs to another entry".into());
        }
        let (_, filename) = file_parts(&url)?;
        let mut file = Variant {
            id: key.into(),
            format: format.into(),
            filename,
            url: raw.into(),
            ..Default::default()
        };
        match transfer::resolve_artwork(&mut file) {
            Ok(()) => item.variants.push(file),
            Err(reason) => unavailable.push(json!({"variant":key,"reason":reason})),
        }
    }
    if item.variants.is_empty() {
        return Err("Could not verify a Kitbitz delivery file. Refresh this illustration".into());
    }
    item.metadata["unavailable_formats"] = Value::Array(unavailable);
    item.metadata["validator"] = "CDN HEAD ETag checked against file MD5 on download".into();
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_identity_and_alias() {
        let id = "city-kit:Building 01@2x";
        assert_eq!(check_asset_id(id).unwrap(), ("city-kit", "Building 01@2x"));
        let png =
            http::clean_url("https://assets.kitbitz.art/kits/city-kit/Building%2001%402x.png")
                .unwrap();
        let svg =
            http::clean_url("https://assets.kitbitz.art/kits/city-kit/Building%2001.svg").unwrap();
        assert!(file_matches(id, &png) && file_matches(id, &svg));
        assert!(!file_matches("city-kit:Building 02", &svg));
        assert!(!file_matches("other-kit:Building 01", &svg));
        assert!(check_asset_id("city-kit:../../bad").is_err());
        assert!(link_alias("/illustrations/city-kit/storefront-shop-d7093dc8").is_ok());
        assert!(link_alias("/illustrations/city-kit/../a").is_err());
    }
}
