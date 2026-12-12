//! Regression checks for the authoritative source plan and its offline projections.
//! These checks never open a browser, change documentation or mark product tests complete.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

fn document(path: &str) -> Value {
    serde_json::from_str(&read(path)).unwrap()
}

fn registry_in(page: &str) -> Value {
    let page = read(page);
    let (_, raw) = page
        .split_once(r#"<script id="registry" type="application/json">"#)
        .unwrap();
    serde_json::from_str(raw.split_once("</script>").unwrap().0).unwrap()
}

#[test]
fn master_index_plan_and_acceptance_agree() {
    let master = read("spec/MASTER-SPEC.md");
    let index = document("spec/EXECUTION-INDEX.json");
    let plan = document("spec/EXECUTION-PLAN.json");
    let digest = format!("{:x}", Sha256::digest(master.as_bytes()));
    assert_eq!(index["master_sha256"], digest);
    assert_eq!(plan["master_sha256"], digest);
    let reqs = index["requirements"].as_object().unwrap();
    let tasks = index["checks"].as_object().unwrap();
    let work = plan["requirements"].as_object().unwrap();
    assert!(reqs.len() >= 167 && tasks.len() >= 417);
    assert_eq!(work.len(), reqs.len());

    let mut projection = String::from(
        "# Acceptance checklist\n\nGenerated from MASTER-SPEC.md. This is not a test result.\n",
    );
    let mut active = "";
    let mut checked_ids = HashSet::new();
    let mut sections = HashSet::new();
    let mut occurrences = HashMap::<String, usize>::new();
    let mut fence = None;
    for (line_number, line) in master.lines().enumerate() {
        let stripped = line.trim_start();
        if stripped.starts_with("```") || stripped.starts_with("~~~") {
            let marker = stripped.as_bytes()[0];
            match fence {
                Some(open) if open == marker => fence = None,
                None => fence = Some(marker),
                _ => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        if line.starts_with("### R-") {
            let (id, title) = line[4..].split_once(' ').unwrap();
            assert!(sections.insert(id), "repeated {id}");
            assert_eq!(reqs[id]["title"], title);
            assert_eq!(reqs[id]["line"], line_number + 1);
            assert_eq!(work[id]["title"], title);
            assert_eq!(reqs[id]["checks"], work[id]["covered_checks"]);
            assert!(!reqs[id]["checks"].as_array().unwrap().is_empty());
            active = id;
            projection.push_str(&format!("\n## {id} {title}\n"));
            continue;
        }
        if active.is_empty() || !matches!(stripped.as_bytes().first(), Some(b'-' | b'+' | b'*')) {
            continue;
        }
        let Some(body) = stripped[1..].strip_prefix(" [") else {
            continue;
        };
        let Some((mark, text)) = body.split_once("] ") else {
            continue;
        };
        if !matches!(mark, " " | "x" | "X") {
            continue;
        }
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        let stem = format!("{active}-C-{}", &digest[..16]);
        let repeat = occurrences.entry(stem.clone()).or_default();
        *repeat += 1;
        let id = format!("{stem}-{repeat}");
        let task = &tasks[&id];
        assert_eq!(task["line"], line_number + 1);
        assert_eq!(task["text"], text);
        assert_eq!(task["requirement"], active);
        assert!(
            reqs[active]["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x == &id)
        );
        assert!(checked_ids.insert(id));
        projection.push_str(&format!("- [ ] {text}\n"));
    }
    assert_eq!(sections.len(), reqs.len());
    assert_eq!(checked_ids.len(), tasks.len());
    assert_eq!(read("spec/ACCEPTANCE.md"), projection);

    let observed = plan["check_observations"].as_object().unwrap();
    for (id, finding) in observed {
        assert!(checked_ids.contains(id), "unrecognized check {id}");
        assert!(
            plan["status_guide"]
                .get(finding["status"].as_str().unwrap())
                .is_some()
        );
        assert!(!finding["finding"].as_str().unwrap().trim().is_empty());
        let file = finding["path"].as_str().unwrap();
        assert!(
            Path::new(file)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        );
        assert!(root().join(file).is_file(), "missing evidence path {file}");
    }
    for delivery in reqs["R-0167"]["checks"].as_array().unwrap() {
        assert!(observed.contains_key(delivery.as_str().unwrap()));
    }
}

#[test]
fn plan_paths_and_dependency_order_are_explicit() {
    let plan = document("spec/EXECUTION-PLAN.json");
    let rows = plan["requirements"].as_object().unwrap();
    let mut pending = HashMap::new();
    for (id, item) in rows {
        for field in [
            "origin",
            "implementation_plan",
            "verification_plan",
            "status",
        ] {
            assert!(
                item[field].as_str().is_some_and(|v| !v.trim().is_empty()),
                "{id} missing {field}"
            );
        }
        assert!(
            plan["status_guide"]
                .get(item["status"].as_str().unwrap())
                .is_some()
        );
        let phase = item["phase"].as_u64().unwrap();
        assert!(plan["phases"].get(phase.to_string()).is_some());
        assert!(
            plan["release_order"]
                .get(item["release"].to_string())
                .is_some()
        );
        let paths = item["source_paths"].as_array().unwrap();
        assert!(!paths.is_empty());
        for path in paths {
            let path = path.as_str().unwrap();
            assert!(
                Path::new(path)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
            );
            let proposed = item["planned_paths"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == path));
            assert!(
                proposed || root().join(path).is_file(),
                "{id} stale path {path}"
            );
        }
        let dependencies = item["dependencies"].as_array().unwrap();
        let mut predecessors = HashSet::new();
        for dep in dependencies {
            let dep = dep.as_str().unwrap();
            assert!(
                predecessors.insert(dep),
                "duplicate dependency {id} -> {dep}"
            );
            assert!(
                rows[dep]["phase"].as_u64().unwrap() <= phase,
                "{id} depends on later phase {dep}"
            );
        }
        pending.insert(id.as_str(), predecessors);
    }
    while !pending.is_empty() {
        let ready: HashSet<_> = pending
            .iter()
            .filter_map(|(id, deps)| deps.is_empty().then_some(*id))
            .collect();
        assert!(!ready.is_empty(), "cyclic dependencies {pending:?}");
        pending.retain(|id, deps| {
            deps.retain(|d| !ready.contains(d));
            !ready.contains(id)
        });
    }
}

#[test]
fn offline_research_pages_reflect_the_canonical_sources() {
    let tools = document("spec/tool-registry.json");
    let tool_lab = registry_in("docs/tool-lab.html");
    assert!(tools == tool_lab, "Tool Lab embeds a stale registry");
    let mut identities = HashSet::new();
    let mut pins = HashSet::new();
    for row in tools.as_array().unwrap() {
        assert!(identities.insert(row["id"].as_str().unwrap()));
        if let Some(rev) = row["upstream"]["revision"].as_str() {
            let source = row["upstream"]["repository"].as_str().unwrap();
            assert!(pins.insert(source));
            assert!(rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(
                row["upstream"]["source_url"],
                format!("{source}/tree/{rev}")
            );
        }
    }
    assert!(identities.len() >= 638 && pins.len() >= 123);

    let directory = document("spec/asset-source-registry.json");
    let discovery = registry_in("docs/asset-discovery.html");
    let general: Vec<_> = directory["providers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["audience"] != "mature")
        .collect();
    assert!(
        json!(general) == discovery["providers"],
        "default discovery source set is stale"
    );
    assert!(discovery.get("unresolved_bookmarks").is_none());
    for page in [
        "docs/asset-discovery.html",
        "docs/tool-lab.html",
        "docs/account-sources.md",
        "docs/wiki/Asset-Discovery.md",
    ] {
        let visible = read(page).to_lowercase();
        for entry in directory["providers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["audience"] == "mature")
        {
            for key in ["id", "name", "url", "account_url", "terms_reference"] {
                let needle = entry[key].as_str().unwrap().to_lowercase();
                assert!(!visible.contains(&needle), "restricted metadata in {page}");
            }
        }
    }
    let index = &directory["upstream_index"];
    let publisher = document(index["metadata_release"]["fixture"].as_str().unwrap());
    let upstream: HashMap<_, _> = publisher["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| (record["path"].as_str().unwrap(), record))
        .collect();
    let records = discovery["upstream_index"]["record_inventory"]
        .as_array()
        .unwrap();
    assert_eq!(upstream.len(), records.len());
    for entry in records {
        let source = upstream[entry["record_path"].as_str().unwrap()];
        assert_eq!(source["id"], entry["slug"]);
        for field in [
            "name",
            "url",
            "license",
            "publisher",
            "status",
            "formats",
            "tags",
            "commercial",
        ] {
            assert_eq!(source[field], entry["metadata"][field]);
        }
    }
}

#[test]
fn public_account_evidence_covers_distinct_destinations_and_aliases() {
    let routes = document("spec/account-routes.json");
    let public: HashMap<_, _> = routes["sites"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["private"] == false)
        .map(|r| (r["id"].as_str().unwrap(), r))
        .collect();
    let guide = read("docs/account-sources.md");
    let data = guide
        .split_once("```json\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    let evidence: Value = serde_json::from_str(data).unwrap();
    let rows: HashSet<_> = public.values().map(|r| (&r["home"], &r["login"])).collect();
    assert_eq!(evidence["public_rows"], rows.len());
    let mut accounts = HashSet::new();
    let mut destinations = HashSet::new();
    for group in evidence["observed_entry"].as_object().unwrap().values() {
        for id in group.as_array().unwrap() {
            let id = id.as_str().unwrap();
            assert!(accounts.insert(id));
            assert!(destinations.insert(public[id]["login"].as_str().unwrap()));
        }
    }
    let primary = accounts.clone();
    for (id, aliases) in evidence["shared_login"].as_object().unwrap() {
        assert!(primary.contains(id.as_str()));
        for alias in aliases.as_array().unwrap() {
            let alias = alias.as_str().unwrap();
            assert!(accounts.insert(alias));
            assert_eq!(public[id.as_str()]["login"], public[alias]["login"]);
        }
    }
    assert_eq!(
        accounts,
        public
            .iter()
            .filter_map(|(&id, r)| r["login"].is_string().then_some(id))
            .collect()
    );
    assert_eq!(evidence["public_login_destinations"], destinations.len());
    let observed = evidence["observed_library_entry"].as_array().unwrap();
    let libraries: HashSet<_> = observed
        .iter()
        .map(|id| public[id.as_str().unwrap()]["library"].as_str().unwrap())
        .collect();
    assert_eq!(observed.len(), libraries.len());
    assert_eq!(
        libraries,
        public
            .values()
            .filter_map(|r| r["library"].as_str())
            .collect()
    );
    assert_eq!(evidence["public_library_destinations"], libraries.len());
}
