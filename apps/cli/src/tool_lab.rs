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
    let latest = rows.iter().filter_map(|r| r["observed_on"].as_str()).max();
    let measured = rows.iter().filter(|r| r["component_evidence"].is_object()).count();
    let summary = json!({"mode":"offline_tool_research","as_of":latest,"source_records":rows.len(),"source_confirmed":confirmed,"unresolved":rows.len()-confirmed,"p0":p0,"measured_component_records":measured,"runtime_comparisons_proven":0});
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
            let status = if records.iter().any(|record| record["component_evidence"].is_object()) {
                "component_evidence_available_full_workflow_pending"
            } else {
                "planned_not_benchmarked"
            };
            Ok(json!({"directory":summary,"records":records,"comparison_status":status}))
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
        let rows: Vec<Value> = serde_json::from_str(REGISTRY).unwrap();
        // Additions must not erase the historical catalog, but exact counts grow.
        assert!(rows.len() >= 542);
        assert_eq!(s["source_records"], rows.len());
        let confirmed = rows.iter().filter(|r| r["source_status"] == "Source confirmed").count();
        assert_eq!(s["source_confirmed"], confirmed);
        assert_eq!(s["unresolved"], rows.len() - confirmed);
        assert!(s["p0"].as_u64().unwrap() >= 79);
        assert_eq!(s["as_of"].as_str(), rows.iter().filter_map(|r| r["observed_on"].as_str()).max());
        let candidate = output(ToolAction::Show { id:"TOOL-543".into() }).unwrap();
        assert_eq!(candidate["record"]["name"], "Sculta (Forma CLI)");
        assert_eq!(s["runtime_comparisons_proven"], 0);
        let a = output(ToolAction::Show { id:"TOOL-143".into() }).unwrap();
        assert_eq!(a["record"]["name"], "SkyrimModToolkit");
    }
    #[test]
    fn filters_and_comparison() {
        let a = output(ToolAction::List { query:None, game:None, category:None, evidence:None, priority:Some("P0".into()) }).unwrap();
        let expected = load().unwrap().into_iter()
            .filter(|row| row["comparison"]["priority"] == "P0")
            .collect::<Vec<_>>();
        assert_eq!(a["total"], expected.len());
        assert_eq!(a["records"], serde_json::json!(expected));
        let c = output(ToolAction::Compare { ids:vec!["TOOL-143".into(),"TOOL-144".into()] }).unwrap();
        assert_eq!(c["records"].as_array().unwrap().len(), 2);
        assert_eq!(c["comparison_status"], "planned_not_benchmarked");
        assert!(output(ToolAction::Show { id:"unknown".into() }).is_err());
    }

    #[test]
    fn measured_crates_do_not_qualify_an_application() {
        let data = output(ToolAction::Compare {
            ids: vec!["TOOL-545".into(), "TOOL-547".into(), "TOOL-548".into()],
        }).unwrap();
        assert_eq!(data["directory"]["runtime_comparisons_proven"], 0);
        assert!(data["directory"]["measured_component_records"].as_u64().unwrap() >= 3);
        assert_eq!(data["comparison_status"], "component_evidence_available_full_workflow_pending");
        for (index, name) in ["gpui", "gpui-pre", "gpui-fast"].into_iter().enumerate() {
            let proof = &data["records"][index]["component_evidence"];
            assert_eq!(proof["crate"], name);
            assert_eq!(proof["report"], "docs/native-comparison.md");
            assert_eq!(proof["process_runs"], 30);
            assert_eq!(proof["paired_rounds"], 90);
        }
    }
}
