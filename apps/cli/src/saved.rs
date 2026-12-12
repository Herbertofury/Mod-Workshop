use clap::{Args, Subcommand, ValueEnum};
use mw_sdk::{
    Settings, github_saves,
    library::follows::{Decision, Entry, Kind, Store},
};
use serde_json::json;
use std::path::PathBuf;
#[derive(Args)]
pub struct Options {
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    /// A private local partition. Use github for the active keyring profile.
    #[arg(long, global = true, default_value = "local")]
    provider: String,
    /// Opaque partition label for independent local profiles.
    #[arg(long, global = true, default_value = "default")]
    account: String,
    #[command(subcommand)]
    action: Action,
}
#[derive(Clone, Copy, ValueEnum)]
enum Type {
    Favorite,
    Collection,
    Creator,
}
impl From<Type> for Kind {
    fn from(t: Type) -> Self {
        match t {
            Type::Favorite => Self::Favorite,
            Type::Collection => Self::Collection,
            Type::Creator => Self::Creator,
        }
    }
}
#[derive(Clone, Copy, ValueEnum)]
enum Choice {
    KeepLocal,
    AcceptRemote,
    PreserveBoth,
}
#[derive(Subcommand)]
enum Action {
    /// Pull public stars and follows to the current profile. No GitHub writes.
    PullGithub,
    /// Pull public likes, collections and followed creators into a profile-specific partition.
    PullHf {
        /// Public profile name. Omit to use the current official hf client.
        #[arg(long)]
        profile: Option<String>,
    },
    /// List local saves. Specify --provider github for synced stars and people.
    List {
        #[arg(long)]
        kind: Option<Type>,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        collection: Option<String>,
        #[arg(long)]
        pending: bool,
        #[arg(long, default_value_t = 50)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Save an item, collection or creator locally. No provider mutation.
    Save {
        kind: Type,
        id: String,
        title: String,
        #[arg(long)]
        url: Option<String>,
        #[arg(long, value_delimiter = ',')]
        collections: Vec<String>,
    },
    /// Unsave locally. The previous state is retained for reconciliation.
    Unsave { kind: Type, id: String },
    /// Inspect conflicts. Use list --pending to include queued local edits.
    Review,
    /// Resolve an exact record revision without changing the provider.
    Resolve {
        kind: Type,
        id: String,
        choice: Choice,
        #[arg(long)]
        revision: u64,
    },
    /// Export saved links, never credentials, into a fresh file.
    Export { path: PathBuf },
    /// Import a compatible private saved-links export, preserving conflicts.
    Import { path: PathBuf },
}
pub fn run(o: Options) -> Result<(), Box<dyn std::error::Error>> {
    let root = o.root.unwrap_or(Settings::load()?.root);
    if matches!(o.action, Action::PullGithub) {
        if !matches!(o.provider.as_str(), "local" | "github") || o.account != "default" {
            return Err("Pull uses the active GitHub account".into());
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&github_saves::pull(&root)?)?
        );
        return Ok(());
    }
    if let Action::PullHf { profile } = &o.action {
        if !matches!(o.provider.as_str(), "local" | "hugging-face") || o.account != "default" {
            return Err("Pull uses --profile or the current Hugging Face account".into());
        }
        let user = mw_sdk::hf::handle(profile.as_deref().unwrap_or_default())?;
        let account = user.to_ascii_lowercase();
        let summary = mw_sdk::hf::sync(&root, &account, &user)?;
        println!(
            "{}",
            serde_json::to_string_pretty(
                &json!({"provider":"hugging-face","account":account,"sync":summary})
            )?
        );
        return Ok(());
    }
    let store = if o.provider == "hugging-face" {
        let profile = if o.account == "default" {
            ""
        } else {
            &o.account
        };
        Store::open(
            &root,
            &o.provider,
            &mw_sdk::hf::handle(profile)?.to_ascii_lowercase(),
        )?
    } else if o.provider == "github" && o.account == "default" {
        github_saves::store(&root)?
    } else {
        Store::open(&root, &o.provider, &o.account)?
    };
    let result = match o.action {
        Action::List {
            kind,
            query,
            collection,
            pending,
            limit,
            offset,
        } => {
            let q = query.unwrap_or_default().to_lowercase();
            let all = store
                .list()?
                .into_iter()
                .filter(|r| {
                    (if pending {
                        r.pending || r.conflict
                    } else {
                        r.saved
                    }) && kind.is_none_or(|k| r.entry.kind == Kind::from(k))
                        && collection.as_ref().is_none_or(|c| {
                            r.entry
                                .collections
                                .iter()
                                .any(|v| v.eq_ignore_ascii_case(c))
                        })
                        && (q.is_empty()
                            || r.entry.title.to_lowercase().contains(&q)
                            || r.entry.id.to_lowercase().contains(&q))
                })
                .collect::<Vec<_>>();
            json!({"total":all.len(),"entries":all.into_iter().skip(offset).take(limit.clamp(1,500)).collect::<Vec<_>>()})
        }
        Action::Save {
            kind,
            id,
            title,
            url,
            collections,
        } => json!(store.save(Entry {
            kind: kind.into(),
            id,
            title,
            url: url.unwrap_or_default(),
            collections
        })?),
        Action::Unsave { kind, id } => json!(store.unsave(kind.into(), &id)?),
        Action::Review => json!(store.review()?),
        Action::Resolve {
            kind,
            id,
            choice,
            revision,
        } => json!(store.resolve_if(
            kind.into(),
            &id,
            match choice {
                Choice::KeepLocal => Decision::KeepLocal,
                Choice::AcceptRemote => Decision::AcceptRemote,
                Choice::PreserveBoth => Decision::PreserveBoth,
            },
            Some(revision)
        )?),
        Action::Export { path } => {
            store.export(&path)?;
            json!({"exported":path})
        }
        Action::Import { path } => json!(store.import(&path)?),
        Action::PullGithub | Action::PullHf { .. } => unreachable!(),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
