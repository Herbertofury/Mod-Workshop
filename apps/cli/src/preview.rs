use clap::{Args, Subcommand};
use mw_sdk::{Settings, bundles, library::Library};
use std::path::PathBuf;
#[derive(Args)]
pub struct Options {
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    /// Parent folder for immutable captures. Defaults to this library's preview store.
    #[arg(long, global = true)]
    output: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    Recipes,
    Capture {
        id: String,
        #[arg(long, default_value = "quick")]
        recipe: String,
    },
    /// Reuse a verified bundle, without rendering anything.
    Latest {
        id: String,
        #[arg(long, default_value = "quick")]
        recipe: String,
        #[arg(long)]
        other: Option<String>,
    },
    Diff {
        left: String,
        right: String,
    },
}
pub fn run(o: Options) -> Result<(), Box<dyn std::error::Error>> {
    let (ids, recipe, latest) = match o.action {
        Action::Recipes => {
            println!("{}", serde_json::to_string_pretty(&bundles::recipes())?);
            return Ok(());
        }
        Action::Capture { id, recipe } => (vec![id], recipe, false),
        Action::Latest { id, recipe, other } => {
            (std::iter::once(id).chain(other).collect(), recipe, true)
        }
        Action::Diff { left, right } => (vec![left, right], "compare".into(), false),
    };
    let library = Library::open(o.root.unwrap_or(Settings::load()?.root))?;
    let folder = o
        .output
        .unwrap_or_else(|| library.root().join(".modworkshop/bundles"));
    let response = bundles::publish(&library, &ids, &recipe, &folder, latest)?;
    println!("{}", serde_json::to_string_pretty(&response)?);
    Ok(())
}
