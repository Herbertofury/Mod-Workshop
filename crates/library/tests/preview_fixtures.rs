//! One opt-in, end-to-end qualification run. Only original generated geometry, sound and images.
//! The project CLI resolves and verifies the installed vendor binaries. Production has no Python
//! or Node dependency on this test harness.
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::Command,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

struct Fixtures<'a> {
    dir: &'a Path,
    workspace: &'a Path,
}
impl Fixtures<'_> {
    fn run(&self, tool: &str, args: &[&str]) -> Vec<u8> {
        let exe = std::env::var_os("MW_PREVIEW_CLI").unwrap_or_else(|| "mw".into());
        let out = Command::new(exe)
            .args(["app", "run", tool, "--"])
            .args(args)
            .env("TMP", self.dir)
            .env("TEMP", self.dir)
            .env_remove("FFREPORT")
            .current_dir(self.dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{tool} {:?}: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    }
    fn models(&self) {
        let script = self.dir.join("blender_preview.py");
        fs::write(&script, include_bytes!("fixtures/blender_preview.py")).unwrap();
        self.run(
            "blender",
            &[
                "--background",
                "--factory-startup",
                "--disable-autoexec",
                "--python-exit-code",
                "1",
                "--python",
                script.to_str().unwrap(),
            ],
        );
        let source = self
            .workspace
            .join("crates/scene/tests/animated-fixture.mjs");
        let status=Command::new("node").args(["--input-type=module","-e",
            "import {pathToFileURL} from 'node:url';import {writeFileSync} from 'node:fs';const {fixture}=await import(pathToFileURL(process.argv[1]));writeFileSync('animated.glb',fixture(),{flag:'wx'})"])
          .arg(source).current_dir(self.dir).status().unwrap();
        assert!(status.success());
    }
    fn codecs(&self) {
        let mut reference = json!({});
        for (ext, video, audio) in [
            ("wav", "", "pcm_s16le"),
            ("aiff", "", "pcm_s16be"),
            ("flac", "", "flac"),
            ("ogg", "", "libvorbis"),
            ("opus", "", "libopus"),
            ("aac", "", "aac"),
            ("mp3", "", "libmp3lame"),
            ("m4a", "", "aac"),
            ("gif", "gif", ""),
            ("webp", "libwebp_anim", ""),
            ("apng", "apng", ""),
            ("mp4", "libx264", "aac"),
            ("mov", "libx264", "aac"),
            ("avi", "mpeg4", "libmp3lame"),
            ("mkv", "libx264", "libvorbis"),
            ("webm", "libvpx-vp9", "libopus"),
        ] {
            let filename = format!("sample.{ext}");
            let mut args = vec!["-nostdin", "-v", "error", "-n"];
            if !video.is_empty() {
                args.extend([
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=96x64:rate=12:duration=1",
                ])
            }
            if !audio.is_empty() {
                args.extend([
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:sample_rate=48000:duration=1",
                ])
            }
            if !video.is_empty() {
                args.extend(["-c:v", video])
            }
            if !audio.is_empty() {
                args.extend(["-ac", "2", "-c:a", audio])
            }
            args.extend(["-threads", "2", &filename]);
            self.run("ffmpeg", &args);
            let bytes=self.run("ffprobe",&["-v","error","-protocol_whitelist","file","-show_entries",
                "format=duration:stream=codec_name,codec_type,width,height,sample_rate,channels,nb_frames,r_frame_rate",
                "-of","json",&filename]);
            reference[filename] = serde_json::from_slice(&bytes).unwrap();
        }
        self.run(
            "ffmpeg",
            &[
                "-nostdin",
                "-v",
                "error",
                "-n",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:duration=8:rate=30",
                "-an",
                "-c:v",
                "mpeg4",
                "-threads",
                "2",
                "-q:v",
                "4",
                "timeline.mp4",
            ],
        );
        fs::write(
            self.dir.join("ffprobe-reference.json"),
            serde_json::to_vec_pretty(&reference).unwrap(),
        )
        .unwrap();
    }
    fn documents(&self) {
        let pixel = image::GrayImage::from_pixel(1, 1, image::Luma([127]));
        pixel.save(self.dir.join("pixel.png")).unwrap();
        self.run("photocraft", &["convert", "pixel.png", "pixel.pcraft"]);
        fs::write(
            self.dir.join("panel.obj"),
            b"v 0 0 0\nv 1 0 0\nv 1 0 1\nvt 0 0\nvt 1 0\nvt 1 1\nf 1/1 2/2 3/3\n",
        )
        .unwrap();
        for (src, out) in [
            ("builtin:cube", "cube.tcraft"),
            ("builtin:cube", "paint.tcraft"),
            ("panel.obj", "panel.tcraft"),
        ] {
            let mut args = vec![
                "--no-prefs",
                "--threads",
                "2",
                "new",
                src,
                out,
                "--resolution",
                "128",
            ];
            if out == "paint.tcraft" {
                args.extend(["--sample", "--gpu-raytracing", "false"])
            }
            self.run("texturecraft", &args);
        }
        for (src, out) in [
            ("pixel.pcraft", "layers.pcraft"),
            ("cube.tcraft", "unsupported.tcraft"),
        ] {
            let mut input = ZipArchive::new(fs::File::open(self.dir.join(src)).unwrap()).unwrap();
            let mut dest = ZipWriter::new(fs::File::create_new(self.dir.join(out)).unwrap());
            for index in 0..input.len() {
                let mut member = input.by_index(index).unwrap();
                if member.name().ends_with(".png") {
                    continue;
                }
                dest.start_file(member.name(), SimpleFileOptions::default())
                    .unwrap();
                if member.name().ends_with(".json") {
                    let mut value: Value = serde_json::from_reader(member.take(4 << 20)).unwrap();
                    if src.ends_with(".pcraft") {
                        for k in ["thumbnail", "composite", "full_composite"] {
                            value[k] = Value::Null
                        }
                    } else {
                        value["script"] = json!("inert unsupported field")
                    }
                    serde_json::to_writer(&mut dest, &value).unwrap();
                } else {
                    std::io::copy(&mut member, &mut dest).unwrap();
                }
            }
            dest.finish().unwrap().flush().unwrap();
        }
    }
    fn tests(&self, package: &str, targets: &[&str]) {
        let mut cargo = Command::new(env!("CARGO"));
        cargo
            .current_dir(self.workspace)
            .env("MW_FORMAT_PROBES", self.dir)
            .env("MW_PREVIEW_FIXTURES", self.dir)
            .args(["test", "--locked", "--offline", "-j", "6", "-p", package]);
        for t in targets {
            cargo.args(["--test", t]);
        }
        assert!(
            cargo
                .args(["--", "--include-ignored", "--test-threads=1"])
                .status()
                .unwrap()
                .success()
        )
    }
}
#[test]
#[ignore = "Requires installed mw, Blender, FFmpeg, PhotoCraft, TextureCraft, Node, and DX12"]
fn generated_preview_qualification() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let target = workspace.join("target");
    for path in [workspace, target.as_path()] {
        let m = path.symlink_metadata().unwrap();
        assert!(m.is_dir() && !m.is_symlink());
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            assert_eq!(m.file_attributes() & 0x400, 0);
        }
    }
    let temp = tempfile::Builder::new()
        .prefix("mw-preview-check-")
        .tempdir_in(&target)
        .unwrap();
    let folder = temp.path();
    assert_eq!(
        folder.canonicalize().unwrap().parent(),
        Some(target.canonicalize().unwrap().as_path())
    );
    let fixtures = Fixtures {
        dir: folder,
        workspace,
    };
    fixtures.models();
    fixtures.documents();
    fixtures.codecs();
    fixtures.tests("mw-library", &["formats"]);
    fixtures.tests(
        "mw-sdk",
        &[
            "mesh_preview",
            "preview_media",
            "preview_documents",
            "preview_replay",
            "preview_video",
        ],
    );
    temp.close().unwrap()
}
