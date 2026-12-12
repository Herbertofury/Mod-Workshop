//! Project operations accept asset IDs and simple child names only.
use super::*;
use crate::projects as sdk;

#[derive(Deserialize)]
#[serde(
    tag = "op",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Request {
    ProjectUsage {
        id: String,
    },
    ProjectReview {
        project: String,
        ids: Vec<String>,
    },
    ProjectCredits {
        ids: Vec<String>,
    },
    ProjectCheck {
        project: String,
        fingerprint: Option<String>,
    },
    Export {
        project: String,
        ids: Vec<String>,
        fingerprint: Option<String>,
    },
    Reference {
        project: String,
        ids: Vec<String>,
        fingerprint: Option<String>,
    },
}
pub(super) fn call(lib: &Library, scope: &Scope, op: &str, args: Value) -> Result<Value> {
    if !args.is_object() {
        return Err("Expected an argument object".into());
    }
    let request: Request = serde_json::from_value(json!({"op":op,"args":args}))
        .map_err(|_| "Invalid project arguments. See mw library schema")?;
    match request {
        Request::ProjectUsage { id } => Ok(json!(sdk::usage(lib, &id, scope.projects.as_deref())?)),
        Request::ProjectReview { project, ids } => Ok(json!(sdk::review(lib, &project, &ids)?)),
        Request::ProjectCredits { ids } => Ok(json!(sdk::credits(lib, &ids)?)),
        Request::ProjectCheck {
            project,
            fingerprint,
        } => {
            let root = scope
                .projects
                .as_deref()
                .ok_or("Project read scope required")?;
            let directory = sdk::scoped(root, &project)?;
            let report = sdk::check(Some(lib), &directory, fingerprint.as_deref())?;
            if report.project != project {
                return Err("Project and directory names differ".into());
            }
            Ok(json!(report))
        }
        Request::Export {
            project,
            ids,
            fingerprint,
        }
        | Request::Reference {
            project,
            ids,
            fingerprint,
        } => {
            let root = scope.export.as_deref().ok_or("Export scope required")?;
            let directory = sdk::scoped(root, &project)?;
            Ok(json!(sdk::publish(
                lib,
                &ids,
                &directory,
                &project,
                op == "reference",
                fingerprint.as_deref()
            )?))
        }
    }
}
