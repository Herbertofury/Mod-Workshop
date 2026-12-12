//! Local JSON-RPC service over stdio. No listening socket or background daemon.
use super::*;
use std::io::{BufRead, Read};
pub mod bookmarks;
mod projects;
mod review;
#[derive(Default, Clone)]
pub struct Scope {
    pub downloads: Vec<String>,
    /// Maximum delivered bytes per selection, including dependencies.
    pub max_bytes: Option<u64>,
    pub max_seconds: Option<u64>,
    pub edit: bool,
    /// Access only the dedicated local partition for agent public links.
    pub saved: bool,
    /// Personal collection names and saved filters, excluding embedded links.
    pub collections: bool,
    /// Separately granted readiness check only, without profile information.
    pub account_status: bool,
    pub convert: bool,
    pub import: Option<PathBuf>,
    pub export: Option<PathBuf>,
    /// Read only the selected local asset projects. This never grants writes.
    pub projects: Option<PathBuf>,
}
const SPEC: &[(&str, &str, &str)] = &[
    (
        "search",
        "Search local masters and optionally online free assets. Set online=true. Offset and limit apply per source.",
        "query online providers limit offset license format creator commercial free kind sort order",
    ),
    (
        "sorts",
        "Supported search ordering fields and default directions",
        "",
    ),
    ("sources", "List implemented public providers", ""),
    (
        "transfers",
        "Saved interrupted downloads with validated identities and provisional byte counts",
        "",
    ),
    (
        "manual_sources",
        "Directory of sites for authorized manual acquisition",
        "",
    ),
    (
        "manual_listing",
        "Recognize a public item URL without visiting it or making licensing claims",
        "url!",
    ),
    (
        "scope",
        "List active capabilities of this session without exposing private paths",
        "",
    ),
    (
        "account_status",
        "With separate account-status scope, check GitHub readiness only. Never returns profile details.",
        "",
    ),
    (
        "suggest_tags",
        "Suggest searchable tags from the receipt and technical observations without writing",
        "id!",
    ),
    (
        "semantic_search",
        "Rank local records by terms, concepts and recurring labels. No external model. Page with next_offset.",
        "query! filter offset limit",
    ),
    (
        "related_assets",
        "Find similar local records and exact master copies with ranked evidence. Page with next_offset.",
        "id! filter offset limit",
    ),
    (
        "suggest_metadata",
        "Verify one master and propose tags and a description for review without applying changes.",
        "id!",
    ),
    (
        "apply_metadata",
        "With edit scope, apply selected tags or description from a reviewed fingerprint.",
        "id! fingerprint! tags description",
    ),
    (
        "saved_list",
        "With saved scope, list only dedicated agent bookmarks. No personal or synced accounts.",
        "query offset limit",
    ),
    (
        "save",
        "With saved and edit scopes, bookmark a recognized public HTTPS listing locally.",
        "url!",
    ),
    (
        "unsave",
        "With saved and edit scopes, remove one active agent bookmark by its returned ID.",
        "id!",
    ),
    (
        "compare",
        "Compare master hashes, variants, formats, creators and licenses",
        "ids!",
    ),
    (
        "applications",
        "Installed workstation tools and whether they have a registered editor",
        "",
    ),
    ("recipes", "List conversion targets for a master", "id!"),
    (
        "convert",
        "Make a linked derivative with an installed application using a fixed recipe",
        "id! format!",
    ),
    (
        "duplicates",
        "List groups of identical bytes without discarding attribution",
        "",
    ),
    (
        "collections",
        "Count virtual collections and saved searches. Personal names and queries require collections scope.",
        "",
    ),
    (
        "save_search",
        "Persist a named library query",
        "name! query!",
    ),
    ("undo", "Undo the last metadata edit", "id!"),
    ("redo", "Redo a metadata edit", "id!"),
    ("inspect", "Show one local record with absolute path", "id!"),
    (
        "details",
        "Resolve authoritative online item and file variants",
        "source! id!",
    ),
    ("resolve", "Look up a supported public listing URL", "url!"),
    (
        "plan",
        "Check an exact free offer, its byte size, rights and existing master",
        "source! id! variant!",
    ),
    (
        "download",
        "Acquire one explicitly authorized free file into this library",
        "source! id! variant!",
    ),
    (
        "preview",
        "Build a local preview and return its path",
        "id!",
    ),
    ("similar", "Rank existing assets by tags and format", "id!"),
    ("verify", "Check original hash and metadata", "id!"),
    (
        "import",
        "Import one relative file under the import grant. Optional dependencies are relative to its parent.",
        "path! dependencies listing title creator license version game franchise",
    ),
    (
        "edit",
        "Edit personal annotations and virtual collections",
        "id! favorite rating name notes tags collections expected_revision projects fields",
    ),
    (
        "project_review",
        "Verify selected masters, declared dependencies and redistribution before writing. Returns reference and package fingerprints.",
        "ids! project!",
    ),
    (
        "project_credits",
        "Generate CREDITS.txt in memory for selected verified masters",
        "ids!",
    ),
    (
        "project_usage",
        "Count recorded projects. With project read scope, list only independently verified matches.",
        "id!",
    ),
    (
        "project_check",
        "Check a scoped project against its files, credits, library and optional reviewed fingerprint",
        "project! fingerprint",
    ),
    (
        "reference",
        "Create a private project manifest without copying masters",
        "ids! project! fingerprint",
    ),
    (
        "export",
        "Export selected, licensed assets and credits to a new project folder",
        "ids! project! fingerprint",
    ),
    ("rebuild", "Rebuild local index from portable manifests", ""),
];
fn schema((name, desc, fields): &(&str, &str, &str)) -> Value {
    let mut properties = json!({});
    let mut required = vec![];
    for key in fields.split_whitespace() {
        let k = key.trim_end_matches('!');
        if k != key {
            required.push(k)
        }
        properties[k] = match k {
            "commercial" | "free" | "online" | "favorite" | "description" => {
                json!({"type":"boolean"})
            }
            "limit" if matches!(*name, "semantic_search" | "related_assets" | "saved_list") => {
                json!({"type":"integer","minimum":1,"maximum":200,"default":24})
            }
            "fingerprint" => json!({"type":"string","pattern":"^[a-f0-9]{64}$"}),
            "fields" => json!({"type":"object","additionalProperties":{"type":"string"}}),
            "dependencies" => {
                json!({"type":"array","maxItems":16383,"uniqueItems":true,"items":{"type":"string","minLength":1,"maxLength":2048}})
            }
            "expected_revision" | "rating" | "limit" | "offset" => {
                json!({"type":"integer","minimum":0})
            }
            "ids"
                if matches!(
                    *name,
                    "project_review" | "project_credits" | "reference" | "export"
                ) =>
            {
                json!({"type":"array","minItems":1,"maxItems":1024,"items":{"type":"string","pattern":"^[a-f0-9]{64}$"}})
            }
            "tags" | "ids" | "collections" | "providers" | "projects" => {
                json!({"type":"array","items":{"type":"string"}})
            }
            _ => json!({"type":"string"}),
        };
    }
    json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}})
}
pub fn schemas() -> Vec<Value> {
    SPEC.iter().map(schema).collect()
}
pub fn execute(root: &Path, scope: &Scope, op: &str, args: Value) -> Result<Value> {
    let lib = Library::open(root).map_err(msg)?;
    execute_in(&lib, scope, op, args, |_, _| true)
}
fn execute_in(
    lib: &Library,
    scope: &Scope,
    op: &str,
    args: Value,
    progress: impl FnMut(u64, Option<u64>) -> bool,
) -> Result<Value> {
    let root = lib.root();
    let s = |k: &str| {
        args[k]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Expected {k}"))
    };
    let array = |k: &str| serde_json::from_value::<Vec<String>>(args[k].clone()).map_err(msg);
    let path = |a: &Asset| lib.path(a).map_err(msg);
    let wrap = |a: Asset| -> Result<Value> {
        Ok(json!({"local_path":path(&a)?,"asset":crate::projects::for_agent(a)}))
    };
    match op {
        "sorts" => Ok(Value::Array(ordering::FIELDS.into_iter().map(
            |f| json!({"key":f.info().0,"label":f.label(),"order":if f.desc(){"desc"}else{"asc"}})
        ).collect())),
        "sources" => Ok(json!(online::sources())),
        "transfers" => Ok(json!(checkpoints(root)?)),
        "manual_sources" => Ok(json!(online::manual_sources())),
        "manual_listing" => Ok(json!(online::manual_listing(s("url")?)?)),
        "scope" => Ok(
            json!({"downloads":scope.downloads,"edit":scope.edit,"saved":scope.saved,"convert":scope.convert,"account_status":scope.account_status,
            "import":scope.import.is_some(),"export":scope.export.is_some(),"projects":scope.projects.is_some(),"collections":scope.collections,"max_bytes":scope.max_bytes,"max_seconds":scope.max_seconds}),
        ),
        "account_status"
            if scope.account_status && args.as_object().is_some_and(|args| args.is_empty()) =>
        {
            Ok(json!(accounts::status()))
        }
        "semantic_search" | "related_assets" | "suggest_metadata" | "apply_metadata"
        | "saved_list" | "save" | "unsave" => review::call(lib, scope, op, args),
        "suggest_tags" => {
            let a = lib.get(s("id")?).map_err(msg)?;
            let mut tags = std::collections::BTreeSet::new();
            for value in a.source.tags.iter().chain([
                &a.format,
                &a.category,
                &a.source.game,
                &a.source.franchise,
            ]) {
                let value = value.trim().to_lowercase();
                if !value.is_empty()
                    && value.len() <= 96
                    && crate::projects::plain(&value)
                    && !a.tags.iter().any(|t| t.eq_ignore_ascii_case(&value))
                {
                    tags.insert(value);
                }
            }
            Ok(
                json!({"id":a.id,"revision":a.revision,"suggestions":tags.into_iter().take(48).collect::<Vec<_>>(),"evidence":"source labels, format and category"}),
            )
        }
        "compare" => {
            let ids = array("ids")?;
            if !(2..=32).contains(&ids.len()) {
                return Err("Compare 2 to 32 records at once".into());
            }
            let mut rows = Vec::new();
            let mut hashes = std::collections::BTreeSet::new();
            for id in ids {
                let a = crate::projects::for_agent(lib.get(&id).map_err(msg)?);
                hashes.insert(a.sha256.clone());
                rows.push(json!({"id":id,"name":a.name,"sha256":a.sha256,"bytes":a.bytes,
                    "format":a.format,"source":a.source.site,"creator":a.source.creator,"variant":a.source.variant,
                    "version":a.source.version,"license":a.source.license,"rights":a.source.rights,"dependency_count":a.dependencies.len()}));
            }
            Ok(json!({"same_master_bytes":hashes.len()==1,"records":rows}))
        }
        "applications" => Ok(json!(
            tools::Workstation::load()?
                .tools
                .values()
                .map(|t| json!({"id":t.id,"editor":t.gui.is_some(),"family":t.family}))
                .collect::<Vec<_>>()
        )),
        "recipes" => Ok(json!(recipes::supported(&lib.get(s("id")?).map_err(msg)?))),
        "convert" if scope.convert => {
            wrap(tools::Workstation::load()?.convert(lib, s("id")?, s("format")?)?)
        }
        "duplicates" => Ok(json!(lib.duplicates().map_err(msg)?)),
        "collections" => {
            if !args.as_object().is_some_and(|args| args.is_empty()) {
                return Err("Expected an empty argument object".into());
            }
            let mut collections = lib.collections().map_err(|_| "Unavailable collections")?;
            let mut smart = lib.smart_collections().map_err(|_| "Unavailable saved searches")?;
            let collection_count = collections.len();
            let smart_count = smart.len();
            if scope.collections {
                collections.retain(|s| crate::projects::plain(s));
                smart.retain(|s| crate::projects::plain(&s.name) && crate::projects::plain(&s.query));
            } else {
                collections.clear();
                smart.clear();
            }
            Ok(json!({
                "collection_count":collection_count, "smart_count":smart_count,
                "collections":collections, "smart":smart, "scoped":scope.collections
            }))
        }
        "save_search" if scope.edit => {
            lib.save_search(s("name")?, s("query")?).map_err(msg)?;
            Ok(json!({"status":"success"}))
        }
        "undo" if scope.edit => wrap(lib.undo(s("id")?).map_err(msg)?),
        "redo" if scope.edit => wrap(lib.redo(s("id")?).map_err(msg)?),
        "search" => {
            let q = args["query"].as_str().unwrap_or("");
            let limit = args["limit"].as_u64().unwrap_or(24).clamp(1, 200) as usize;
            let offset = args["offset"].as_u64().unwrap_or(0).min(u32::MAX as u64) as usize;
            let field = |k: &str| {
                args[k]
                    .as_str()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
            };
            let filter = online::AssetFilter {
                creator: field("creator"),
                license: field("license"),
                format: field("format"),
                kind: field("kind"),
                commercial: args["commercial"].as_bool(),
                free: args["free"].as_bool(),
            };
            if args["online"] == true && q.contains("://") {
                return Err("Use resolve for a supported public listing URL".into());
            }
            let sort = ordering::Field::parse(args["sort"].as_str().unwrap_or("relevance"))?;
            let desc = match args["order"].as_str() {
                None => sort.desc(),
                Some("asc") => false,
                Some("desc") => true,
                _ => return Err("Choose asc or desc".into()),
            };
            let pass = |a: &Asset| local_filter(a, &filter);
            let (local, count) = if sort == ordering::Field::Relevance {
                lib.search_page(q, offset, limit, pass)
            } else {
                lib.search_page_by(q, offset, limit, pass, |a| {
                    ordering::Card::File(a).key(sort, desc, None)
                })
            }
            .map_err(msg)?;
            let rows: Vec<_> = local
                .into_iter()
                .map(|a| json!({"local_path":path(&a).ok(),"asset":crate::projects::for_agent(a)}))
                .collect();
            let mut remote = if args["online"] == true {
                online::search_filtered_page(
                    q,
                    &if args["providers"].is_null() {
                        vec![]
                    } else {
                        array("providers")?
                    },
                    limit,
                    offset,
                    &online::AssetFilter {
                        free: filter.free.or(Some(true)),
                        ..filter
                    },
                )
            } else {
                Default::default()
            };
            if sort != ordering::Field::Relevance {
                let mut ranks = std::collections::HashMap::new();
                let mut indices = std::collections::HashMap::new();
                if sort == ordering::Field::Rank {
                    for a in &remote.items {
                        let n = indices.entry(a.source.clone()).or_insert(offset as u64);
                        *n += 1;
                        ranks.insert((a.source.clone(), a.id.clone()), *n);
                    }
                }
                remote.items.sort_by_cached_key(|a| {
                    ordering::Card::Listing(a).key(
                        sort,
                        desc,
                        if ranks.is_empty() {
                            None
                        } else {
                            ranks.get(&(a.source.clone(), a.id.clone())).copied()
                        },
                    )
                });
            }
            Ok(
                json!({"status":if remote.errors.is_empty(){"success"}else{"partial"},"local":rows,"total_local":count,"next_local":(offset+limit<count).then_some(offset+limit),"online":remote,"provider_counts":"upstream counts before filters. Unchecked rows lack metadata for this filter"}),
            )
        }
        "inspect" => wrap(lib.get(s("id")?).map_err(msg)?),
        "verify" => wrap(lib.verify(s("id")?).map_err(msg)?),
        "details" => Ok(json!(online::details(s("source")?, s("id")?)?)),
        "resolve" => Ok(json!(online::from_url(s("url")?)?)),
        "plan" => {
            let a = online::details(s("source")?, s("id")?)?;
            let variant = s("variant")?;
            let v = a
                .variants
                .iter()
                .find(|v| v.id == variant)
                .ok_or("Unknown variant")?;
            let existing = lib.list().map_err(msg)?;
            Ok(
                json!({"source":a.source,"id":a.id,"variant":v,"creator":a.creator,"license":a.license,"url":a.url,"free":a.free,"destination":root,"total_bytes":v.total_bytes(),"within_budget":scope.max_bytes.map(|n|v.total_bytes().is_some_and(|b|b<=n)),"existing":matching(&existing,&a.source,&a.id,Some(variant)).cloned().map(crate::projects::for_agent),"authorized":scope.downloads.contains(&a.source)&&a.free&&a.license=="CC0-1.0"}),
            )
        }
        "download"
            if scope
                .downloads
                .iter()
                .any(|d| Some(d.as_str()) == args["source"].as_str()) =>
        {
            let control = match (scope.max_bytes, scope.max_seconds) {
                (None, None) => online::TransferControl::default(),
                (bytes, seconds) => online::TransferControl::with_limits(
                    bytes.unwrap_or(u64::MAX),
                    std::time::Duration::from_secs(seconds.unwrap_or(u64::MAX)),
                ),
            };
            wrap(acquire_controlled(
                root,
                s("source")?,
                s("id")?,
                s("variant")?,
                &control,
                progress,
            )?)
        }
        "preview" => Ok(json!({"preview":preview::local(root,&lib.get(s("id")?).map_err(msg)?)?})),
        "similar" => Ok(json!(lib.similar(s("id")?).map_err(msg)?.into_iter().map(crate::projects::for_agent).collect::<Vec<_>>())),
        "edit" if scope.edit => {
            let id = s("id")?.to_owned();
            let mut fields = args;
            fields.as_object_mut().unwrap().remove("id");
            wrap(
                lib.update(&id, serde_json::from_value(fields).map_err(msg)?)
                    .map_err(msg)?,
            )
        }
        "import" => {
            let dir = scope.import.as_deref().ok_or("Import scope required")?;
            let p = crate::projects::scoped_input(dir, s("path")?)?;
            let mut fields = args;
            let record = fields.as_object_mut().ok_or("Invalid import")?;
            record.remove("path");
            let deps: Vec<String> = record.remove("dependencies")
                .map(serde_json::from_value).transpose()
                .map_err(|_| "Expected a list of companion filenames")?
                .unwrap_or_default();
            let origin: provenance::Provenance = serde_json::from_value(fields).map_err(|_| "Invalid import metadata")?;
            wrap(crate::projects::import_bundle(lib, &p, origin.source()?, &deps)
                .map_err(|_| "Check the selected files, formats and companion references")?)
        }
        "export" | "reference" | "project_review" | "project_usage" | "project_credits" | "project_check" => projects::call(lib,scope,op,args),
        "rebuild" if scope.edit => Ok(json!({"indexed":lib.rebuild().map_err(msg)?})),
        _ => Err(format!("{op} unavailable or outside granted scope")),
    }
}
pub fn dispatch(root: &Path, scope: &Scope, r: Value) -> Option<Value> {
    respond(root, scope, &std::cell::OnceCell::new(), r, &mut io::sink())
}
fn respond(
    root: &Path,
    scope: &Scope,
    collection: &std::cell::OnceCell<Library>,
    r: Value,
    writer: &mut impl Write,
) -> Option<Value> {
    let id = r.get("id")?;
    let p = &r["params"];
    let result = match r["method"].as_str()? {
        "initialize" => {
            json!({"protocolVersion":match p["protocolVersion"].as_str(){Some("2024-11-05"|"2025-03-26"|"2025-06-18"|"2025-11-25")=>p["protocolVersion"].clone(),_=>json!("2025-06-18")},"capabilities":{"tools":{}},"serverInfo":{"name":"mod-workshop","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":schemas()}),
        "tools/call" => {
            let v = (|| -> Result<Value> {
                if collection.get().is_none() {
                    let lib = Library::open(root).map_err(msg)?;
                    let _ = collection.set(lib);
                }
                let lib = collection.get().ok_or("Library unavailable")?;
                let token = &p["_meta"]["progressToken"];
                let mut reporter = Progress::new(token, writer);
                let args = p.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let name = p["name"].as_str().ok_or("Tool name required")?;
                if !args.is_object() {
                    return Err("Expected an argument object".into());
                }
                if name == "download"
                    && scope.downloads.iter().any(|d| args["source"] == *d)
                    && !reporter.report(0, None)
                {
                    return Err("Client closed".into());
                }
                execute_in(lib, scope, name, args, |n, total| reporter.report(n, total))
            })();
            let err = v.is_err();
            let body = v.unwrap_or_else(|e| json!({"status":"error","message":e}));
            json!({"content":[{"type":"text","text":body.to_string()}],"isError":err})
        }
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
struct Progress<'a, W: Write> {
    writer: &'a mut W,
    token: &'a Value,
    last: Option<(u64, std::time::Instant)>,
}
impl<'a, W: Write> Progress<'a, W> {
    fn new(token: &'a Value, writer: &'a mut W) -> Self {
        Self {
            writer,
            token,
            last: None,
        }
    }
    fn report(&mut self, bytes: u64, total: Option<u64>) -> bool {
        if !(self.token.is_string() || self.token.is_i64() || self.token.is_u64()) {
            return true;
        }
        if let Some((previous, when)) = self.last
            && (bytes <= previous
                || (previous > 0 && total != Some(bytes) && when.elapsed().as_millis() < 150))
        {
            return true;
        }
        self.last = Some((bytes, std::time::Instant::now()));
        let mut params = json!({"progressToken":self.token,"progress":bytes,"message":if bytes>0{"Receiving selected files"}else{"Checking library and offer"}});
        if let Some(limit) = total.filter(|n| *n >= bytes) {
            params["total"] = json!(limit)
        }
        let event = json!({"jsonrpc":"2.0","method":"notifications/progress","params":params});
        writeln!(self.writer, "{event}")
            .and_then(|()| self.writer.flush())
            .is_ok()
    }
}
pub fn serve(root: &Path, scope: &Scope) -> io::Result<()> {
    serve_io(root, scope, io::stdin().lock(), io::stdout().lock())
}
/// Serve one client until EOF. The warm handle still sees concurrent edits through the library journal.
pub fn serve_io(
    root: &Path,
    scope: &Scope,
    mut reader: impl BufRead,
    mut writer: impl Write,
) -> io::Result<()> {
    let collection = std::cell::OnceCell::new();
    loop {
        let mut line = String::new();
        if reader.by_ref().take(1 << 20).read_line(&mut line)? == 0 {
            break;
        }
        if line.len() >= 1 << 20 {
            return Err(io::Error::other("Request too long"));
        }
        let response = match serde_json::from_str(&line) {
            Ok(r) => respond(root, scope, &collection, r, &mut writer),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Invalid JSON"}}),
            ),
        };
        if let Some(value) = response {
            writeln!(writer, "{value}")?;
            writer.flush()?;
        }
    }
    Ok(())
}
