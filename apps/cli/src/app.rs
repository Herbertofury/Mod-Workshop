use clap::{Args, Subcommand};
use mw_sdk::{
    Settings,
    library::{Derivative, Library},
    recipes::atlas,
    tools::Workstation,
};
use serde_json::json;
use std::{ffi::OsString, path::PathBuf};
#[derive(Args)]
pub struct Options {
    /// Use this library for asset handoff and conversion.
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// Inventory supported tools and pin their executable hashes on this computer.
    Scan {
        root: PathBuf,
    },
    List,
    /// Register an additional local executable for direct CLI control.
    Register {
        id: String,
        cli: PathBuf,
        #[arg(long)]
        editor: Option<PathBuf>,
        /// Require an exact previous hash to replace a custom binding.
        #[arg(long)]
        replace: Option<String>,
    },
    /// Verify executable identity and run the tool's public version/help command.
    Probe {
        id: Option<String>,
    },
    /// Pass vendor arguments through verbatim without invoking a shell. Inherits stdin/out/err.
    Run {
        id: String,
        #[arg(long)]
        cwd: Option<PathBuf>,
        #[arg(last = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    /// Launch a registered editor. Asset handoffs use a fresh, editable copy.
    Open {
        id: String,
        #[arg(long)]
        asset: Option<String>,
        #[arg(long)]
        work: Option<PathBuf>,
    },
    /// Record an explicitly selected tool output as a derivative, preserving the master.
    Collect {
        id: String,
        master: String,
        file: PathBuf,
        #[arg(long)]
        recipe: String,
        #[arg(long)]
        quality: String,
    },
    /// Show single-file conversions available for a specific verified asset.
    Recipes {
        master: String,
    },
    /// Produce a verified derivative with Workshop or a registered artist tool.
    Convert {
        master: String,
        format: String,
    },
    /// Run a fixed recipe over an explicit set of masters. Continue after an item error.
    Batch {
        format: String,
        #[arg(required = true)]
        masters: Vec<String>,
    },
    /// Pack ordered PNG originals into an immutable atlas and JSON frame map.
    Atlas {
        /// Maximum width including edge padding.
        #[arg(long, default_value_t = 2048)]
        width: u32,
        /// Repeat each edge by this many pixels on each side.
        #[arg(long, default_value_t = 2)]
        padding: u32,
        /// Check the layout and compute hashes without writing the atlas.
        #[arg(long)]
        dry_run: bool,
        #[arg(required = true)]
        masters: Vec<String>,
    },
    /// Compare a saved atlas with a fresh build from its original PNGs.
    VerifyAtlas {
        key: String,
    },
    /// Check the existing workstation manager, without applying an update.
    Updates {
        #[arg(default_value = "all")]
        tool: String,
    },
}
pub fn run(o: Options) -> Result<(), Box<dyn std::error::Error>> {
    let mut ws = Workstation::load()?;
    let lib = || Library::open(o.root.clone().unwrap_or(Settings::load()?.root));
    let out = match o.action {
        Action::Scan { root } => {
            ws = Workstation::scan(&root)?;
            ws.save()?;
            json!({"root":ws.root,"count":ws.tools.len(),"tools":ws.tools.keys().collect::<Vec<_>>()})
        }
        Action::Register {
            id,
            cli,
            editor,
            replace,
        } => {
            match (ws.tools.get(&id),replace) {
               (None,None)=>{},
               (Some(t),Some(hash)) if t.family=="custom"&&hash.eq_ignore_ascii_case(&t.sha256)=>{},
               _=>return Err("Binding changed or managed by the workstation. Verify the existing registration.".into())
            }
            ws.register(&id, "custom", &cli, editor.as_deref(), None)?;
            ws.save()?;
            json!(ws.tool(&id)?)
        }
        Action::List => json!(ws),
        Action::Probe { id } => {
            let mut rows = vec![];
            if let Some(name) = &id {
                ws.tool(name)?;
            }
            for t in ws.tools.values().filter(|t| {
                id.as_ref().is_some_and(|i| i == &t.id) || id.is_none() && t.probe.is_some()
            }) {
                let result = t.probe();
                rows.push(
                    json!({"id":t.id,"ok":result.is_ok(),"report":result.unwrap_or_else(|e|e)}),
                )
            }
            json!(rows)
        }
        Action::Run { id, args, cwd } => {
            let code = ws.run(&id, &args, &cwd.unwrap_or(std::env::current_dir()?))?;
            std::process::exit(code)
        }
        Action::Atlas{width,padding,dry_run,masters}=>json!(atlas::build(&lib()?, &masters, atlas::Options{width,padding},dry_run)?),
        Action::VerifyAtlas{key}=>json!(atlas::verify(&lib()?, &key)?),
        Action::Batch{format,masters}=>{
            let l=lib()?;
            let mut seen=std::collections::BTreeSet::new();
            let mut failed=false;
            let mut rows=vec![];
            for id in masters{
                if !seen.insert(id.clone()){continue}
                rows.push(match ws.convert(&l,&id,&format){
                    Ok(a)=>json!({"master":id,"asset":a.id,"bytes":a.bytes,"output":l.path(&a)?}),
                    Err(e)=>{failed=true;json!({"master":id,"error":e})}
                })
            }
            if failed{println!("{}",serde_json::to_string_pretty(&rows)?);return Err("One or more conversions failed".into())}
            json!(rows)
        }
        Action::Updates { tool } => {
            let args = ["plan", &tool, "--intent", "update", "--json"].map(OsString::from);
            std::process::exit(ws.run("ai-tools", &args, &ws.root)?)
        }
        Action::Open { id, asset, work } => {
            let l = lib()?;
            let work = work.unwrap_or_else(|| l.root().join("Working Files"));
            ws.open(&id, asset.as_deref().map(|a| (&l, a)), &work)?
        }
        Action::Recipes{master}=>json!(mw_sdk::recipes::supported(&lib()?.verify(&master)?).iter().map(|f|json!({"format":f,"tool":mw_sdk::recipes::provider(f),"installed":mw_sdk::recipes::installed(&ws,f)})).collect::<Vec<_>>()),
        Action::Convert { master, format } => json!(ws.convert(&lib()?, &master, &format)?),
        Action::Collect {
            id,
            master,
            file,
            recipe,
            quality,
        } => {
            let t = ws.tool(&id)?;
            let _ = t.checked(false)?;
            let l = lib()?;
            let a = l.verify(&master)?;
            json!(l.attach_derivative(
                &file,
                Derivative {
                    original_id: master,
                    original_sha256: a.sha256,
                    target: t.id.clone(),
                    target_version: t.sha256.clone(),
                    recipe,
                    quality_changes: quality
                }
            )?)
        }
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
