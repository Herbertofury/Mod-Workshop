//! Only offline operations are callable here. Model, account and path options
//! are deliberately absent even when metadata and bookmark edits are enabled.
use super::*;
use crate::intelligence::{self, Find, Options};

fn default_limit() -> usize {
    24
}
fn page(offset: usize, limit: usize) -> Result<usize> {
    if !(1..=200).contains(&limit) {
        return Err("Use 1 to 200 records per page and follow next_offset".into());
    }
    offset
        .checked_add(limit)
        .ok_or_else(|| "Invalid page offset".into())
}

#[derive(Deserialize)]
#[serde(
    tag = "op",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Request {
    SemanticSearch {
        query: String,
        #[serde(default)]
        filter: String,
        #[serde(default)]
        offset: usize,
        #[serde(default = "default_limit")]
        limit: usize,
    },
    RelatedAssets {
        id: String,
        #[serde(default)]
        filter: String,
        #[serde(default)]
        offset: usize,
        #[serde(default = "default_limit")]
        limit: usize,
    },
    SuggestMetadata {
        id: String,
    },
    ApplyMetadata {
        id: String,
        fingerprint: String,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        description: bool,
    },
    SavedList {
        #[serde(default)]
        query: String,
        #[serde(default)]
        offset: usize,
        #[serde(default = "default_limit")]
        limit: usize,
    },
    Save {
        url: String,
    },
    Unsave {
        id: String,
    },
}
pub(super) fn call(lib: &Library, scope: &Scope, op: &str, args: Value) -> Result<Value> {
    if !args.is_object() {
        return Err("Expected an argument object".into());
    }
    let request: Request = serde_json::from_value(json!({"op":op,"args":args}))
        .map_err(|_| "Invalid arguments. See mw library schema")?;
    let ranked = |input: Find<'_>, filter: &str, offset: usize, limit: usize| {
        page(offset, limit)?;
        let mut page = intelligence::find(
            lib,
            input,
            Options {
                offset,
                limit,
                filter,
                model: None,
            },
        )?;
        page.hits = page
            .hits
            .into_iter()
            .map(|mut hit| {
                hit.asset = crate::projects::for_agent(hit.asset);
                hit
            })
            .collect();
        serde_json::to_value(page).map_err(msg)
    };
    match request {
        Request::SemanticSearch {
            query,
            filter,
            offset,
            limit,
        } => ranked(Find::Query(&query), &filter, offset, limit),
        Request::RelatedAssets {
            id,
            filter,
            offset,
            limit,
        } => ranked(Find::Similar(&id), &filter, offset, limit),
        Request::SuggestMetadata { id } => Ok(json!(intelligence::suggest(lib, &id)?)),
        Request::ApplyMetadata {
            id,
            fingerprint,
            tags,
            description,
        } if scope.edit => {
            let p = intelligence::suggest(lib, &id)?;
            if p.fingerprint != fingerprint {
                return Err("Review the current suggestions before applying changes".into());
            }
            let updated = intelligence::apply_review(lib, &p, &tags, description)?;
            Ok(
                json!({"id":updated.id,"revision":updated.revision,"sha256":updated.sha256,
               "accepted_tags":tags,"description_saved":description,"reviewed":p.fingerprint}),
            )
        }
        Request::SavedList {
            query,
            offset,
            limit,
        } if scope.saved => {
            let end = page(offset, limit)?;
            let q = query.trim().to_lowercase();
            let all = bookmarks::list(lib.root())?
                .into_iter()
                .filter(|e| {
                    q.is_empty()
                        || e.title.to_lowercase().contains(&q)
                        || e.url.to_lowercase().contains(&q)
                        || e.id.contains(&q)
                })
                .collect::<Vec<_>>();
            let total = all.len();
            Ok(
                json!({"total":total,"offset":offset,"next_offset":(end<total).then_some(end),"entries":all.into_iter().skip(offset).take(limit).collect::<Vec<_>>()}),
            )
        }
        Request::Save { url } if scope.saved && scope.edit => {
            Ok(json!({"saved":true,"entry":bookmarks::save(lib.root(),&url)?}))
        }
        Request::Unsave { id } if scope.saved && scope.edit => {
            bookmarks::unsave(lib.root(), &id)?;
            Ok(json!({"saved":false,"id":id}))
        }
        _ => Err(format!("{op} outside granted scope")),
    }
}
