//! Search the public provider directory and a pinned metadata feed without contacting any host.
//! Executable adapter identities come from the same discovery implementation as the library.
use clap::{Args, Subcommand, ValueEnum};
use mw_sdk::online;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

const REGISTRY: &str = include_str!("../../../spec/asset-source-registry.json");
const FEED: &[u8] = include_bytes!("../../../spec/fixtures/fgda-v2026.12.01.json");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Subcommand)]
pub enum CatalogAction {
    /// Search historical creator recommendations and an explicitly supplied private catalog.
    Items {
        #[arg(long)]
        query: Option<String>,
        #[arg(long = "import")]
        import_file: Option<std::path::PathBuf>,
    },
    /// Search historical version observations.
    Versions {
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        metadata: bool,
    },
    /// Search historical resource-pack recommendations and compatibility lanes.
    Packs {
        #[arg(long)]
        query: Option<String>,
    },
    /// Read historical observations without executing repairs.
    Repairs {
        #[arg(long)]
        query: Option<String>,
    },
    /// Report directory coverage, metadata provenance and compiled discovery adapters.
    Status,
    /// Filter named providers, with primary references and individual capability evidence.
    Sources(SourceFilters),
    /// Search publisher metadata. A catalog entry grants no rights to the referenced asset.
    Leads(LeadFilters),
}

#[derive(Clone, Copy, Default, ValueEnum)]
pub enum Audience {
    #[default]
    General,
    Mature,
    All,
}

#[derive(Args, Default)]
pub struct SourceFilters {
    #[arg(long)]
    query: Option<String>,
    #[arg(long)]
    category: Option<String>,
    #[arg(long)]
    cost: Option<String>,
    #[arg(long)]
    status: Option<String>,
    #[arg(long)]
    game: Option<String>,
    #[arg(long)]
    kind: Option<String>,
    /// Require a compiled adapter that supports this operation.
    #[arg(long)]
    operation: Option<String>,
    /// Restricted sources are available only by explicit request.
    #[arg(long, value_enum, default_value_t = Audience::General)]
    audience: Audience,
}

#[derive(Args, Default)]
pub struct LeadFilters {
    #[arg(long)]
    query: Option<String>,
    #[arg(long)]
    category: Option<String>,
    /// Match the license label or SPDX identifier supplied by the index.
    #[arg(long)]
    license: Option<String>,
    #[arg(long)]
    publisher: Option<String>,
    #[arg(long)]
    format: Option<String>,
    #[arg(long, value_parser = ["active", "deprecated", "needs-review", "per-item"])]
    status: Option<String>,
    /// Preserve ambiguous publisher judgments instead of treating them as permission.
    #[arg(long, value_parser = ["true", "false", "varies", "unknown"])]
    commercial: Option<String>,
}

fn required<'a>(record: &'a Value, key: &str) -> Result<&'a str> {
    record[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("invalid catalog field {key}").into())
}

fn check_url(record: &Value, key: &str) -> Result<()> {
    let url = required(record, key)?;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("unsupported source URL".into());
    }
    Ok(())
}

fn check_audience(provider: &Value) -> Result<()> {
    let site = mw_sdk::lab::SITES.iter().find(|s| provider["id"] == s.id);
    let site = match (site, provider.get("audience"), provider.get("account_url")) {
        (None, None, None) => return Ok(()),
        (None, Some(value), None) if value == "general" => return Ok(()),
        (Some(site), Some(value), Some(_)) if value == "mature" => site,
        _ => return Err("inconsistent source audience".into()),
    };
    let expected = site.login();
    if required(provider, "url")? != site.home()
        || required(provider, "name")? != site.name
        || provider["account_url"] != expected
        || provider["evidence_url"] != expected
        || provider["observation_kind"] != "public_sign_in_route_only"
        || provider["adapter_status"] != "unimplemented"
        || provider["purchase_support"] != "unsupported"
        || provider["download_support"] != "unsupported"
        || provider["operations"]
            .as_array()
            .is_none_or(|v| !v.is_empty())
        || provider.get("adapter_id").is_some()
    {
        return Err("invalid restricted directory metadata".into());
    }
    Ok(())
}

fn load(feed: &[u8]) -> Result<Value> {
    let mut directory: Value = serde_json::from_str(REGISTRY)?;
    if directory["schema_version"] != 1 {
        return Err("unsupported registry schema".into());
    }
    let mut ids = HashSet::new();
    for provider in directory["providers"]
        .as_array()
        .ok_or("missing providers")?
    {
        let id = required(provider, "id")?;
        if !ids.insert(id) {
            return Err("duplicate provider identity".into());
        }
        check_url(provider, "url")?;
        check_audience(provider)?;
        if provider["adapter_status"] == "public_files" {
            let compiled = online::source_id(id)?;
            if provider["adapter_id"] != compiled || provider["audience"] == "mature" {
                return Err(format!("inconsistent adapter {id}").into());
            }
        }
    }

    // The publisher release and historical tree were observed on different dates.
    // Preserve both sources and reject a mismatched, missing or duplicate entry.
    let index = &mut directory["upstream_index"];
    let release = &index["metadata_release"];
    if required(release, "sha256")? != format!("{:x}", Sha256::digest(feed)) {
        return Err("upstream metadata digest mismatch".into());
    }
    let mut data: Value = serde_json::from_slice(feed)?;
    if data["version"] != release["version"] || data["stats"]["total"] != index["record_count"] {
        return Err("upstream metadata release mismatch".into());
    }
    let mut by_path = HashMap::new();
    for metadata in data["entries"]
        .as_array_mut()
        .ok_or("missing feed entries")?
        .drain(..)
    {
        check_url(&metadata, "url")?;
        let path = required(&metadata, "path")?.to_owned();
        if by_path.insert(path, metadata).is_some() {
            return Err("duplicate upstream path".into());
        }
    }
    if index["record_count"].as_u64() != Some(by_path.len() as u64) {
        return Err("incomplete upstream metadata".into());
    }
    let mut ids = HashSet::new();
    for record in index["record_inventory"]
        .as_array_mut()
        .ok_or("missing source inventory")?
    {
        check_url(record, "record_url")?;
        let id = required(record, "id")?;
        let metadata = by_path
            .remove(required(record, "record_path")?)
            .ok_or("unmatched or duplicate upstream record")?;
        if !ids.insert(id.to_owned())
            || metadata["category"] != record["category"]
            || metadata["id"] != record["slug"]
        {
            return Err(format!("inconsistent directory identity {id}").into());
        }
        record["metadata"] = metadata;
        record["status"] = json!("metadata_imported");
    }
    if !by_path.is_empty() {
        return Err("unmapped upstream metadata".into());
    }
    index["stats"] = data["stats"].take();
    Ok(directory)
}

fn field_match(record: &Value, key: &str, filter: &Option<String>) -> bool {
    filter.as_ref().is_none_or(|f| {
        record[key]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(f))
    })
}

fn array_match(record: &Value, key: &str, filter: &Option<String>) -> bool {
    filter.as_ref().is_none_or(|f| {
        record[key].as_array().is_some_and(|a| {
            a.iter()
                .any(|x| x.as_str().is_some_and(|s| s.eq_ignore_ascii_case(f)))
        })
    })
}

fn query_match(record: &Value, query: &Option<String>) -> bool {
    query.as_ref().is_none_or(|s| {
        record
            .to_string()
            .to_lowercase()
            .contains(&s.to_lowercase())
    })
}

impl SourceFilters {
    fn matches(&self, v: &Value) -> bool {
        let restricted = v["audience"] == "mature";
        let visible = match self.audience {
            Audience::General => !restricted,
            Audience::Mature => restricted,
            Audience::All => true,
        };
        visible
            && query_match(v, &self.query)
            && field_match(v, "category", &self.category)
            && field_match(v, "cost_model_hint", &self.cost)
            && field_match(v, "evidence_status", &self.status)
            && array_match(v, "game_scopes", &self.game)
            && array_match(v, "asset_kinds", &self.kind)
            && array_match(v, "operations", &self.operation)
    }
}

impl LeadFilters {
    fn matches(&self, v: &Value) -> bool {
        let m = &v["metadata"];
        let commercial = match &m["commercial"] {
            Value::Bool(true) => Some("true"),
            Value::Bool(false) => Some("false"),
            other => other.as_str(),
        };
        query_match(v, &self.query)
            && field_match(v, "category", &self.category)
            && field_match(m, "status", &self.status)
            && field_match(m, "publisher", &self.publisher)
            && array_match(m, "formats", &self.format)
            && (field_match(m, "license", &self.license)
                || field_match(m, "license_spdx", &self.license))
            && self
                .commercial
                .as_deref()
                .is_none_or(|s| commercial == Some(s))
    }
}

fn output(action: CatalogAction) -> Result<Value> {
    use workshop_core::knowledge;
    let directory = match &action {
        CatalogAction::Items { query, import_file } => {
            return Ok(knowledge::catalog_items(
                query.as_deref(),
                import_file.as_deref(),
            )?);
        }
        CatalogAction::Versions { query, metadata } => {
            return Ok(knowledge::version_observations(
                query.as_deref(),
                *metadata,
            )?);
        }
        CatalogAction::Repairs { query } => {
            return Ok(knowledge::repair_observations(query.as_deref())?);
        }
        CatalogAction::Packs { query } => {
            return Ok(knowledge::resource_pack_observations(query.as_deref())?);
        }
        _ => load(FEED)?,
    };
    let providers = directory["providers"]
        .as_array()
        .ok_or("invalid providers")?;
    let upstream = &directory["upstream_index"];
    let adapters = online::sources();
    let base = json!({
        "mode": "offline_source_research_directory",
        "as_of": directory["as_of"],
        "provider_total": providers.len(),
        "documented_sources": providers.iter().filter(|p| p["evidence_status"] != "lead").count(),
        "restricted_sources": providers.iter().filter(|p| p["audience"] == "mature").count(),
        "live_adapters": adapters.len(),
        "adapter_ids": adapters,
        "upstream_record_total": upstream["record_count"],
        "upstream_metadata_imported": true,
        "metadata_release": upstream["metadata_release"],
        "metadata_stats": upstream["stats"],
        "scope": directory["disclaimer"],
    });
    match action {
        CatalogAction::Status => Ok(base),
        CatalogAction::Sources(filters) => {
            let rows: Vec<_> = providers
                .iter()
                .filter(|row| filters.matches(row))
                .collect();
            Ok(json!({"directory": base, "total": rows.len(), "complete": true, "records": rows}))
        }
        CatalogAction::Leads(filters) => {
            let inventory = upstream["record_inventory"]
                .as_array()
                .ok_or("invalid upstream inventory")?;
            let rows: Vec<_> = inventory
                .iter()
                .filter(|row| filters.matches(row))
                .collect();
            Ok(
                json!({"directory": base, "total": rows.len(), "complete": true, "upstream_commit": upstream["commit"], "records": rows}),
            )
        }
        _ => unreachable!("historical queries handled independently"),
    }
}

pub fn run(action: CatalogAction) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&output(action)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(filters: SourceFilters) -> Value {
        output(CatalogAction::Sources(filters)).unwrap()
    }

    #[test]
    fn publisher_fixture_joins_exactly_and_detects_corruption() {
        let result = output(CatalogAction::Leads(LeadFilters::default())).unwrap();
        assert_eq!(result["total"], 463);
        assert_eq!(result["directory"]["upstream_metadata_imported"], true);
        let rows = result["records"].as_array().unwrap();
        assert!(
            rows.iter()
                .all(|r| r["metadata"]["path"] == r["record_path"])
        );
        assert!(load(&FEED[1..]).is_err());
    }

    #[test]
    fn directory_separates_documentation_from_compiled_adapters() {
        let status = output(CatalogAction::Status).unwrap();
        let registry: Value = serde_json::from_str(REGISTRY).unwrap();
        let providers = registry["providers"].as_array().unwrap();
        assert!(providers.len() >= 283);
        assert_eq!(status["provider_total"], providers.len());
        let documented = providers
            .iter()
            .filter(|p| p["evidence_status"] != "lead")
            .count();
        assert!(documented >= 90);
        assert_eq!(status["documented_sources"], documented);
        let scope = sources(SourceFilters {
            operation: Some("download".into()),
            ..Default::default()
        });
        let ids: HashSet<_> = scope["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["adapter_id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(ids, online::sources().into_iter().collect());
        assert_eq!(status["live_adapters"], ids.len());
        assert_eq!(
            sources(SourceFilters {
                operation: Some("purchase".into()),
                ..Default::default()
            })["total"],
            0
        );
    }

    #[test]
    fn restricted_rows_require_explicit_opt_in() {
        let general = sources(SourceFilters::default());
        let restricted = sources(SourceFilters {
            audience: Audience::Mature,
            ..Default::default()
        });
        let all = sources(SourceFilters {
            audience: Audience::All,
            ..Default::default()
        });
        let count = |v: &Value| v["records"].as_array().unwrap().len();
        assert_eq!(count(&restricted), mw_sdk::lab::SITES.len());
        assert_eq!(count(&general) + count(&restricted), count(&all));
        assert_eq!(all["total"], all["directory"]["provider_total"]);
        assert!(
            general["records"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["audience"] != "mature")
        );
        assert!(
            restricted["records"]
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["download_support"] == "unsupported")
        );
        let public = general.to_string().to_lowercase();
        for record in restricted["records"].as_array().unwrap() {
            check_audience(record).unwrap();
            for key in ["id", "name", "account_url", "terms_reference"] {
                let value = record[key].as_str().unwrap().to_lowercase();
                assert!(!public.contains(&value));
            }
            let mut changed = record.clone();
            changed["operations"] = json!(["download"]);
            assert!(check_audience(&changed).is_err());
            let mut changed = record.clone();
            changed["audience"] = json!("general");
            assert!(check_audience(&changed).is_err());
            changed.as_object_mut().unwrap().remove("audience");
            changed.as_object_mut().unwrap().remove("account_url");
            assert!(check_audience(&changed).is_err());
            let mut changed = record.clone();
            changed["id"] = json!("unrelated");
            assert!(check_audience(&changed).is_err());
            changed["audience"] = json!("unknown");
            assert!(check_audience(&changed).is_err());
        }
    }

    #[test]
    fn block_game_facets_preserve_all_matching_sources() {
        for (game, expected) in [
            ("minecraft-java", 40),
            ("hytale", 16),
            ("minecraft-bedrock", 15),
        ] {
            let filtered = sources(SourceFilters {
                game: Some(game.into()),
                ..Default::default()
            });
            assert_eq!(filtered["total"], expected);
        }
    }

    #[test]
    fn publisher_filters_preserve_uncertainty_and_licenses() {
        let filtered = output(CatalogAction::Leads(LeadFilters {
            query: Some("dungeon tileset".into()),
            license: Some("CC0-1.0".into()),
            format: Some("png".into()),
            status: Some("active".into()),
            commercial: Some("true".into()),
            ..Default::default()
        }))
        .unwrap();
        assert!(
            filtered["records"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["metadata"]["publisher"] == "0x72")
        );
        for (flag, expected) in [("true", 419), ("false", 5), ("varies", 21), ("unknown", 18)] {
            let result = output(CatalogAction::Leads(LeadFilters {
                commercial: Some(flag.into()),
                ..Default::default()
            }))
            .unwrap();
            assert_eq!(result["total"], expected);
        }
    }

    #[test]
    fn filters_and_empty_result() {
        let result = sources(SourceFilters {
            query: Some("Poly Haven".into()),
            cost: Some("free".into()),
            ..Default::default()
        });
        assert!(
            result["records"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == "poly-haven")
        );
        let empty = output(CatalogAction::Leads(LeadFilters {
            query: Some("nonexistent-8dd393a".into()),
            ..Default::default()
        }))
        .unwrap();
        assert_eq!(empty["total"], 0);
    }
}
