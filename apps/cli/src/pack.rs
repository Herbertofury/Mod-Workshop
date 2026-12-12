//! Create a new revision for each edit. Rebuilding never replaces another file.
use clap::{Args, Subcommand};
use serde_json::{Value, json};
use std::path::PathBuf;
use workshop_core::pack::{self, Document, Project, Recipe, Target};

#[derive(Args)]
pub struct Options {
    #[command(subcommand)]
    action: Action,
}
#[derive(Args)]
struct Save {
    /// A new JSON revision. Existing project files are never overwritten.
    #[arg(long)]
    out: PathBuf,
    /// Validate and return the proposed manifest and members without writing.
    #[arg(long)]
    dry_run: bool,
}
#[derive(Subcommand)]
enum Action {
    /// Show the supported pack targets and exact format sources.
    Targets,
    /// Start an editable project, with a unique author-owned namespace.
    Init {
        #[arg(long)]
        target: Target,
        #[arg(long)]
        namespace: String,
        #[arg(long)]
        title: String,
        #[command(flatten)]
        save: Save,
    },
    /// Add one shapeless crafting recipe. Repeat --ingredient once per occupied slot.
    Recipe {
        project: PathBuf,
        name: String,
        #[arg(long, required = true)]
        ingredient: Vec<String>,
        #[arg(long)]
        result: String,
        #[arg(long, default_value_t = 1)]
        count: u8,
        #[command(flatten)]
        save: Save,
    },
    /// Include one original native JSON document, preserving its exact UTF-8 bytes.
    Document {
        project: PathBuf,
        /// Relative archive member, e.g. data/harbor/tags/item/supplies.json.
        member: String,
        /// Explicit local JSON source. Its path stays outside the package.
        source: PathBuf,
        #[command(flatten)]
        save: Save,
    },
    /// Inspect the project manifest, planned output files and their hashes.
    Check { project: PathBuf },
    /// Emit and verify an independent .zip or .mcpack. No game launch or install.
    Build {
        project: PathBuf,
        output: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    /// Read a local pack without extraction. Optionally match every project member.
    Review {
        archive: PathBuf,
        #[arg(long)]
        target: Option<Target>,
        #[arg(long)]
        project: Option<PathBuf>,
        /// Return a failure code for any reported concern.
        #[arg(long)]
        strict: bool,
    },
}
pub fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let mut strict = false;
    let output: Value = match options.action {
        Action::Targets => json!(Target::ALL.map(Target::describe)),
        Action::Init {
            target,
            namespace,
            title,
            save,
        } => Project::new(target, namespace, title).save(&save.out, save.dry_run)?,
        Action::Recipe {
            project,
            name,
            ingredient,
            result,
            count,
            save,
        } => {
            let mut p = Project::read(&project)?;
            p.recipes.push(Recipe {
                name,
                ingredients: ingredient,
                result,
                count,
            });
            p.save(&save.out, save.dry_run)?
        }
        Action::Document {
            project,
            member,
            source,
            save,
        } => {
            let mut p = Project::read(&project)?;
            p.documents.push(Document::read(member, &source)?);
            p.save(&save.out, save.dry_run)?
        }
        Action::Check { project } => Project::read(&project)?.plan()?,
        Action::Build {
            project,
            output,
            dry_run,
        } => Project::read(&project)?.build(&output, dry_run)?,
        Action::Review {
            archive,
            target,
            project,
            strict: require_clean,
        } => {
            strict = require_clean;
            let expected = project.as_deref().map(Project::read).transpose()?;
            pack::review(&archive, target, expected.as_ref())?
        }
    };
    println!("{}", serde_json::to_string_pretty(&output)?);
    if strict && output["structure"] != "checked" {
        return Err("pack requires review, inspect the reported issues".into());
    }
    Ok(())
}
