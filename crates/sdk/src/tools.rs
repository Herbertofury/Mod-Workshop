//! Workstation bindings are private to the current machine. The public API exposes
//! typed operations, never a shell, a network listener or an agent-accessible eval.
use super::*;
use library::Derivative;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
#[derive(Default, Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Workstation {
    pub root: PathBuf,
    pub tools: BTreeMap<String, Tool>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Tool {
    pub id: String,
    pub family: String,
    pub cli: PathBuf,
    pub gui: Option<PathBuf>,
    pub sha256: String,
    pub gui_sha256: Option<String>,
    pub probe: Option<String>,
}
fn digest(path: &Path) -> Result<String> {
    let mut h = Sha256::new();
    io::copy(&mut fs::File::open(path).map_err(msg)?, &mut h).map_err(msg)?;
    Ok(format!("{:x}", h.finalize()))
}
pub fn app_command(path: &Path) -> Command {
    let cmd = Command::new(path);
    #[cfg(windows)]
    let cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = cmd;
        c.creation_flags(0x08000000);
        c
    };
    cmd
}
fn dirs(root: &Path) -> Vec<PathBuf> {
    let mut list = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| d.file_type().is_ok_and(|t| t.is_dir()))
        .map(|d| d.path())
        .collect::<Vec<_>>();
    list.sort_by_key(|d| {
        std::cmp::Reverse(
            d.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .split('.')
                .map(|s| s.parse::<u32>().unwrap_or(0))
                .collect::<Vec<_>>(),
        )
    });
    list
}
impl Tool {
    pub fn accepts(&self, ext: &str) -> bool {
        self.gui.is_some()
            && match self.id.as_str() {
                "blender" | "blender-alpha" => matches!(
                    ext,
                    "blend" | "glb" | "gltf" | "obj" | "fbx" | "stl" | "ply"
                ),
                "audacity" => matches!(ext, "wav" | "ogg" | "flac" | "mp3" | "aiff"),
                "krita" | "photocraft" => {
                    matches!(
                        ext,
                        "png"
                            | "jpg"
                            | "jpeg"
                            | "tga"
                            | "bmp"
                            | "webp"
                            | "tiff"
                            | "tif"
                            | "exr"
                            | "psd"
                    ) || self.id == "photocraft" && ext == "pcraft"
                }
                "meshlab" | "instant-meshes" => matches!(ext, "obj" | "ply" | "stl" | "off"),
                "blockbench" => matches!(ext, "bbmodel" | "obj" | "gltf" | "glb"),
                "freecad" => matches!(ext, "stl" | "step" | "iges" | "obj"),
                "texturecraft" => ext == "tcraft",
                _ => false,
            }
    }
    pub fn checked(&self, gui: bool) -> Result<PathBuf> {
        let (p, hash) = if gui {
            (
                self.gui.as_ref().ok_or("Tool has no registered editor")?,
                self.gui_sha256.as_deref().ok_or("No editor identity")?,
            )
        } else {
            (&self.cli, self.sha256.as_str())
        };
        if !p.is_absolute() || !p.is_file() || digest(p)? != hash {
            return Err(format!(
                "{} changed or is missing. Review and rescan the workstation.",
                self.id
            ));
        }
        Ok(p.clone())
    }
    pub fn probe(&self) -> Result<String> {
        let arg = self
            .probe
            .as_ref()
            .ok_or("No automatic probe for this application")?;
        let p = self.checked(false)?;
        let dir = tempfile::tempdir_in(config()).map_err(msg)?;
        let report = dir.path().join("report.txt");
        let out = fs::File::create_new(&report).map_err(msg)?;
        let mut child = app_command(&p)
            .arg(arg)
            .current_dir(dir.path())
            .stdin(Stdio::null())
            .stderr(out.try_clone().map_err(msg)?)
            .stdout(out)
            .spawn()
            .and_then(worker::supervise)
            .map_err(msg)?;
        let start = Instant::now();
        loop {
            if let Some(code) = child.try_wait().map_err(msg)? {
                if !code.success() {
                    return Err(format!("{} returned {code}", self.id));
                }
                break;
            }
            if start.elapsed() > Duration::from_secs(15) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Probe timed out".into());
            }
            std::thread::sleep(Duration::from_millis(30))
        }
        use std::io::Read;
        let mut buf = Vec::new();
        fs::File::open(report)
            .map_err(msg)?
            .take(4096)
            .read_to_end(&mut buf)
            .map_err(msg)?;
        Ok(String::from_utf8_lossy(&buf)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .take(3)
            .collect::<Vec<_>>()
            .join(" "))
    }
}
impl Workstation {
    fn file() -> PathBuf {
        config().join("workstation.json")
    }
    pub fn load() -> Result<Self> {
        let f = Self::file();
        if !f.exists() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&fs::read(f).map_err(msg)?).map_err(msg)
    }
    pub fn save(&self) -> Result<()> {
        save_json(&Self::file(), self).map_err(msg)
    }
    pub fn tool(&self, id: &str) -> Result<&Tool> {
        self.tools
            .get(id)
            .ok_or_else(|| format!("No verified path for {id}. Use mw app scan or register."))
    }
    pub fn register(
        &mut self,
        id: &str,
        family: &str,
        cli: &Path,
        gui: Option<&Path>,
        probe: Option<&str>,
    ) -> Result<()> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err("Bad tool name".into());
        }
        for exe in std::iter::once(cli).chain(gui) {
            if !exe.is_file()
                || !exe
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            {
                return Err(format!(
                    "Expected a Windows executable at {}",
                    exe.display()
                ));
            }
        }
        let sha256 = digest(cli)?;
        let gui_sha256 = gui
            .map(|g| {
                if g == cli {
                    Ok(sha256.clone())
                } else {
                    digest(g)
                }
            })
            .transpose()?;
        self.tools.insert(
            id.to_string(),
            Tool {
                id: id.into(),
                family: family.into(),
                cli: std::path::absolute(cli).map_err(msg)?,
                gui: gui.map(std::path::absolute).transpose().map_err(msg)?,
                sha256,
                gui_sha256,
                probe: probe.map(String::from),
            },
        );
        Ok(())
    }
    pub fn scan(root: &Path) -> Result<Self> {
        let root = std::path::absolute(root).map_err(msg)?;
        let apps = root.join("Apps");
        if !apps.is_dir() {
            return Err("Select the workstation root containing Apps".into());
        }
        let mut ws = Self {
            root: root.clone(),
            ..Default::default()
        };
        for (id, path, gui, probe) in [
            ("blockbench", "Blockbench/Blockbench.exe", "same", ""),
            ("krita", "Krita/bin/krita.exe", "same", ""),
            (
                "freecad",
                "FreeCAD/bin/freecadcmd.exe",
                "FreeCAD/bin/freecad.exe",
                "",
            ),
            ("audacity", "Audacity/bin/Audacity4.exe", "same", ""),
            ("meshlab", "MeshLab/meshlab.exe", "same", ""),
            (
                "instant-meshes",
                "Instant Meshes/Instant Meshes.exe",
                "same",
                "",
            ),
            ("libreterrain", "LibreTerrain/LibreTerrain.exe", "same", ""),
            (
                "material-maker",
                "Material Maker/material_maker.exe",
                "same",
                "",
            ),
            (
                "material-painter",
                "Material Painter/MaterialPainter.exe",
                "same",
                "",
            ),
            ("unity", "Unity/CLI/unity.exe", "", "--version"),
            ("ollama", "Ollama/ollama.exe", "", ""),
        ] {
            let p = apps.join(path);
            if p.is_file() {
                let g = match gui {
                    "" => None,
                    "same" => Some(p.clone()),
                    x => Some(apps.join(x)),
                };
                ws.register(
                    id,
                    "creative",
                    &p,
                    g.as_deref().filter(|p| p.is_file()),
                    (!probe.is_empty()).then_some(probe),
                )?
            }
        }
        let updater = root.join("Tools/Updates/ai-tools.exe");
        if updater.is_file() {
            ws.register("ai-tools", "maintenance", &updater, None, Some("list"))?
        }
        for id in [
            "sculta",
            "sculta-cad",
            "sculta-print",
            "rootcause",
            "bonedry",
            "jolteon",
            "hullyeah",
        ] {
            let p = apps.join(format!("Native 3D/bin/{id}.exe"));
            if p.is_file() {
                ws.register(
                    id,
                    "native-3d",
                    &p,
                    None,
                    if id.starts_with("sculta-") {
                        None
                    } else {
                        Some("spec")
                    },
                )?
            }
        }
        for id in [
            "anicraft",
            "cadcraft",
            "craft-anything",
            "deckcraft",
            "designcraft",
            "effectcraft",
            "figcraft",
            "filmcraft",
            "gridcraft",
            "lightcraft",
            "materialcraft",
            "pdfcraft",
            "photocraft",
            "soundcraft",
            "texturecraft",
            "vectorcraft",
            "wordcraft",
        ] {
            let dir = apps.join("ArtCraft").join(id);
            let p = dir.join(format!("{id}-cli.exe"));
            let gui = dir.join(format!("{id}.exe"));
            if p.is_file() {
                ws.register(
                    id,
                    "artcraft",
                    &p,
                    gui.is_file().then_some(gui.as_path()),
                    Some("--help"),
                )?
            }
        }
        for (id, folder, exe, gui) in [
            ("blender", "Blender/Stable", "blender.exe", "blender.exe"),
            (
                "blender-alpha",
                "Blender/Alpha",
                "blender.exe",
                "blender.exe",
            ),
            (
                "designos",
                "DesignOS",
                "designos.exe",
                "designos-studio.exe",
            ),
            ("uv", "uv", "uv.exe", ""),
        ] {
            for dir in dirs(&apps.join(folder)) {
                let p = dir.join(exe);
                let g = dir.join(gui);
                if p.is_file() {
                    ws.register(
                        id,
                        "creative",
                        &p,
                        g.is_file().then_some(g.as_path()),
                        Some(if id == "designos" {
                            "--help"
                        } else {
                            "--version"
                        }),
                    )?;
                    break;
                }
            }
        }
        for dir in dirs(&apps.join("Godot")) {
            if let Some(file) = fs::read_dir(&dir).map_err(msg)?.flatten().find(|f| {
                let n = f.file_name().to_string_lossy().into_owned();
                n.starts_with("Godot_v") && n.ends_with("-stable_win64_console.exe")
            }) {
                let g = dir.join(
                    file.file_name()
                        .to_string_lossy()
                        .replace("_console.exe", ".exe"),
                );
                ws.register(
                    "godot",
                    "engine",
                    &file.path(),
                    g.is_file().then_some(g.as_path()),
                    Some("--version"),
                )?;
                break;
            }
        }
        for id in ["ffmpeg", "ffprobe", "ffplay"] {
            let roots = dirs(&apps.join("FFmpeg"));
            let mut paths = vec![];
            for d in roots {
                paths.push(d.join("bin"));
                paths.push(d.clone());
                for sub in dirs(&d) {
                    paths.push(sub.join("bin"))
                }
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                paths.push(PathBuf::from(local).join("Microsoft/WinGet/Links"))
            }
            for d in paths {
                let p = d.join(format!("{id}.exe"));
                if p.is_file() {
                    ws.register(id, "media", &p, None, Some("-version"))?;
                    break;
                }
            }
        }
        if let Ok(old) = Self::load() {
            for (id, t) in old.tools {
                if t.family == "custom" {
                    ws.tools.insert(id, t);
                }
            }
        }
        Ok(ws)
    }
    /// Explicit local CLI control. Never exposed by the stdio broker.
    pub fn run(&self, id: &str, args: &[OsString], cwd: &Path) -> Result<i32> {
        let p = self.tool(id)?.checked(false)?;
        let status = Command::new(p)
            .args(args)
            .current_dir(cwd)
            .status()
            .map_err(msg)?;
        Ok(status.code().unwrap_or(1))
    }
    pub fn open(&self, id: &str, asset: Option<(&Library, &str)>, work: &Path) -> Result<Value> {
        let tool = self.tool(id)?;
        let path = tool.checked(true)?;
        let mut cmd = app_command(&path);
        fs::create_dir_all(work).map_err(msg)?;
        let mut edit_path = None;
        let mut staged = None;
        if let Some((lib, key)) = asset {
            let a = lib.verify(key).map_err(msg)?;
            if a.source.mature {
                return Err("This handoff requires private review".into());
            }
            let ext = a.format.as_str();
            if !tool.accepts(ext) {
                return Err(format!(
                    "No qualified {ext} handoff to {id}. Use app run for vendor arguments."
                ));
            }
            let folder = tempfile::Builder::new()
                .prefix("edit-")
                .tempdir_in(work)
                .map_err(msg)?;
            let master = lib.path(&a).map_err(msg)?;
            let input = folder
                .path()
                .join(master.file_name().ok_or("Missing file name")?);
            lib.restore(key, &input).map_err(msg)?;
            for dep in &a.dependencies {
                let source = master.parent().unwrap().join(&dep.path);
                let dest = folder.path().join(&dep.path);
                fs::create_dir_all(dest.parent().unwrap()).map_err(msg)?;
                fs::copy(source, &dest).map_err(msg)?;
                if digest(&dest)? != dep.sha256 {
                    return Err("Dependency changed".into());
                }
            }
            if id.starts_with("blender") {
                recipes::check_model(lib, &a)?;
                cmd.args(["--factory-startup", "--disable-autoexec", "--offline-mode"]);
                if ext != "blend" {
                    let import = match ext {
                        "gltf" | "glb" => "import_scene.gltf",
                        "obj" => "wm.obj_import",
                        "stl" => "wm.stl_import",
                        "ply" => "wm.ply_import",
                        "fbx" => "import_scene.fbx",
                        _ => return Err("Unsupported format".into()),
                    };
                    cmd.arg("--python-expr").arg(format!("import bpy,sys; bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.{import}(filepath=sys.argv[-1])")).arg("--");
                }
            }
            cmd.arg(&input);
            save_json(&folder.path().join(".workshop-edit.json"),&json!({"id":key,"sha256":a.sha256,"tool":id,"input":input.file_name().unwrap().to_string_lossy()})).map_err(msg)?;
            edit_path = Some(input);
            staged = Some(folder);
        }
        let child = cmd
            .current_dir(work)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(msg)?;
        if let Some(dir) = staged {
            let _ = dir.keep();
        }
        Ok(json!({"tool":id,"pid":child.id(),"working_copy":edit_path,"status":"launched"}))
    }
    pub fn convert(&self, l: &Library, key: &str, format: &str) -> Result<Asset> {
        let a = l.verify(key).map_err(msg)?;
        if a.source.rights.modification == Some(false) || a.source.mature || a.derivative.is_some()
        {
            return Err("Requires an eligible original".into());
        }
        if recipes::provider(format) != Some("ffmpeg") {
            return recipes::create(self, l, &a, format);
        }
        let f = match format {
            "png" | "webp" | "wav" | "flac" | "ogg" => format,
            _ => return Err("Choose png, webp, wav, flac or ogg".into()),
        };
        let audio = matches!(f, "wav" | "flac" | "ogg");
        if audio && !matches!(a.format.as_str(), "wav" | "ogg" | "flac" | "mp3" | "aiff")
            || !audio
                && !matches!(
                    a.format.as_str(),
                    "jpg" | "jpeg" | "png" | "bmp" | "tga" | "webp" | "tiff"
                )
        {
            return Err("Unsupported source and target combination".into());
        }
        let dir = tempfile::Builder::new()
            .prefix(".mw-convert-")
            .tempdir_in(l.root())
            .map_err(msg)?;
        let file = dir.path().join(format!("converted.{f}"));
        let source = l.path(&a).map_err(msg)?;
        let tool = self.tool("ffmpeg")?;
        let mut cmd = app_command(&tool.checked(false)?);
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-n",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(source)
        .args(["-map_metadata", "-1"]);
        if audio {
            cmd.args(["-vn", "-map", "0:a:0"]);
        } else {
            cmd.args(["-an", "-frames:v", "1"]);
            if f == "webp" {
                cmd.args(["-lossless", "1"]);
            }
        }
        cmd.arg(&file);
        recipes::run(cmd, dir.path(), "ffmpeg")?;
        if !file.is_file() || file.metadata().map_err(msg)?.len() == 0 {
            return Err("Conversion failed".into());
        }
        l.attach_derivative(
            &file,
            Derivative {
                original_id: key.into(),
                original_sha256: a.sha256,
                target: f.into(),
                target_version: tool.sha256.clone(),
                recipe: format!(
                    "ffmpeg · first {} · {f}",
                    if audio { "audio stream" } else { "image frame" }
                ),
                quality_changes: if f == "ogg" {
                    "Lossy audio, metadata stripped"
                } else {
                    "Metadata stripped. Pixel or sample format may change."
                }
                .into(),
            },
        )
        .map_err(msg)
    }
}
