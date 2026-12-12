use clap::{Args, Subcommand};
use mw_sdk::{
    Settings,
    broker::{self, Scope},
    library::Library,
};
use serde_json::{Value, json};
use std::path::PathBuf;
#[derive(Args)]
pub struct Options {
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Set the shared desktop and agent library
    Use {
        path: PathBuf,
    },
    Sources,
    /// List all ordering fields and default directions.
    Sorts,
    /// Inspect saved jobs. Repeat a matching download to resume it.
    Transfers,
    /// Remove one Workshop-owned interrupted transfer using its exact checkpoint key.
    DiscardTransfer {
        key: String,
    },
    /// Sites supporting manual provenance for already authorized files.
    ManualSources,
    /// Recognize a public URL offline. Does not authorize a download.
    ManualListing {
        url: String,
    },
    /// Compare local receipts, variants, hashes and redistribution evidence.
    Compare {
        #[arg(required=true,num_args=2..=32)]
        ids: Vec<String>,
    },
    /// Suggest personal tags without applying changes.
    SuggestTags {
        id: String,
    },
    Search {
        #[arg(default_value = "")]
        query: String,
        #[arg(long)]
        online: bool,
        #[arg(long, value_delimiter = ',')]
        providers: Vec<String>,
        #[arg(long, default_value_t = 24)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long)]
        creator: Option<String>,
        #[arg(long)]
        format: Option<String>,
        #[arg(long)]
        license: Option<String>,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        commercial: bool,
        #[arg(long)]
        free: bool,
        /// Ordering key. See mw library sorts. The online order applies to loaded results.
        #[arg(long, default_value = "relevance")]
        sort: String,
        /// Override the default direction with asc or desc.
        #[arg(long,value_parser=["asc","desc"])]
        order: Option<String>,
    },
    /// Show a supported listing and all available variants.
    Resolve {
        url: String,
    },
    /// Compare one specific variant with existing masters before acquisition.
    Plan {
        source: String,
        id: String,
        variant: String,
    },
    Preview {
        id: String,
    },
    Similar {
        id: String,
    },
    Duplicates,
    /// Recover a missing managed file only if its original hash matches.
    Repair {
        id: String,
        path: PathBuf,
    },
    /// Point a linked record to a replacement with the same digest.
    Relink {
        id: String,
        path: PathBuf,
    },
    /// Extract an inspected original ZIP to a fresh directory.
    Extract {
        id: String,
        directory: PathBuf,
    },
    /// Rebuild the disposable index from portable manifests.
    Rebuild,
    /// Resolve an existing private project without copying files.
    ResolveProject {
        manifest: PathBuf,
    },
    /// Export selected records or create a private no-copy reference.
    Export {
        directory: PathBuf,
        #[arg(long)]
        project: String,
        #[arg(required = true)]
        ids: Vec<String>,
        #[arg(long)]
        reference: bool,
        /// Require the exact manifest digest from a project review.
        #[arg(long)]
        fingerprint: Option<String>,
    },
    Details {
        source: String,
        id: String,
    },
    Download {
        source: String,
        id: String,
        variant: String,
        #[arg(long)]
        max_bytes: Option<u64>,
        #[arg(long)]
        max_seconds: Option<u64>,
    },
    Import {
        path: PathBuf,
        #[arg(long)]
        link: bool,
        /// Repeat for each companion file, relative to the primary file's folder.
        #[arg(long = "dependency", conflicts_with = "link", value_name = "FILE")]
        dependencies: Vec<String>,
        /// Record a recognized public item URL, never a private delivery link.
        #[arg(long)]
        listing: Option<String>,
        #[arg(long)]
        creator: Option<String>,
        #[arg(long)]
        title: Option<String>,
        /// Attach an unverified label. This does not authorize redistribution.
        #[arg(long)]
        license: Option<String>,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        game: Option<String>,
        #[arg(long)]
        franchise: Option<String>,
    },
    Index {
        folder: PathBuf,
    },
    Inspect {
        id: String,
    },
    Verify {
        id: String,
    },
    Schema,
    /// Call a local JSON API method. Read-only unless explicitly scoped.
    Call {
        method: String,
        #[arg(default_value = "{}")]
        args: String,
        #[command(flatten)]
        rights: Rights,
    },
    /// Host the stdio MCP interface for the lifetime of the client
    Mcp {
        #[command(flatten)]
        rights: Rights,
    },
}
#[derive(Args)]
struct Rights {
    #[arg(long, value_delimiter = ',')]
    allow_download: Vec<String>,
    #[arg(long)]
    max_bytes: Option<u64>,
    #[arg(long)]
    max_seconds: Option<u64>,
    #[arg(long)]
    allow_edit: bool,
    /// Read the dedicated local agent bookmarks. Writes also need --allow-edit.
    #[arg(long)]
    allow_saved: bool,
    /// Include personal library collection names and saved queries in collections.
    #[arg(long)]
    allow_collections: bool,
    /// Check GitHub readiness only. Never exposes the profile or account controls.
    #[arg(long)]
    allow_account_status: bool,
    #[arg(long)]
    allow_convert: bool,
    #[arg(long)]
    import_from: Option<PathBuf>,
    #[arg(long)]
    export_to: Option<PathBuf>,
    /// Read projects in this folder without granting permission to create them.
    #[arg(long)]
    projects_from: Option<PathBuf>,
}
impl From<Rights> for Scope {
    fn from(r: Rights) -> Self {
        Scope {
            downloads: r.allow_download,
            max_bytes: r.max_bytes,
            max_seconds: r.max_seconds,
            edit: r.allow_edit,
            saved: r.allow_saved,
            collections: r.allow_collections,
            account_status: r.allow_account_status,
            convert: r.allow_convert,
            import: r.import_from,
            export: r.export_to,
            projects: r.projects_from,
        }
    }
}
pub fn run(o: Options) -> Result<(), Box<dyn std::error::Error>> {
    let mut settings = Settings::load()?;
    let root = o.root.unwrap_or_else(|| settings.root.clone());
    let read = |name: &str, args: Value| broker::execute(&root, &Scope::default(), name, args);
    let value = match o.action {
        Action::Use { path } => {
            settings.select(std::path::absolute(path)?)?;
            json!({"library":settings.root})
        }
        Action::Schema => json!(broker::schemas()),
        Action::Mcp { rights } => return Ok(broker::serve(&root, &rights.into())?),
        Action::Call {
            method,
            args,
            rights,
        } => broker::execute(&root, &rights.into(), &method, serde_json::from_str(&args)?)?,
        Action::Search {
            query,
            online,
            providers,
            limit,
            offset,
            creator,
            format,
            license,
            kind,
            commercial,
            free,
            sort,
            order,
        } => read(
            "search",
            json!({ "query":query,"online":online,"providers":providers,"limit":limit,"offset":offset,"creator":creator,"format":format,"license":license,"kind":kind,"commercial":commercial.then_some(true),"free":free.then_some(true),"sort":sort,"order":order}),
        )?,
        Action::Resolve { url } => read("resolve", json!({"url":url}))?,
        Action::Plan {
            source,
            id,
            variant,
        } => read("plan", json!({"source":source,"id":id,"variant":variant}))?,
        Action::Preview { id } => read("preview", json!({"id":id}))?,
        Action::Similar { id } => read("similar", json!({"id":id}))?,
        Action::Duplicates => read("duplicates", json!({}))?,
        Action::Extract { id, directory } => {
            json!({"path":Library::open(&root)?.extract(&id,&directory)?})
        }
        Action::Repair { id, path } => json!(Library::open(&root)?.repair(&id, &path)?),
        Action::Relink { id, path } => json!(Library::open(&root)?.relink(&id, &path)?),
        Action::Rebuild => json!({"indexed":Library::open(&root)?.rebuild()?}),
        Action::ResolveProject { manifest } => {
            json!({"paths":Library::open(&root)?.resolve(&manifest)?})
        }
        Action::Export {
            directory,
            project,
            ids,
            reference,
            fingerprint,
        } => {
            let lib = Library::open(&root)?;
            json!(mw_sdk::projects::publish(
                &lib,
                &ids,
                &directory,
                &project,
                reference,
                fingerprint.as_deref()
            )?)
        }
        Action::Sorts => read("sorts", json!({}))?,
        Action::Sources => read("sources", json!({}))?,
        Action::Transfers => read("transfers", json!({}))?,
        Action::DiscardTransfer { key } => {
            let l = Library::open(&root)?;
            json!({"discarded":mw_sdk::online::discard_checkpoint(&mw_sdk::checkpoints_dir(l.root()),&key)?})
        }
        Action::ManualSources => read("manual_sources", json!({}))?,
        Action::ManualListing { url } => read("manual_listing", json!({"url":url}))?,
        Action::Compare { ids } => read("compare", json!({"ids":ids}))?,
        Action::SuggestTags { id } => read("suggest_tags", json!({"id":id}))?,
        Action::Details { source, id } => read("details", json!({"source":source,"id":id}))?,
        Action::Download {
            source,
            id,
            variant,
            max_bytes,
            max_seconds,
        } => broker::execute(
            &root,
            &Scope {
                downloads: vec![source.clone()],
                max_bytes,
                max_seconds,
                ..Default::default()
            },
            "download",
            json!({"source":source,"id":id,"variant":variant}),
        )?,
        Action::Import {
            path,
            link,
            dependencies,
            listing,
            title,
            creator,
            license,
            version,
            game,
            franchise,
        } => {
            let l = Library::open(&root)?;
            let source = mw_sdk::provenance::Provenance {
                listing,
                title,
                creator,
                license,
                version,
                game,
                franchise,
            }
            .source()?;
            json!(if link {
                l.link(&path, source)?
            } else {
                mw_sdk::projects::import_bundle(&l, &path, source, &dependencies)?
            })
        }
        Action::Index { folder } => json!(Library::open(&root)?.index(&folder)?),
        Action::Inspect { id } => read("inspect", json!({"id":id}))?,
        Action::Verify { id } => read("verify", json!({"id":id}))?,
    };
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(())
}
