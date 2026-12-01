//! Offline public research directory, not a live marketplace or acquisition adapter.
use clap::Subcommand;
use serde_json::{Value,json};
use std::collections::HashSet;

const REGISTRY: &str = include_str!("../../../spec/asset-source-registry.json");
type Result<T> = std::result::Result<T,Box<dyn std::error::Error>>;

#[derive(Subcommand)]
pub enum CatalogAction {
    /// Search historical creator recommendations and an explicitly supplied private catalog.
    Items { #[arg(long)] query:Option<String>, #[arg(long="import")] import_file:Option<std::path::PathBuf> },
    /// Search historical version observations (not current release qualification).
    Versions { #[arg(long)] query:Option<String>, #[arg(long)] metadata:bool },
    /// Search historical resource-pack recommendations and compatibility lanes.
    Packs { #[arg(long)] query:Option<String> },
    /// Search historical repair observations; never executes repairs.
    Repairs { #[arg(long)] query:Option<String> },
    /// Report actual research coverage; no live marketplace claims.
    Status,
    /// List and filter every named source record, with evidence and source URL.
    Sources {
        #[arg(long)] query: Option<String>,
        #[arg(long)] category: Option<String>,
        #[arg(long)] cost: Option<String>,
        #[arg(long)] status: Option<String>,
        #[arg(long)] game: Option<String>,
        #[arg(long)] kind: Option<String>,
    },
    /// List every pinned upstream catalog record (metadata import pending).
    Leads {
        #[arg(long)] query: Option<String>,
        #[arg(long)] category: Option<String>,
    },
}
fn load() -> Result<Value> {
    let value: Value=serde_json::from_str(REGISTRY)?;
    if value["schema_version"]!=1 {return Err("unsupported registry schema".into())}
    for group in [&value["providers"],&value["upstream_index"]["record_inventory"]] {
        let records=group.as_array().ok_or("invalid registry inventory")?;
        let mut ids=HashSet::new();
        for record in records {
            let id=record["id"].as_str().filter(|s|!s.is_empty()).ok_or("invalid registry ID")?;
            if !ids.insert(id){return Err("duplicate registry ID".into())}
            let url=record["url"].as_str().or_else(||record["record_url"].as_str()).ok_or("missing source URL")?;
            if !url.starts_with("https://") && !url.starts_with("http://"){return Err("unsupported source URL".into())}
        }
    }
    Ok(value)
}
fn field_match(v:&Value,k:&str,filter:Option<&str>)->bool {
    filter.is_none_or(|f|v[k].as_str().is_some_and(|s|s.eq_ignore_ascii_case(f)))
}
fn array_match(v:&Value,k:&str,filter:Option<&str>)->bool {
    filter.is_none_or(|f|v[k].as_array().is_some_and(|a|a.iter().any(|x|x.as_str().is_some_and(|s|s.eq_ignore_ascii_case(f)))))
}
fn query_match(v:&Value,q:Option<&str>)->bool {
    q.is_none_or(|s|v.to_string().to_lowercase().contains(&s.to_lowercase()))
}
fn output(action:CatalogAction)->Result<Value> {
    use workshop_core::knowledge;
    let r=load()?;
    let providers=r["providers"].as_array().ok_or("invalid providers")?;
    let upstream=r["upstream_index"]["record_inventory"].as_array().ok_or("invalid upstream inventory")?;
    let documented=providers.iter().filter(|x|x["evidence_status"]!="lead").count();
    let base=json!({"mode":"offline_source_research_directory","live_adapters":0,"as_of":r["as_of"],"provider_total":providers.len(),"documented_sources":documented,"upstream_record_total":upstream.len(),"upstream_metadata_imported":false});
    match action {
        CatalogAction::Items{query,import_file} => Ok(knowledge::catalog_items(query.as_deref(),import_file.as_deref())?),
        CatalogAction::Versions{query,metadata} => Ok(knowledge::version_observations(query.as_deref(),metadata)?),
        CatalogAction::Repairs{query} => Ok(knowledge::repair_observations(query.as_deref())?),
        CatalogAction::Packs{query} => Ok(knowledge::resource_pack_observations(query.as_deref())?),
        CatalogAction::Status => Ok(base),
        CatalogAction::Sources{query,category,cost,status,game,kind}=>{
            let rows:Vec<&Value>=providers.iter().filter(|v|query_match(v,query.as_deref())&&field_match(v,"category",category.as_deref())&&field_match(v,"cost_model_hint",cost.as_deref())&&field_match(v,"evidence_status",status.as_deref())&&array_match(v,"game_scopes",game.as_deref())&&array_match(v,"asset_kinds",kind.as_deref())).collect();
            Ok(json!({"directory":base,"total":rows.len(),"complete":true,"records":rows}))
        },
        CatalogAction::Leads{query,category}=>{
            let rows:Vec<&Value>=upstream.iter().filter(|v|query_match(v,query.as_deref())&&field_match(v,"category",category.as_deref())).collect();
            Ok(json!({"directory":base,"total":rows.len(),"complete":true,"upstream_commit":r["upstream_index"]["commit"],"records":rows}))
        },
    }
}
pub fn run(action:CatalogAction)->Result<()> {
    println!("{}",serde_json::to_string_pretty(&output(action)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_directory_and_evidence() {
        let a=output(CatalogAction::Status).unwrap();
        assert_eq!(a["provider_total"],265);
        assert_eq!(a["documented_sources"],72);
        assert_eq!(a["upstream_record_total"],463);
        assert_eq!(a["live_adapters"],0);
        let all=output(CatalogAction::Sources{query:None,category:None,cost:None,status:None,game:None,kind:None}).unwrap();
        assert_eq!(all["records"].as_array().unwrap().len(),265);
        assert!(all["records"].as_array().unwrap().iter().all(|r|r["adapter_status"]=="unimplemented"));
        let leads=output(CatalogAction::Leads{query:None,category:None}).unwrap();
        assert_eq!(leads["records"].as_array().unwrap().len(),463);
    }
    #[test]
    fn block_game_facets_preserve_all_matching_sources() {
        let a=output(CatalogAction::Sources{query:None,category:None,cost:None,status:None,game:Some("minecraft-java".into()),kind:None}).unwrap();
        assert_eq!(a["total"],40);
        let b=output(CatalogAction::Sources{query:None,category:None,cost:None,status:None,game:Some("hytale".into()),kind:None}).unwrap();
        assert_eq!(b["total"],16);
        let c=output(CatalogAction::Sources{query:None,category:None,cost:None,status:None,game:Some("minecraft-bedrock".into()),kind:None}).unwrap();
        assert_eq!(c["total"],15);
    }
    #[test]
    fn filters_and_empty_result() {
        let a=output(CatalogAction::Sources{query:Some("Poly Haven".into()),category:None,cost:Some("free".into()),status:None,game:None,kind:None}).unwrap();
        assert!(a["records"].as_array().unwrap().iter().any(|r|r["id"]=="poly-haven"));
        let a=output(CatalogAction::Leads{query:Some("nonexistent-8dd393a".into()),category:None}).unwrap();
        assert_eq!(a["total"],0);
    }
}
