use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::ExitCode};
use workshop_core::{artifact, profile::Profile, testgrid, vault::Vault};
mod account;
mod saved;
mod app;
mod browser;
mod catalog;
mod intelligence;
mod library;
mod pack;
mod preview;
mod project;
mod scene;
mod tool_lab;
#[derive(Parser)]
#[command(
    version,
    about = "Mod Workshop   /   Asset library and creative workstation"
)]
struct Args {
    /// Print machine-readable output (the default for Workshop commands).
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true, default_value = ".mw-vault")]
    vault: PathBuf,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Check a supported account or start an interactive user sign-in.
    Account(account::Options),
    /// Find related assets and review local metadata suggestions.
    Ai(intelligence::Options),
    /// Keep favorites, collections and followed creators in sync.
    Saved(saved::Options),
    /// Publish, compare or retrieve portable CLI-Hub preview bundles.
    Preview(preview::Options),
    /// Author an original data or behavior pack, or inspect an existing archive.
    Pack(pack::Options),
    /// Create, edit, validate, play and package a game scene.
    Scene(scene::Options),
    /// Scan and control installed creative applications through their native CLIs.
    App(app::Options),
    /// Search local and online assets, import, acquire, inspect or serve MCP.
    Library(library::Options),
    /// Review, attribute and verify shared library references and portable asset packages.
    Project(project::Options),
    Profiles,
    Asset {
        #[command(subcommand)]
        action: Asset,
    },
    Browser {
        #[command(subcommand)]
        action: browser::BrowserAction,
    },
    Catalog {
        #[command(subcommand)]
        action: catalog::CatalogAction,
    },
    Tools {
        #[command(subcommand)]
        action: tool_lab::ToolAction,
    },
    Testgrid {
        #[command(subcommand)]
        action: TestgridAction,
    },
}
#[derive(Subcommand)]
enum Asset {
    Fingerprint {
        path: PathBuf,
    },
    Inspect {
        path: PathBuf,
    },
    Import {
        path: PathBuf,
        #[arg(long)]
        origin: String,
        #[arg(long)]
        rights: String,
    },
    List,
    Verify {
        id: String,
        #[arg(long)]
        variant: bool,
    },
    AttachVariant {
        original_id: String,
        path: PathBuf,
        #[arg(long)]
        target: Profile,
        #[arg(long)]
        target_version: String,
        #[arg(long)]
        recipe: String,
        #[arg(long)]
        quality_changes: String,
    },
    Restore {
        id: String,
        destination: PathBuf,
    },
}
#[derive(Subcommand)]
enum TestgridAction {
    Validate {
        manifest: PathBuf,
    },
    Run {
        manifest: PathBuf,
        #[arg(long)]
        workspace: PathBuf,
        #[arg(long)]
        approve: bool,
    },
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let action = match args.command {
        Command::Preview(options) => return preview::run(options),
        Command::Pack(options) => return pack::run(options),
        Command::Account(options) => return account::run(options),
        Command::Ai(options) => return intelligence::run(options),
        Command::Saved(options) => return saved::run(options),
        Command::Scene(options) => return scene::run(options),
        Command::App(options) => return app::run(options),
        Command::Library(options) => return library::run(options),
        Command::Project(options) => return project::run(options),
        Command::Profiles => {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>()
                )?
            );
            return Ok(());
        }
        Command::Browser { action } => return browser::run(action),
        Command::Catalog { action } => return catalog::run(action),
        Command::Tools { action } => return tool_lab::run(action),
        Command::Asset {
            action: Asset::Fingerprint { path },
        } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&artifact::fingerprint_file(&path)?)?
            );
            return Ok(());
        }
        Command::Asset {
            action: Asset::Inspect { path },
        } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&artifact::inspect_archive(&path)?)?
            );
            return Ok(());
        }
        Command::Testgrid { action } => {
            let result = match action {
                TestgridAction::Validate { manifest } => {
                    testgrid::validate(&testgrid::read_manifest(&manifest)?)?
                }
                TestgridAction::Run {
                    manifest,
                    workspace,
                    approve,
                } => {
                    testgrid::run_finite(&testgrid::read_manifest(&manifest)?, &workspace, approve)?
                }
            };
            println!("{}", serde_json::to_string_pretty(&result)?);
            if result["status"] == "failed" {
                return Err("TestGrid finite process or assertion failed".into());
            }
            return Ok(());
        }
        Command::Asset { action } => action,
    };
    let v = Vault::open(args.vault)?;
    let out = match action {
        Asset::Fingerprint { .. } | Asset::Inspect { .. } => {
            unreachable!("handled read-only before opening the vault")
        }
        Asset::Import {
            path,
            origin,
            rights,
        } => serde_json::to_value(v.import(&path, origin, rights)?)?,
        Asset::List => serde_json::to_value(v.list_originals()?)?,
        Asset::Verify { id, variant: true } => serde_json::to_value(v.verify_variant(&id)?)?,
        Asset::Verify { id, variant: false } => serde_json::to_value(v.verify_original(&id)?)?,
        Asset::AttachVariant {
            original_id,
            path,
            target,
            target_version,
            recipe,
            quality_changes,
        } => serde_json::to_value(v.attach_variant(
            &original_id,
            &path,
            target,
            target_version,
            recipe,
            quality_changes,
        )?)?,
        Asset::Restore { id, destination } => {
            v.restore_original(&id, &destination)?;
            serde_json::json!({"restored":destination,"original_id":id})
        }
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", serde_json::json!({"error":e.to_string()}));
            ExitCode::FAILURE
        }
    }
}
