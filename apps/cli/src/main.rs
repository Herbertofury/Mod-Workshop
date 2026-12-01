use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::ExitCode};
use workshop_core::{profile::Profile, vault::Vault};
mod browser;
mod catalog;
mod tool_lab;
#[derive(Parser)] #[command(version,about="Mod Workshop native authoring foundation")]
struct Args { #[arg(long,global=true,default_value=".mw-vault")] vault:PathBuf, #[command(subcommand)] command:Command }
#[derive(Subcommand)] enum Command { Profiles, Asset { #[command(subcommand)] action:Asset }, Browser { #[command(subcommand)] action:browser::BrowserAction }, Catalog { #[command(subcommand)] action:catalog::CatalogAction }, Tools { #[command(subcommand)] action:tool_lab::ToolAction } }
#[derive(Subcommand)] enum Asset {
    Import { path:PathBuf, #[arg(long)] origin:String, #[arg(long)] rights:String },
    List,
    Verify { id:String, #[arg(long)] variant:bool },
    AttachVariant { original_id:String, path:PathBuf, #[arg(long)] target:Profile, #[arg(long)] target_version:String, #[arg(long)] recipe:String, #[arg(long)] quality_changes:String },
    Restore { id:String, destination:PathBuf },
}
fn run()->Result<(),Box<dyn std::error::Error>>{
    let args=Args::parse();
    let action=match args.command {
        Command::Profiles => {println!("{}",serde_json::to_string_pretty(&Profile::ALL.iter().map(|p|p.id()).collect::<Vec<_>>())?);return Ok(())}
        Command::Browser{action} => return browser::run(action),
        Command::Catalog{action} => return catalog::run(action),
        Command::Tools{action} => return tool_lab::run(action),
        Command::Asset{action} => action,
    };
    let v=Vault::open(args.vault)?;
    let out=match action {
        Asset::Import{path,origin,rights}=>serde_json::to_value(v.import(&path,origin,rights)?)?,
        Asset::List=>serde_json::to_value(v.list_originals()?)?,
        Asset::Verify{id,variant:true}=>serde_json::to_value(v.verify_variant(&id)?)?,
        Asset::Verify{id,variant:false}=>serde_json::to_value(v.verify_original(&id)?)?,
        Asset::AttachVariant{original_id,path,target,target_version,recipe,quality_changes}=>serde_json::to_value(v.attach_variant(&original_id,&path,target,target_version,recipe,quality_changes)?)?,
        Asset::Restore{id,destination}=>{v.restore_original(&id,&destination)?;serde_json::json!({"restored":destination,"original_id":id})}
    };println!("{}",serde_json::to_string_pretty(&out)?);Ok(())
}
fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("{}",serde_json::json!({"error":e.to_string()}));ExitCode::FAILURE}}}
