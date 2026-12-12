use clap::{Args, Subcommand};
use mw_sdk::{
    accounts::{self, UserAction},
    online,
};
use serde_json::json;
use std::path::PathBuf;
mod sync;
#[derive(Args)]
pub struct Options {
    #[command(subcommand)]
    action: Account,
}
#[derive(Subcommand)]
enum Account {
    /// GitHub readiness and the next action without an account identifier.
    Status,
    /// Review a GitHub public star or follow. Only apply can change the account.
    Sync(sync::Options),
    /// Show verified official account and library links. Does not contact the sites.
    Sites {
        #[arg(long)]
        query: Option<String>,
        /// Show shared logins once with each creator and repository nested underneath.
        #[arg(long)]
        grouped: bool,
        /// Show only unique account destinations. Implies --grouped.
        #[arg(long)]
        sign_ins_only: bool,
    },
    /// Inspect cached artwork. Add --fetch to retrieve official icons for selected sites.
    Artwork {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        ids: Vec<String>,
        /// Select the entire public directory, excluding opted-in private providers.
        #[arg(long)]
        all: bool,
        #[arg(long)]
        fetch: bool,
    },
    /// Inspect the current public profile and sign-in status from the official hf client.
    HfStatus,
    /// Use the official GitHub CLI. Account changes affect that shared CLI profile.
    Github {
        #[command(subcommand)]
        action: Github,
    },
}
#[derive(Subcommand)]
enum Github {
    /// Pin a trusted GitHub CLI installation by its absolute path.
    Bind { path: PathBuf },
    /// Check sign-in profiles without returning authentication material.
    Status,
    /// List reviewed packs, their source and trusted revisions.
    Packs,
    /// Use your active OS keyring profile to compare a pack with its upstream.
    Check { pack: String },
    /// Start the official interactive sign-in in your terminal.
    Login,
    /// Change the active github.com profile for all local gh clients.
    Switch {
        login: String,
        #[arg(long, required = true)]
        confirm_global: bool,
    },
    /// Remove the named profile from the shared GitHub CLI.
    Logout {
        login: String,
        #[arg(long, required = true)]
        confirm_global: bool,
    },
}
pub fn run(opt: Options) -> Result<(), Box<dyn std::error::Error>> {
    let action = match opt.action {
        Account::Status => {
            println!("{}", serde_json::to_string_pretty(&accounts::status())?);
            return Ok(());
        }
        Account::Sync(options) => return sync::run(options),
        Account::Sites {
            query,
            grouped,
            sign_ins_only,
        } => {
            if grouped || sign_ins_only {
                let rows =
                    mw_sdk::directory::groups(query.as_deref().unwrap_or_default(), sign_ins_only)?;
                println!("{}", serde_json::to_string_pretty(&rows)?);
                return Ok(());
            }
            let routes = mw_sdk::directory::search(query.as_deref().unwrap_or_default())?;
            println!("{}", serde_json::to_string_pretty(&routes)?);
            return Ok(());
        }
        Account::Artwork {
            mut ids,
            all,
            fetch,
        } => {
            if all {
                ids = mw_sdk::directory::all()?
                    .iter()
                    .filter(|s| !s.private)
                    .map(|s| s.id.clone())
                    .collect();
            }
            ids.sort();
            ids.dedup();
            let art = mw_sdk::directory::artwork(&ids, fetch)?;
            let missing = ids
                .iter()
                .filter(|id| !art.contains_key(*id))
                .collect::<Vec<_>>();
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &json!({"requested":ids.len(),"available":art.len(),"missing":missing,"files":art})
                )?
            );
            return Ok(());
        }
        Account::HfStatus => {
            println!("{}", serde_json::to_string_pretty(&mw_sdk::hf::status()?)?);
            return Ok(());
        }
        Account::Github { action } => action,
    };
    let v=match action{
  Github::Bind{path}=>{accounts::bind(&path)?;json!({"bound":true})}
  Github::Status=>json!({"profiles":accounts::profiles()?}),
  Github::Check{pack}=>accounts::check_pack(&pack)?,
  Github::Packs=>json!(online::github_packs().into_iter().map(|(key,repo,revision)|json!({"pack":key,"repository":repo,"reviewed_revision":revision})).collect::<Vec<_>>()),
  Github::Login=>{accounts::interactive(UserAction::Login)?;json!({"profiles":accounts::profiles()?})}
  Github::Switch{login,..}=>{accounts::interactive(UserAction::Switch(&login))?;json!({"switched":true})}
  Github::Logout{login,..}=>{accounts::interactive(UserAction::SignOut(&login))?;json!({"signed_out":true})}
 };
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}
