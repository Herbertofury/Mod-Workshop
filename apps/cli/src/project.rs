//! Asset project review, integrity checks and explicit recovery.
use clap::{Args, Subcommand};
use mw_sdk::{Settings, library::Library, projects};
use serde_json::json;
use std::path::PathBuf;

#[derive(Args)]
pub struct Options {
    /// Workshop library containing the reviewed master records.
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Inspect missing dependencies, payload bytes, credits and manifest hashes.
    Review {
        project: String,
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Generate exact UTF-8 project credits in memory.
    Credits {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Count tracked projects and confirm the names within a granted folder.
    Usage {
        id: String,
        #[arg(long)]
        projects_from: Option<PathBuf>,
    },
    /// Review recovery of one missing original from a verified portable package.
    Recover {
        directory: PathBuf,
        id: String,
        /// A separately retained SHA-256 fingerprint of the package manifest.
        #[arg(long)]
        fingerprint: String,
        /// Repair missing bytes or reconnect a missing link to its package copy.
        #[arg(long)]
        apply: bool,
    },
    /// Verify a folder containing assets.json and CREDITS.txt.
    Check {
        directory: PathBuf,
        /// Check a package without opening a library or re-evaluating distribution rights.
        #[arg(long)]
        portable: bool,
        /// Match a separately retained SHA-256 fingerprint for assets.json.
        #[arg(long)]
        fingerprint: Option<String>,
    },
}
pub fn run(o: Options) -> Result<(), Box<dyn std::error::Error>> {
    let library = || -> std::io::Result<Library> {
        Library::open(if let Some(root) = &o.root {
            root.clone()
        } else {
            Settings::load()?.root
        })
    };
    let value = match o.action {
        Action::Review { project, ids } => json!(projects::review(&library()?, &project, &ids)?),
        Action::Credits { ids } => json!(projects::credits(&library()?, &ids)?),
        Action::Usage { id, projects_from } => {
            json!(projects::usage(&library()?, &id, projects_from.as_deref())?)
        }
        Action::Recover {
            directory,
            id,
            fingerprint,
            apply,
        } => {
            json!(projects::recover(
                &library()?,
                &directory,
                &id,
                &fingerprint,
                apply
            )?)
        }
        Action::Check {
            directory,
            portable,
            fingerprint,
        } => {
            let lib = (!portable).then(library).transpose()?;
            json!(projects::check(
                lib.as_ref(),
                &directory,
                fingerprint.as_deref()
            )?)
        }
    };
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(())
}
