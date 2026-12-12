//! Local scene authoring. All edits use the same transactional Editor as the native and WASM hosts.
use clap::{Args, Subcommand};
use mw_scene::{Body, Command, Editor, Id, Input, Kind, Scene, Simulation, Vec3};
use mw_sdk::library::{Library, ProjectManifest};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Args)]
pub struct Options {
    /// Use this library instead of the active library.
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Create a new JSON map. Existing files are protected.
    New {
        map: PathBuf,
        #[arg(long, default_value = "Untitled")]
        name: String,
        #[arg(long)]
        harbor: bool,
    },
    /// Inspect the complete authored document.
    Show {
        map: PathBuf,
    },
    /// Validate the scene, optionally checking library hashes and simulation compatibility.
    Validate {
        map: PathBuf,
        #[arg(long)]
        assets: bool,
        #[arg(long)]
        play: bool,
    },
    /// Insert a verified library item pinned to its SHA-256.
    Place {
        map: PathBuf,
        asset_id: String,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        location: Location,
    },
    /// Add a primitive, light, spawn point, group, camera, terrain or objective.
    Add {
        map: PathBuf,
        #[arg(value_parser=["box","light","spawn","group","camera","terrain","objective"])]
        kind: String,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        location: Location,
    },
    /// Change a node. Use --parent 0 to return it to the root.
    Set {
        map: PathBuf,
        id: Id,
        #[command(flatten)]
        values: Properties,
    },
    Remove {
        map: PathBuf,
        id: Id,
    },
    Duplicate {
        map: PathBuf,
        id: Id,
        #[command(flatten)]
        location: Location,
    },
    /// Save a subtree as a reusable prefab.
    Prefab {
        map: PathBuf,
        id: Id,
        out: PathBuf,
    },
    /// Insert a prefab, remapping all node IDs.
    Instantiate {
        map: PathBuf,
        prefab: PathBuf,
        #[command(flatten)]
        location: Location,
    },
    /// Apply a JSON command or command array in one undo step. Use - for stdin.
    Apply {
        map: PathBuf,
        commands: PathBuf,
    },
    Undo {
        map: PathBuf,
    },
    Redo {
        map: PathBuf,
    },
    /// Run 60 Hz physics without editing the source. Movement uses the X and Z axes.
    Play {
        map: PathBuf,
        #[arg(long, default_value_t = 120)]
        steps: u64,
        #[arg(long, num_args = 2, allow_negative_numbers = true)]
        movement: Vec<f32>,
        #[arg(long)]
        jump: bool,
    },
    /// Preview the redistribution checks, files and credits before exporting.
    Plan {
        map: PathBuf,
    },
    /// Package the map and scoped assets in a fresh folder, or make a private no-copy reference.
    Export {
        map: PathBuf,
        out: PathBuf,
        #[arg(long)]
        reference: bool,
    },
    /// Package a playable WebAssembly + PixiJS site, including the embedded map editor.
    Web {
        map: PathBuf,
        out: PathBuf,
        /// The runtime produced by crates/scene/web/build.ps1.
        #[arg(long)]
        runtime: Option<PathBuf>,
    },
    /// Serve a verified web package on IPv4 loopback until interrupted.
    Serve {
        package: PathBuf,
        /// Optional local Free Roam runtime directory, checked against the qualified revision.
        #[arg(long)]
        inta: Option<PathBuf>,
        /// Zero chooses an available ephemeral port.
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Send a local HTTP probe, print the result and exit.
        #[arg(long)]
        check: bool,
    },
}

#[derive(Args)]
struct Location {
    /// Local X Y Z in metres, or a relative offset for copies.
    #[arg(long, num_args = 3, allow_negative_numbers = true)]
    at: Vec<f32>,
}
impl Location {
    fn value(&self) -> Vec3 {
        self.at.as_slice().try_into().unwrap_or([0.; 3])
    }
}

#[derive(Args)]
struct Properties {
    #[arg(long)]
    name: Option<String>,
    #[arg(long, num_args = 3, allow_negative_numbers = true)]
    at: Option<Vec<f32>>,
    #[arg(long, num_args = 3, allow_negative_numbers = true)]
    rotate: Option<Vec<f32>>,
    #[arg(long, num_args = 3)]
    scale: Option<Vec<f32>>,
    #[arg(long)]
    snap: Option<f32>,
    #[arg(long)]
    parent: Option<Id>,
    #[arg(long, requires = "parent")]
    keep_world: bool,
    #[arg(long, num_args = 3, allow_negative_numbers = true)]
    velocity: Option<Vec<f32>>,
    #[arg(long,value_parser=["none","fixed","dynamic"])]
    body: Option<String>,
    #[arg(long, num_args = 4)]
    color: Option<Vec<u8>>,
    #[arg(long,action=clap::ArgAction::Set)]
    visible: Option<bool>,
    #[arg(long,action=clap::ArgAction::Set)]
    locked: Option<bool>,
}
impl Properties {
    fn commands(self, scene: &Scene, id: Id) -> Result<Vec<Command>> {
        let mut changes = Vec::new();
        let mut transform = scene.node(id).ok_or("Unknown node")?.transform;
        if self.locked == Some(false) {
            changes.push(Command::Lock { id, locked: false });
        }
        if self.at.is_some() || self.rotate.is_some() || self.scale.is_some() || self.snap.is_some()
        {
            if let Some(v) = self.at {
                transform.position = v.as_slice().try_into()?;
            }
            if let Some(v) = self.rotate {
                transform.rotation = v.as_slice().try_into()?;
            }
            if let Some(v) = self.scale {
                transform.scale = v.as_slice().try_into()?;
            }
            if let Some(step) = self.snap {
                transform = transform.snapped(step)?;
            }
            changes.push(Command::Transform { id, transform });
        }
        if let Some(parent) = self.parent {
            changes.push(Command::Reparent {
                id,
                parent: (parent != 0).then_some(parent),
                keep_world: self.keep_world,
            });
        }
        if let Some(name) = self.name {
            changes.push(Command::Rename { id, name });
        }
        if let Some(visible) = self.visible {
            changes.push(Command::Visibility { id, visible });
        }
        if let Some(v) = self.color {
            changes.push(Command::Color {
                id,
                color: v.as_slice().try_into()?,
            });
        }
        if let Some(v) = self.velocity {
            changes.push(Command::Velocity {
                id,
                velocity: v.as_slice().try_into()?,
            });
        }
        if let Some(v) = self.body {
            let body: Body = serde_json::from_value(json!(v))?;
            changes.push(Command::Body { id, body });
        }
        if self.locked == Some(true) {
            changes.push(Command::Lock { id, locked: true });
        }
        if changes.is_empty() {
            return Err("Select at least one property".into());
        }
        Ok(changes)
    }
}

fn open_library(root: Option<PathBuf>) -> Result<Library> {
    let path = if let Some(root) = root {
        root
    } else {
        mw_sdk::Settings::load()?.root
    };
    if !path.is_dir() {
        return Err("Select an existing library with --root".into());
    }
    Ok(Library::open(path)?)
}
fn check_pins(library: &Library, scene: &Scene) -> Result<Vec<String>> {
    let pins: BTreeMap<_, _> = scene
        .nodes
        .iter()
        .filter_map(|n| n.asset_id.as_ref().zip(n.sha256.as_ref()))
        .collect();
    for (id, hash) in &pins {
        if library.verify(id)?.sha256 != hash.as_str() {
            return Err(format!("Asset {id} changed since placement").into());
        }
    }
    Ok(pins.into_keys().cloned().collect())
}

fn read(path: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() {
        return Err("Expected a regular file".into());
    }
    Ok(fs::read_to_string(path)?)
}
fn load(path: &Path) -> Result<Scene> {
    Ok(Scene::from_json(&read(path)?)?)
}
fn directory(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}
fn staged(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile> {
    let folder = directory(path);
    fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}
fn create(path: &Path, scene: &Scene) -> Result<Value> {
    staged(path, scene.to_json()?.as_bytes())?.persist_noclobber(path)?;
    Ok(summary(path, scene))
}
fn summary(path: &Path, scene: &Scene) -> Value {
    json!({"status":"success","map":path,"name":scene.name,"nodes":scene.nodes.len(),"asset_ids":scene.asset_ids()})
}
fn checksum(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn history_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".mw-history.json");
    PathBuf::from(name)
}

/// Keep project files portable and keep CLI undo state in an adjacent, digest-bound sidecar.
fn edit(path: &Path, run: impl FnOnce(&mut Editor) -> Result<Option<Id>>) -> Result<Value> {
    let original = read(path)?;
    let scene = Scene::from_json(&original)?;
    let sidecar = history_path(path);
    let old_history = sidecar.try_exists()?.then(|| read(&sidecar)).transpose()?;
    let mut resumed = None;
    if let Some(raw) = &old_history {
        let saved: Value = serde_json::from_str(raw)?;
        if saved["schema"] != "mw-scene-history/1"
            || !saved["sha256"].is_string()
            || !saved["history"].is_object()
        {
            return Err(
                "The adjacent history file is unrecognized. Move it before saving edits.".into(),
            );
        }
        if saved["sha256"] == checksum(&original) {
            resumed = Some(Editor::resume(
                scene.clone(),
                &saved["history"].to_string(),
            )?);
        }
    }
    let reset = old_history.is_some() && resumed.is_none();
    let mut e = match resumed {
        Some(editor) => editor,
        None => Editor::new(scene)?,
    };
    let id = run(&mut e)?;
    let next = e.scene().to_json()?;
    let history: Value = serde_json::from_str(&e.history_json()?)?;
    let doc = json!({"schema":"mw-scene-history/1","sha256":checksum(&next),"history":history});
    let changed = staged(path, next.as_bytes())?;
    let saved = staged(&sidecar, &serde_json::to_vec(&doc)?)?;
    // A fixed, exclusively created sibling serializes CLI writers. Windows cannot replace
    // an open, locked destination. The guard is removed on return, including all errors.
    let _guard = tempfile::Builder::new()
        .prefix(path.file_name().ok_or("Missing map filename")?)
        .suffix(".mw-writing")
        .rand_bytes(0)
        .tempfile_in(directory(path))?;
    if read(path)? != original
        || sidecar.try_exists()?.then(|| read(&sidecar)).transpose()? != old_history
    {
        return Err("The scene changed on disk. Reopen and retry.".into());
    }
    changed.persist(path)?;
    let result = if old_history.is_some() {
        saved.persist(&sidecar)
    } else {
        saved.persist_noclobber(&sidecar)
    };
    result.map_err(|e| format!("Map saved. History could not be saved. {e}"))?;
    let mut result = summary(path, e.scene());
    result["node_id"] = json!(id);
    result["undo"] = json!(e.can_undo());
    result["redo"] = json!(e.can_redo());
    result["history_reset"] = json!(reset);
    Ok(result)
}

fn package(scene: &Scene, out: &Path, root: Option<PathBuf>, reference: bool) -> Result<Value> {
    let ids = scene.asset_ids();
    if ids.is_empty() {
        if out.try_exists()? {
            return Err("Choose a fresh destination folder".into());
        }
        fs::create_dir_all(directory(out))?;
        let tmp = tempfile::Builder::new()
            .prefix(".mw-map-")
            .tempdir_in(directory(out))?;
        let manifest = ProjectManifest {
            schema: 1,
            project: scene.name.clone(),
            mode: if reference { "reference" } else { "package" }.into(),
            assets: vec![],
        };
        create(&tmp.path().join("scene.json"), scene)?;
        fs::write(
            tmp.path().join("assets.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        fs::write(tmp.path().join("CREDITS.txt"), [])?;
        if out.try_exists()? {
            return Err("Destination appeared while packaging".into());
        }
        fs::rename(tmp.path(), out)?;
    } else {
        let lib = open_library(root)?;
        check_pins(&lib, scene)?;
        lib.export_document(
            &ids,
            out,
            &scene.name,
            reference,
            "scene.json",
            &serde_json::to_value(scene)?,
        )?;
    }
    Ok(
        json!({"status":"success","map":out.join("scene.json"),"manifest":out.join("assets.json"),
        "credits":out.join("CREDITS.txt"),"reference":reference,"asset_ids":ids}),
    )
}

fn locate_runtime(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(path);
    }
    let exe = std::env::current_exe()?;
    let installed = directory(&exe).join("mw-scene-web");
    if installed.join("runtime.json").try_exists()? {
        return Ok(installed);
    }
    let dev = PathBuf::from("target/mw-scene-web");
    if dev.join("runtime.json").try_exists()? {
        return Ok(dev);
    }
    Ok(directory(directory(&exe)).join("mw-scene-web"))
}
fn web_package(scene: &Scene, out: &Path, root: Option<PathBuf>, runtime: &Path) -> Result<Value> {
    if out.try_exists()? {
        return Err("Choose a fresh destination folder".into());
    }
    Simulation::new(scene)?;
    let snapshot = mw_scene::host::Snapshot::runtime(runtime, option_env!("MW_WEB_SHA256"))
        .map_err(|e| {
            format!("Check the web runtime or run crates/scene/web/build.ps1 first. {e}")
        })?;
    fs::create_dir_all(directory(out))?;
    let tmp = tempfile::Builder::new()
        .prefix(".mw-game-")
        .tempdir_in(directory(out))?;
    let game = tmp.path().join("game");
    package(scene, &game, root, false)?;
    for (name, contents) in snapshot.runtime_files() {
        let mut file = fs::File::create_new(game.join(name))?;
        file.write_all(contents)?;
        file.sync_all()?;
    }
    if out.try_exists()? {
        return Err("Destination appeared while packaging".into());
    }
    fs::rename(game, out)?;
    Ok(
        json!({"status":"success","entry":out.join("index.html"),"map":out.join("scene.json"),
        "assets":out.join("assets.json"),"preview":["node",out.join("preview.mjs")]}),
    )
}

fn execute(o: Options) -> Result<Value> {
    use Action::*;
    match o.action {
        New { map, name, harbor } => {
            let scene = if harbor {
                Scene::harbor(name)?
            } else {
                Scene::new(name)
            };
            create(&map, &scene)
        }
        Show { map } => Ok(serde_json::to_value(load(&map)?)?),
        Validate { map, assets, play } => {
            let scene = load(&map)?;
            if assets && !scene.asset_ids().is_empty() {
                check_pins(&open_library(o.root)?, &scene)?;
            }
            if play {
                Simulation::new(&scene)?;
            }
            let mut result = summary(&map, &scene);
            result["assets_checked"] = json!(assets);
            result["play_checked"] = json!(play);
            Ok(result)
        }
        Place {
            map,
            asset_id,
            name,
            location,
        } => {
            let asset = open_library(o.root)?.verify(&asset_id)?;
            edit(&map, |e| {
                Ok(Some(e.place(
                    name.as_deref().unwrap_or(&asset.name),
                    &asset.id,
                    &asset.sha256,
                    location.value(),
                )?))
            })
        }
        Add {
            map,
            kind,
            name,
            location,
        } => {
            let parsed: Kind = serde_json::from_value(json!(kind))?;
            edit(&map, |e| {
                Ok(Some(e.add(
                    parsed,
                    name.as_deref().unwrap_or(&kind),
                    location.value(),
                )?))
            })
        }
        Set { map, id, values } => edit(&map, |e| {
            e.apply_many(values.commands(e.scene(), id)?)?;
            Ok(Some(id))
        }),
        Remove { map, id } => edit(&map, |e| {
            e.remove(id)?;
            Ok(None)
        }),
        Duplicate { map, id, location } => {
            edit(&map, |e| Ok(Some(e.duplicate(id, location.value())?)))
        }
        Prefab { map, id, out } => create(&out, &load(&map)?.prefab(id)?),
        Instantiate {
            map,
            prefab,
            location,
        } => edit(&map, |e| {
            let id = e.scene().next_id;
            e.apply(Command::Instantiate {
                prefab: load(&prefab)?,
                offset: location.value(),
            })?;
            Ok(Some(id))
        }),
        Apply { map, commands } => {
            let raw = if commands == Path::new("-") {
                let mut text = String::new();
                io::stdin().read_to_string(&mut text)?;
                text
            } else {
                read(&commands)?
            };
            edit(&map, |e| {
                e.apply_many(Command::batch(&raw)?)?;
                Ok(None)
            })
        }
        Undo { map } => edit(&map, |e| {
            if e.undo() {
                Ok(None)
            } else {
                Err("No matching undo history".into())
            }
        }),
        Redo { map } => edit(&map, |e| {
            if e.redo() {
                Ok(None)
            } else {
                Err("No matching redo history".into())
            }
        }),
        Play {
            map,
            steps,
            movement,
            jump,
        } => {
            let mut sim = Simulation::new(&load(&map)?)?;
            let movement = movement.as_slice().try_into().unwrap_or([0.; 2]);
            for i in 0..steps {
                sim.step(Input {
                    movement,
                    jump: jump && i == 0,
                })?;
            }
            Ok(
                json!({"status":"success","ticks":sim.tick(),"hz":Simulation::HZ,
                "player":sim.player_id(),"completed":sim.completed(),"snapshot":sim.snapshot()?}),
            )
        }
        Plan { map } => {
            let scene = load(&map)?;
            if scene.asset_ids().is_empty() {
                return Ok(json!({"schema":1,"project":scene.name,"mode":"package","assets":[]}));
            }
            let lib = open_library(o.root)?;
            let ids = check_pins(&lib, &scene)?;
            Ok(serde_json::to_value(lib.plan_export(&ids, &scene.name)?)?)
        }
        Export {
            map,
            out,
            reference,
        } => package(&load(&map)?, &out, o.root, reference),
        Web { map, out, runtime } => {
            web_package(&load(&map)?, &out, o.root, &locate_runtime(runtime)?)
        }
        Serve {
            package,
            inta,
            port,
            check,
        } => {
            let mut site = mw_scene::host::Snapshot::open(&package, option_env!("MW_WEB_SHA256"))?;
            if let Some(runtime) = inta.as_deref() {
                site = site.with_free_roam(runtime)?;
            }
            let server = site.bind(port)?;
            let report = json!({"schema":"mw-scene-preview/1","status":if check{"checked"}else{"listening"},
                "url":server.url(),"files":server.snapshot().file_count(),"bytes":server.snapshot().total_bytes(),
                "host":if inta.is_some(){"free_roam"}else{"standalone"}});
            if check {
                server.check()?;
            } else {
                println!("{}", serde_json::to_string(&report)?);
                io::stdout().flush()?;
                server.run()?;
            }
            Ok(report)
        }
    }
}

pub fn run(o: Options) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&execute(o)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use mw_sdk::library::Source;
    #[derive(Parser)]
    struct Args {
        #[command(flatten)]
        options: Options,
    }
    fn invoke(args: &[&str]) -> Result<Value> {
        let parsed = Args::try_parse_from(std::iter::once("scene").chain(args.iter().copied()))?;
        execute(parsed.options)
    }
    fn dir() -> tempfile::TempDir {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("target/mw-scene-tests");
        fs::create_dir_all(&folder).unwrap();
        tempfile::tempdir_in(folder).unwrap()
    }

    #[test]
    fn edit_undo_and_recover_external_edits() -> Result<()> {
        let dir = dir();
        let map = dir.path().join("map.json");
        let path = map.to_str().unwrap();
        invoke(&["new", path, "--name", "Home"])?;
        assert!(invoke(&["new", path]).is_err());
        let id = invoke(&["add", path, "box", "--at", "-1", "2", "3"])?;
        assert_eq!(id["node_id"], 1);
        invoke(&[
            "set", path, "1", "--at", "4.1", "2", "4", "--snap", "0.5", "--locked", "true",
            "--color", "0", "2", "1", "255",
        ])?;
        assert_eq!(load(&map)?.nodes[0].transform.position, [4., 2., 4.]);
        assert!(invoke(&["remove", path, "1"]).is_err());
        invoke(&["undo", path])?;
        assert_eq!(load(&map)?.nodes[0].transform.position, [-1., 2., 3.]);
        invoke(&["redo", path])?;
        assert_eq!(load(&map)?.nodes[0].color, [0, 2, 1, 255]);
        let mut s = load(&map)?;
        s.name = "Another project".into();
        fs::write(&map, s.to_json()?)?;
        assert!(invoke(&["undo", path]).is_err());
        let result = invoke(&["add", path, "group"])?;
        assert_eq!(result["history_reset"], true);
        fs::write(history_path(&map), "other file")?;
        assert!(invoke(&["add", path, "box"]).is_err());
        assert_eq!(fs::read_to_string(history_path(&map))?, "other file");
        assert_eq!(load(&map)?.nodes.len(), 2);
        Ok(())
    }

    #[test]
    fn export_pins_credits_private_references_and_master_integrity() -> Result<()> {
        let dir = dir();
        let root = dir.path().join("Assets");
        let map = dir.path().join("scene.json");
        let out = dir.path().join("package");
        let lib = Library::open(&root)?;
        let input = dir.path().join("Marker.obj");
        let sample = "v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 3\n";
        fs::write(&input, sample)?;
        let asset = lib.import(
            &input,
            Source {
                creator: "Oak Studio".into(),
                license: "CC0-1.0".into(),
                ..Default::default()
            },
        )?;
        let path = map.to_str().unwrap();
        let r = root.to_str().unwrap();
        invoke(&["new", path, "--name", "Signal", "--harbor"])?;
        let original = read(&map)?;
        let result = invoke(&["play", path, "--steps", "90", "--movement", "1", "0"])?;
        assert_eq!(result["ticks"], 90);
        assert_eq!(read(&map)?, original);
        invoke(&["place", path, &asset.id, "--at", "1", "0", "5", "--root", r])?;
        invoke(&["validate", path, "--assets", "--play", "--root", r])?;
        let plan = invoke(&["plan", path, "--root", r])?;
        assert_eq!(plan["assets"][0]["id"], asset.id);
        invoke(&["export", path, out.to_str().unwrap(), "--root", r])?;
        assert_eq!(load(&out.join("scene.json"))?, load(&map)?);
        assert_eq!(
            fs::read_to_string(out.join(plan["assets"][0]["path"].as_str().unwrap()))?,
            sample
        );
        assert!(read(&out.join("CREDITS.txt"))?.contains("Oak Studio"));
        assert!(lib.get(&asset.id)?.projects.contains(&"Signal".to_owned()));
        assert!(!history_path(&out.join("scene.json")).exists());
        assert!(!read(&out.join("assets.json"))?.contains("target"));
        assert_eq!(fs::read_to_string(&input)?, sample);
        let mut mismatch = load(&map)?;
        mismatch.nodes.last_mut().unwrap().sha256 = Some("f".repeat(64));
        let bad = dir.path().join("bad");
        assert!(package(&mismatch, &bad, Some(root.clone()), false).is_err());
        assert!(!bad.exists());
        let private = lib.import(&input, Source::default())?;
        invoke(&["place", path, &private.id, "--root", r])?;
        assert!(invoke(&["plan", path, "--root", r]).is_err());
        assert!(package(&load(&map)?, &bad, Some(root.clone()), false).is_err());
        assert!(!bad.exists());
        package(&load(&map)?, &bad, Some(root), true)?;
        assert_eq!(lib.resolve(&bad.join("assets.json"))?.len(), 2);
        assert!(!bad.join("assets").exists());
        Ok(())
    }

    #[test]
    fn prefab_export_and_creditempty_project() -> Result<()> {
        let dir = dir();
        let map = dir.path().join("draft.json");
        let prefab = dir.path().join("fixture.json");
        let package = dir.path().join("package");
        let path = map.to_str().unwrap();
        let fixture = prefab.to_str().unwrap();
        invoke(&["new", path])?;
        invoke(&["add", path, "group"])?;
        invoke(&["add", path, "light"])?;
        invoke(&["set", path, "2", "--parent", "1", "--keep-world"])?;
        invoke(&["prefab", path, "1", fixture])?;
        invoke(&["instantiate", path, fixture, "--at", "2", "3", "1"])?;
        assert_eq!(load(&map)?.world_transform(4)?.position, [2., 3., 1.]);
        invoke(&["export", path, package.to_str().unwrap()])?;
        assert!(package.join("CREDITS.txt").exists());
        assert!(invoke(&["export", path, package.to_str().unwrap()]).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires a verified MW_SCENE_WEB build"]
    fn serve_verifies_runtime_map_and_assets() -> Result<()> {
        let runtime = PathBuf::from(std::env::var_os("MW_SCENE_WEB").ok_or("Set MW_SCENE_WEB")?);
        let dir = dir();
        let root = dir.path().join("library");
        let lib = Library::open(&root)?;
        let original = dir.path().join("fixture.txt");
        fs::write(&original, b"Workshop preview test")?;
        let a = lib.import(
            &original,
            Source {
                license: "CC0-1.0".into(),
                ..Default::default()
            },
        )?;
        let mut editor = Editor::new(Scene::new("Preview test"))?;
        editor.place("Example", &a.id, &a.sha256, [1., 2., 3.])?;
        let out = dir.path().join("play");
        web_package(editor.scene(), &out, Some(root), &runtime)?;
        fs::write(out.join("not-listed.md"), b"unlisted bytes")?;
        let path = out.to_str().unwrap();
        let check = || invoke(&["serve", path, "--check"]);
        let receipt = check()?;
        assert_eq!(receipt["status"], "checked");
        assert_eq!(receipt["files"], mw_scene::host::Snapshot::runtime(&runtime,None)?.file_count()+4);
        assert!(
            receipt["url"]
                .as_str()
                .unwrap()
                .starts_with("http://127.0.0.1:")
        );
        assert!(invoke(&["serve", path, "--check", "--inta", path]).is_err());
        let snapshot = mw_scene::host::Snapshot::open(&out, None)?;
        let asset = out.join("assets").join(a.id).join("fixture.txt");
        fs::write(&asset, b"Changed")?;
        assert!(check().is_err());
        snapshot.bind(0)?.check()?;
        fs::copy(&original, &asset)?;
        fs::write(
            out.join("scene.json"),
            Scene::new("Other project").to_json()?,
        )?;
        assert!(check().is_err());
        fs::write(out.join("scene.json"), editor.scene().to_json()?)?;
        check()?;
        fs::write(out.join("adapter.mjs"), b"unexpected")?;
        assert!(check().is_err());
        Ok(())
    }
}
