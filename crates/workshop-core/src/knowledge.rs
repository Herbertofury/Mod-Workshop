//! Shared, read-only catalog evidence. Historical records never authorize a download, repair or update.
use serde_json::{json, Value};
use std::{collections::HashSet, fs, io, path::Path};

const CREATORS: &str = include_str!("../../../data/catalog/minecraft/creators.json");
const ATLAS: &str = include_str!("../../../data/knowledge/minecraft/version-atlas.json");
const REPAIRS: &str = include_str!("../../../data/knowledge/minecraft/repair-patterns.json");
const RESOURCE_PACKS: &str = include_str!("../../../data/catalog/minecraft/resource-pack-observations.json");
fn invalid(message: impl Into<String>) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, message.into()) }
fn decode(s: &str) -> io::Result<Value> { serde_json::from_str(s).map_err(|e| invalid(e.to_string())) }
fn array<'a>(v: &'a Value, key: &str) -> io::Result<&'a Vec<Value>> {
    v[key].as_array().ok_or_else(|| invalid(format!("missing array: {key}")))
}
fn text_match(v: &Value, query: &str) -> bool { query.is_empty() || v.to_string().to_lowercase().contains(query) }

/// Validate owner-local import without changing it or copying private records into any public store.
/// Complete rows retain sheet coordinates and are evidence, not deduplicated provider identities.
pub fn validate_private_catalog(v: &Value) -> io::Result<()> {
    if v["schema_version"] != 1 || v["kind"] != "minecraft-recommendations" || v["visibility"] != "private-owner-data-do-not-publish" {
        return Err(invalid("unsupported private catalog contract"));
    }
    let records = array(v, "records")?;
    if v["source"]["expected_records"].as_u64() != Some(records.len() as u64) { return Err(invalid("catalog count does not match source declaration")); }
    let digest = v["source"]["workbook_sha256"].as_str().unwrap_or_default();
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(invalid("missing valid source workbook hash")); }
    let mut ids = HashSet::new();
    let mut coordinates = HashSet::new();
    for r in records {
        let id = r["id"].as_str().filter(|x| !x.is_empty()).ok_or_else(|| invalid("record missing identity"))?;
        let row = r["source_row"].as_u64().filter(|n| *n >= 2).ok_or_else(|| invalid("invalid source row"))?;
        if !ids.insert(id) || !coordinates.insert(row) { return Err(invalid("duplicate source identity or coordinate")); }
        if !r["fields"].is_object() { return Err(invalid("record fields missing")); }
    }
    Ok(())
}
pub fn catalog_items(query: Option<&str>, private_import: Option<&Path>) -> io::Result<Value> {
    let creators = decode(CREATORS)?;
    let bundles = array(&creators, "bundles")?;
    let q = query.unwrap_or_default().trim().to_lowercase();
    let mut records = Vec::new();
    let mut creator_total = 0usize;
    let mut videos = 0usize;
    let mut incomplete = 0usize;
    for bundle in bundles {
        let record = &bundle["record"];
        if record["coverage"]["complete"] != true { incomplete += 1; }
        for video in array(record, "videos")? {
            videos += 1;
            for (index, recommendation) in array(video, "mods")?.iter().enumerate() {
                creator_total += 1;
                let item = json!({"kind":"creator-recommendation","id":format!("creator:{}:{}:{}", record["id"].as_str().unwrap_or_default(),video["id"].as_str().unwrap_or_default(),index+1),"creator":record["creator"],"video_id":video["id"],"video_title":video["title"],"video_url":video["url"],"published_at":video["publishedAt"],"coverage":record["coverage"],"source_blob":bundle["source_git_blob"],"record":recommendation});
                if text_match(&item,&q) { records.push(item); }
            }
        }
    }
    let mut private_total = 0usize;
    let mut private_source = Value::Null;
    if let Some(path) = private_import {
        let private = decode(&fs::read_to_string(path)?)?;
        validate_private_catalog(&private)?;
        private_source = private["source"].clone();
        let rows = array(&private,"records")?;
        private_total = rows.len();
        for row in rows {
            let item = json!({"kind":"owner-local-recommendation","visibility":"private-owner-data-do-not-publish","record":row});
            if text_match(&item,&q) { records.push(item); }
        }
    }
    Ok(json!({"catalog":"historical-recommendation-evidence","total_matches":records.len(),"creator_observations":creator_total,"creator_bundles":bundles.len(),"videos":videos,"incomplete_creator_bundles":incomplete,"private_source_rows":private_total,"private_source":private_source,"live_adapter_qualified":false,"records":records}))
}
/// Return complete exact-version observations, including all historical compatibility evidence on request.
pub fn version_observations(query: Option<&str>, include_metadata: bool) -> io::Result<Value> {
    let atlas = decode(ATLAS)?;
    let q = query.unwrap_or_default().trim().to_lowercase();
    let versions = array(&atlas,"versions")?;
    let matches: Vec<&Value> = versions.iter().filter(|v| text_match(v,&q)).collect();
    let mut result = json!({"catalog":"historical-version-observations","source":atlas["provenance"],"snapshot_at":atlas["metadata"]["evidenceSnapshotAt"],"total_observations":versions.len(),"total_matches":matches.len(),"current_release_qualified":false,"records":matches});
    if include_metadata { result["metadata"] = atlas["metadata"].clone(); }
    Ok(result)
}
pub fn repair_observations(query: Option<&str>) -> io::Result<Value> {
    let repairs = decode(REPAIRS)?;
    let q = query.unwrap_or_default().trim().to_lowercase();
    let groups = array(&repairs,"groups")?;
    let matches: Vec<&Value> = groups.iter().filter(|v| text_match(v,&q)).collect();
    Ok(json!({"catalog":"historical-repair-knowledge","total_groups":groups.len(),"total_observations":groups.iter().map(|v| v["observations"].as_array().map_or(0,Vec::len)).sum::<usize>(),"total_matches":matches.len(),"automated_repair_authorized":false,"records":matches}))
}
/// Exact historical resource-pack recommendation and conversion-lane observations.
pub fn resource_pack_observations(query: Option<&str>) -> io::Result<Value> {
    let packs = decode(RESOURCE_PACKS)?;
    let records = array(&packs, "records")?;
    let q = query.unwrap_or_default().trim().to_lowercase();
    let matches: Vec<&Value> = records.iter().filter(|v| text_match(v, &q)).collect();
    Ok(json!({"catalog":"historical-resource-pack-observations","source":packs["provenance"],"total_observations":records.len(),"total_matches":matches.len(),"current_compatibility_qualified":false,"acquisition_authorized":false,"records":matches}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn resource_pack_lanes_and_urls_are_complete() {
        let p=resource_pack_observations(None).unwrap();assert_eq!(p["total_matches"],110);
        assert!(p["records"].as_array().unwrap().iter().all(|x|x["source_url"].as_str().is_some_and(|u|u.starts_with("https://"))));
        assert!(resource_pack_observations(Some("Excalibur")).unwrap()["total_matches"].as_u64().unwrap()>1);
        assert_eq!(resource_pack_observations(Some("unmatched-xyz-999")).unwrap()["total_matches"],0);
    }
    #[test] fn every_public_observation_is_queryable() {
        let all=catalog_items(None,None).unwrap();
        assert_eq!(all["creator_bundles"],4);assert_eq!(all["videos"],11);assert_eq!(all["creator_observations"],93);assert_eq!(all["total_matches"],93);
        assert_eq!(catalog_items(Some("no-such-mod-xy123"),None).unwrap()["total_matches"],0);
        let v=version_observations(None,true).unwrap();assert_eq!(v["total_matches"],907);assert!(v["metadata"]["sourceEvidence"].is_array());
        let r=repair_observations(None).unwrap();assert_eq!(r["total_groups"],10);assert_eq!(r["total_observations"],15);
    }
    #[test] fn explicit_private_import_retains_rows_and_rejects_duplicate_coordinates() {
        let mut v=json!({"schema_version":1,"kind":"minecraft-recommendations","visibility":"private-owner-data-do-not-publish","source":{"expected_records":2,"workbook_sha256":"a".repeat(64)},"records":[{"id":"a","source_row":2,"fields":{"Project":"Example Alpha"}},{"id":"b","source_row":3,"fields":{"Project":"Example Beta"}}]});
        let f=tempfile::NamedTempFile::new().unwrap();fs::write(f.path(),v.to_string()).unwrap();
        let result=catalog_items(Some("Example Beta"),Some(f.path())).unwrap();assert_eq!(result["private_source_rows"],2);assert_eq!(result["total_matches"],1);assert_eq!(result["records"][0]["record"]["source_row"],3);
        v["records"][1]["source_row"]=json!(2);assert!(validate_private_catalog(&v).is_err());
    }
}
