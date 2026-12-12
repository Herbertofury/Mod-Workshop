//! Explicit human approval only. No OAuth material crosses the CLI boundary.
use clap::{Args, Subcommand};
use mw_sdk::{
    Settings,
    account_sync::{self, Action, Plan},
};
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
};
#[derive(Args)]
pub(super) struct Options {
    #[command(subcommand)]
    action: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Check one public repository star or creator follow. Never changes GitHub.
    Preview {
        /// Exact active GitHub login.
        login: String,
        /// star, unstar, follow or unfollow.
        action: Action,
        /// OWNER/REPO for stars or LOGIN for creator follows.
        target: String,
    },
    /// Apply one reviewed action after explicit confirmation in an interactive terminal.
    Apply {
        /// Exact JSON object returned by preview.
        plan_json: String,
        /// Fingerprint shown by the preview.
        #[arg(long)]
        confirm: String,
        /// Existing library for the local account observation.
        #[arg(long)]
        root: Option<PathBuf>,
    },
}
pub(super) fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    match options.action {
        Command::Preview {
            login,
            action,
            target,
        } => {
            let plan = account_sync::preview(&login, action, &target)?;
            println!("{}", serde_json::to_string_pretty(&plan)?);
        }
        Command::Apply {
            plan_json,
            confirm,
            root,
        } => {
            if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
                return Err("Remote approval requires an interactive terminal".into());
            }
            if plan_json.len() > 4096 {
                return Err("Use one exact GitHub preview".into());
            }
            let plan: Plan =
                serde_json::from_str(&plan_json).map_err(|_| "Use the exact preview JSON")?;
            plan.check_approval(&confirm)?;
            let root = match root {
                Some(root) => root,
                None => Settings::load()?.root,
            };
            if !root.join(".modworkshop/records").is_dir() {
                return Err("Choose an existing library with --root".into());
            }
            eprintln!(
                "GitHub profile {}. Requested {} on {}. Current {}. Requested {}.",
                plan.login, plan.action, plan.url, plan.current, plan.desired
            );
            eprintln!(
                "This can change the public profile. Keep the active GitHub CLI account unchanged."
            );
            let phrase = format!("{} {} as {}", plan.action, plan.target, plan.login);
            eprint!("Type '{phrase}' to continue, or press Enter to cancel. ");
            io::stderr().flush()?;
            let mut answer = String::new();
            io::stdin().read_line(&mut answer)?;
            if answer.trim_end_matches(['\r', '\n']) != phrase {
                return Err("Cancelled without changing GitHub".into());
            }
            let receipt = account_sync::apply(&root, &plan, &confirm)?;
            println!("{}", serde_json::to_string_pretty(&receipt)?);
            if !receipt.verified {
                return Err("Outcome unverified. Check GitHub before further action.".into());
            }
            if !receipt.local_updated {
                return Err("Remote state confirmed. The local observation needs refresh.".into());
            }
        }
    }
    Ok(())
}
