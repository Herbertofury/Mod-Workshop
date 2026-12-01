//! Read-only view of the canonical tool research directory. No installed-tool or runtime claim.
use clap::Subcommand;
use serde_json::{json, Value};
use std::collections::HashSet;

const REGISTRY: &str = include_str!("../../../spec/tool-registry.json");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Subcommand)]
pub enum ToolAction {
    /// Report actual evidence and priority counts.
    Status,
    /// Search the complete source directory; every match is returned.
    List {
        #[arg(long)] query: Option<String>,
        #[arg(long)] game: Option<String>,
        #[arg(long)] category: Option<String>,
        #[arg(long)] evidence: Option<String>,
        #[arg(long)] priority: Option<String>,
    },
    /// Read a source, provenance and the exact required comparison.
    Show { id: String },
    /// Compare selected references without claiming measured superiority.
    Compare { #[arg(required = true, num_args = 1..)] ids: Vec<String> },
}
fn load() -> Result<Vec<Value>> {
    let rows: Vec<Value> = serde_json::from_str(REGISTRY)?;
    let mut ids = HashSet::new();
    for r in &rows {
        let id = r["id"].as_str().filter(|s| !s.is_empty()).ok_or("missing tool ID")?;
        if !ids.insert(id) { return Err("duplicate tool ID".into()); }
        if r["name"].as_str().filter(|s| !s.is_empty()).is_none()
            || !matches!(r["comparison"]["priority"].as_str(), Some("P0" | "P1" | "P2"))
            || r["comparison"]["proof"].as_str().filter(|s| !s.is_empty()).is_none() {
            return Err("invalid tool record".into());
        }
    }
    Ok(rows)
}
fn matches(v: &Value, filter: Option<&str>) -> bool {
    filter.is_none_or(|s| v.as_str().is_some_and(|a| a.eq_ignore_ascii_case(s)))
}
fn output(action: ToolAction) -> Result<Value> {
    let rows = load()?;
    let confirmed = rows.iter().filter(|r| r["source_status"] == "Source confirmed").count();
    let p0 = rows.iter().filter(|r| r["comparison"]["priority"] == "P0").count();
    let summary = json!({"mode":"offline_tool_research","as_of":"2026-11-30","source_records":rows.len(),"source_confirmed":confirmed,"unresolved":rows.len()-confirmed,"p0":p0,"runtime_comparisons_proven":0});
    let lookup = |id: &str| -> Result<&Value> {
        rows.iter().find(|r| r["id"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(id))).ok_or_else(|| format!("unknown tool ID: {id}").into())
    };
    match action {
        ToolAction::Status => Ok(summary),
        ToolAction::List { query, game, category, evidence, priority } => {
            let query = query.map(|q| q.to_lowercase());
            let matches_rows: Vec<&Value> = rows.iter().filter(|r|
                query.as_ref().is_none_or(|q| r.to_string().to_lowercase().contains(q)) &&
                matches(&r["game"], game.as_deref()) && matches(&r["category"], category.as_deref()) &&
                matches(&r["source_status"], evidence.as_deref()) &&
                matches(&r["comparison"]["priority"], priority.as_deref())
            ).collect();
            Ok(json!({"directory":summary,"complete":true,"total":matches_rows.len(),"records":matches_rows}))
        }
        ToolAction::Show { id } => Ok(json!({"directory":summary,"record":lookup(&id)?})),
        ToolAction::Compare { ids } => {
            let records: Vec<&Value> = ids.iter().map(|id| lookup(id)).collect::<Result<_>>()?;
            Ok(json!({"directory":summary,"records":records,"comparison_status":"planned_not_benchmarked"}))
        }
    }
}
pub fn run(action: ToolAction) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&output(action)?)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_catalog_and_owner_reference() {
        let s = output(ToolAction::Status).unwrap();
        assert_eq!(s["source_records"], 245);
        assert_eq!(s["source_confirmed"], 125);
        assert_eq!(s["unresolved"], 120);
        assert_eq!(s["p0"], 57);
        assert_eq!(s["runtime_comparisons_proven"], 0);
        let a = output(ToolAction::Show { id:"TOOL-143".into() }).unwrap();
        assert_eq!(a["record"]["name"], "SkyrimModToolkit");
    }
    #[test]
    fn filters_and_comparison() {
        let a = output(ToolAction::List { query:None, game:None, category:None, evidence:None, priority:Some("P0".into()) }).unwrap();
        assert_eq!(a["total"], 57);
        let c = output(ToolAction::Compare { ids:vec!["TOOL-143".into(),"TOOL-144".into()] }).unwrap();
        assert_eq!(c["records"].as_array().unwrap().len(), 2);
        assert!(output(ToolAction::Show { id:"unknown".into() }).is_err());
    }
}
