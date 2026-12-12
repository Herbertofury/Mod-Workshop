use mw_library::{Library, Source};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn setup() -> (tempfile::TempDir, Library) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/mw-library-tests");
    fs::create_dir_all(&dir).unwrap();
    let root = tempfile::tempdir_in(dir).unwrap();
    let library = Library::open(root.path().join("Assets")).unwrap();
    (root, library)
}

#[test]
fn ascii_meshes_and_bad_indices() {
    let (dir, lib) = setup();
    let obj = "o sign\nv -1 0 0 255 0 0\nv 1 0 0\nv 1 1 0\nv -1 1 0\nf -4 -3 -2 -1\n";
    let ply = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n-1 0 0 255 0 0\n1 0 0 255 255 0\n1 1 0 0 255 0\n3 0 1 2\n";
    let stl = "solid a\nfacet normal 0 0 1\nouter loop\nvertex -1 0 0\nvertex 1 0 0\nvertex 1 1 0\nendloop\nendfacet\nendsolid a\n";
    let fbx = "; FBX 7.4.0\nFBXHeaderExtension: {\n FBXVersion: 7400\n}\nObjects: {\n Geometry: 1, \"quad\", \"Mesh\" {\n Vertices: *9 {\n  a: -1,0,0,1,0,0,1,1,0\n }\n PolygonVertexIndex: *3 {\n  a: 0,1,-3\n }\n }\n}\n";
    for (fmt, raw) in [("obj", obj), ("ply", ply), ("stl", stl), ("fbx", fbx)] {
        let path = dir.path().join(format!("plate.{fmt}"));
        fs::write(&path, raw).unwrap();
        let asset = lib.import(&path, Source::default()).unwrap();
        assert!(
            asset.technical["inspection_error"].is_null(),
            "{} {}",
            fmt,
            asset.technical
        );
        assert_eq!(asset.technical["bounds"]["min"][0], -1.);
        let preview = lib.preview_vertices(&asset).unwrap();
        assert_eq!(preview.len(), if fmt == "obj" { 6 } else { 3 });
        assert_eq!(&preview[0][3..6], &[0., 0., 1.]);
        if matches!(fmt, "obj" | "ply") {
            assert_eq!(&preview[0][6..], &[1., 0., 0.]);
        }
        assert_eq!(fs::read_to_string(path).unwrap(), raw);
    }
    let broken = dir.path().join("bad.obj");
    for raw in ["v NaN 0 0\n", "v 0 0 0\nf 1 2 3\n", "v 0 0 0\nf -5 0 -3\n"] {
        fs::write(&broken, raw).unwrap();
        let a = lib.import(&broken, Source::default()).unwrap();
        assert!(a.technical["inspection_error"].is_string());
        assert!(lib.preview_vertices(&a).is_err());
    }
}

#[test]
fn binary_meshes_both_orders() {
    let (dir, lib) = setup();
    for little in [true, false] {
        let fmt = if little {
            "binary_little_endian"
        } else {
            "binary_big_endian"
        };
        let mut bytes=format!("ply\nformat {fmt} 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n").into_bytes();
        for x in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
            bytes.extend(if little {
                x.to_le_bytes()
            } else {
                x.to_be_bytes()
            });
        }
        bytes.push(3);
        for i in 0i32..3 {
            bytes.extend(if little {
                i.to_le_bytes()
            } else {
                i.to_be_bytes()
            });
        }
        let path = dir.path().join(format!("{fmt}.ply"));
        fs::write(&path, bytes).unwrap();
        let asset = lib.import(&path, Source::default()).unwrap();
        assert_eq!(lib.preview_vertices(&asset).unwrap().len(), 3);
        assert_eq!(asset.technical["encoding"], fmt);
    }
    let mut bytes = vec![0; 80];
    bytes[..5].copy_from_slice(b"solid");
    bytes.extend(1u32.to_le_bytes());
    for x in [0f32, 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0.] {
        bytes.extend(x.to_le_bytes())
    }
    bytes.extend([0; 2]);
    let path = dir.path().join("mesh.stl");
    fs::write(&path, &bytes).unwrap();
    let asset = lib.import(&path, Source::default()).unwrap();
    assert_eq!(lib.preview_vertices(&asset).unwrap().len(), 3);
    fs::write(&path, &bytes[..90]).unwrap();
    let asset = lib.import(&path, Source::default()).unwrap();
    assert!(asset.technical["inspection_error"].is_string());
}

fn probes() -> PathBuf {
    PathBuf::from(
        std::env::var_os("MW_FORMAT_PROBES")
            .expect("set MW_FORMAT_PROBES to the synthetic probe directory"),
    )
}

#[test]
#[ignore = "requires Blender CLI cube exports in MW_FORMAT_PROBES"]
fn actual_blender_exported_geometry() {
    let (_dir, library) = setup();
    for ext in ["fbx", "obj", "ply", "stl"] {
        let path = probes().join(format!("box.{ext}"));
        let a = library.import(&path, Source::default()).unwrap();
        eprintln!("{ext}: {}", a.technical);
        assert_eq!(a.technical["triangles"], 12);
        assert_eq!(library.preview_vertices(&a).unwrap().len(), 36);
    }
}

#[test]
#[ignore = "requires Blender CLI native scene saves in MW_FORMAT_PROBES"]
fn actual_blender_native() {
    let (_dir, lib) = setup();
    for (name, compression) in [("box.blend", "none"), ("compressed.blend", "Zstandard")] {
        let a = lib.import(&probes().join(name), Source::default()).unwrap();
        eprintln!("{name}: {}", a.technical);
        assert_eq!(a.technical["compression"], compression);
        assert_eq!(a.technical["complete"], true);
        assert_eq!(a.technical["schema_present"], true);
        assert_eq!(a.technical["objects"], 3);
        assert_eq!(a.technical["meshes"], 1);
        assert!(image::open(lib.preview_path(&a).unwrap().unwrap()).is_ok());
    }
}

#[test]
fn legacy_blender_thumbnail_and_gzip() {
    let (dir, lib) = setup();
    for big in [false, true] {
        let mut bytes = if big {
            b"BLENDER_V279".to_vec()
        } else {
            b"BLENDER-v400".to_vec()
        };
        let word = |n: i32| {
            if big {
                n.to_be_bytes()
            } else {
                n.to_le_bytes()
            }
        };
        bytes.extend(b"TEST");
        bytes.extend(word(16));
        bytes.resize(if big { 32 } else { 36 }, 0);
        bytes.extend(word(1));
        bytes.extend(word(2));
        bytes.extend([255, 0, 0, 255, 0, 255, 0, 255]);
        bytes.extend(b"ENDB");
        bytes.extend([0; 4]);
        if big {
            let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            std::io::Write::write_all(&mut gz, &bytes).unwrap();
            bytes = gz.finish().unwrap();
        }
        let path = dir.path().join("preview.blend");
        fs::write(&path, bytes).unwrap();
        let a = lib.import(&path, Source::default()).unwrap();
        assert_eq!(a.technical["complete"], true, "{}", a.technical);
        assert_eq!(a.technical["pointer_bits"], if big { 32 } else { 64 });
        let preview = lib.preview_path(&a).unwrap().unwrap();
        let rgba = image::open(preview).unwrap().into_rgba8();
        assert_eq!(rgba.get_pixel(0, 0).0, [0, 255, 0, 255]);
        assert_eq!(rgba.get_pixel(0, rgba.height() - 1).0, [255, 0, 0, 255]);
    }
}

#[test]
#[ignore = "requires Blender CLI USD cube export in MW_FORMAT_PROBES"]
fn actual_blender_usdc() {
    let (_dir, lib) = setup();
    let a = lib
        .import(&probes().join("box.usdc"), Source::default())
        .unwrap();
    assert_eq!(a.technical["encoding"], "binary", "{}", a.technical);
    assert_eq!(a.technical["sections"].as_array().unwrap().len(), 6);
    assert!(a.technical["specs"].as_u64().unwrap() > 1);
}

#[test]
fn usd_counts_references_and_intake_bounds() {
    let (dir, lib) = setup();
    let mut content = vec![0; 96];
    content[..8].copy_from_slice(b"PXR-USDC");
    content[9] = 8;
    content[16..24].copy_from_slice(&96u64.to_le_bytes());
    content[88..96].copy_from_slice(&14u64.to_le_bytes());
    content.extend(1u64.to_le_bytes());
    content.extend(b"SPECS");
    content.resize(120, 0);
    content.extend(88u64.to_le_bytes());
    content.extend(8u64.to_le_bytes());
    let file = dir.path().join("small.usdc");
    fs::write(&file, &content).unwrap();
    let a = lib.import(&file, Source::default()).unwrap();
    assert_eq!(a.technical["specs"], 14, "{}", a.technical);
    for index in [16, 96, 120, 128] {
        let mut malformed = content.clone();
        malformed[index..index + 8].fill(255);
        fs::write(&file, malformed).unwrap();
        assert!(
            lib.import(&file, Source::default()).unwrap().technical["inspection_error"].is_string()
        );
    }
    let file = dir.path().join("small.usda");
    fs::write(&file,b"#usda 1.0\n(\n upAxis = \"Y\"\n metersPerUnit = 0.01\n)\ndef Xform \"main\" {\n def Mesh \"box\" {}\n asset tex = @./diffuse.png@\n asset ext = @../../elsewhere.usd@\n}\n").unwrap();
    let a = lib.import(&file, Source::default()).unwrap();
    assert_eq!(a.technical["meshes"], 1);
    assert_eq!(a.technical["up_axis"], "Y");
    assert_eq!(a.technical["meters_per_unit"], 0.01);
    assert_eq!(a.technical["dependencies"][0], "diffuse.png");
    assert_eq!(a.technical["unresolved_references"], true);
}

#[test]
fn bvh_and_vrm_rig_evidence() {
    let (dir, lib) = setup();
    let file = dir.path().join("walk.bvh");
    fs::write(&file,b"HIERARCHY\nROOT hips\n{\nOFFSET 0 0 0\nCHANNELS 3 Xposition Yposition Zposition\nJOINT head\n{\nOFFSET 0 1 0\nCHANNELS 3 Xrotation Yrotation Zrotation\nEnd Site\n{\nOFFSET 0 1 0\n}\n}\n}\nMOTION\nFrames: 2\nFrame Time: 0.04\n0 0 0 0 0 0\n0 0 1 0 0 0\n").unwrap();
    let a = lib.import(&file, Source::default()).unwrap();
    assert_eq!(a.technical["bones"], 2, "{}", a.technical);
    assert_eq!(a.technical["motion_channels"], 6);
    assert_eq!(a.technical["fps"], 25.);
    assert_eq!(a.technical["duration_ms"], 80);
    let file = dir.path().join("character.vrm");
    for (modern, modification) in [
        (true, None),
        (true, Some("allowModification")),
        (false, None),
    ] {
        let mut ext = if modern {
            serde_json::json!({"VRMC_vrm":{"specVersion":"1.0","meta":{"name":"Sample","authors":["Workshop"],"allowRedistribution":true},"humanoid":{"humanBones":{"hips":{"node":0}}},"expressions":{"preset":{"blink":{}}}}})
        } else {
            serde_json::json!({"VRM":{"specVersion":"0.0","meta":{"title":"Sample","author":"Workshop"},"humanoid":{"humanBones":[{"bone":"hips","node":0}]},"blendShapeMaster":{"blendShapeGroups":[{}]}}})
        };
        if let Some(rule) = modification {
            ext["VRMC_vrm"]["meta"]["modification"] = serde_json::json!(rule);
        }
        let doc = serde_json::json!({"asset":{"version":"2.0"},"accessors":[{"min":[1.0],"max":[2.5],"count":3}],"nodes":[{"name":"hips"}],"skins":[{"joints":[0]}],"animations":[{"name":"Hop","channels":[{"target":{"path":"rotation","node":0}}],"samplers":[{"input":0}]}],"extensions":ext});
        let mut bytes = serde_json::to_vec(&doc).unwrap();
        while !bytes.len().is_multiple_of(4) {
            bytes.push(32);
        }
        let mut raw = b"glTF".to_vec();
        raw.extend(2u32.to_le_bytes());
        raw.extend((20 + bytes.len() as u32).to_le_bytes());
        raw.extend((bytes.len() as u32).to_le_bytes());
        raw.extend(b"JSON");
        raw.extend(bytes);
        fs::write(&file, raw).unwrap();
        let a = lib.import(&file, Source::default()).unwrap();
        assert_eq!(a.technical["vrm"]["name"], "Sample");
        if modern {
            assert_eq!(
                a.technical["vrm"]["modification"],
                modification.unwrap_or("prohibited")
            );
        } else {
            assert!(a.technical["vrm"].get("modification").is_none());
        }
        assert_eq!(a.technical["vrm"]["humanoid_bones"], 1);
        assert_eq!(a.technical["vrm"]["expressions"], 1);
        assert_eq!(a.technical["clips"][0]["duration_seconds"], 1.5);
        assert_eq!(a.technical["joint_names"][0], "hips");
        assert_eq!(a.technical["clips"][0]["tracks"][0], "rotation");
        assert!(lib.plan_export(&[a.id], "My game").is_err());
    }
}

#[test]
#[ignore = "requires 1 second 48kHz native FFmpeg audio probes"]
fn actual_ffmpeg_audio() {
    let (_dir, lib) = setup();
    for ext in ["wav", "aiff", "flac", "ogg", "opus", "aac", "mp3"] {
        let a = lib
            .import(&probes().join(format!("sample.{ext}")), Source::default())
            .unwrap();
        eprintln!("{ext}: {}", a.technical);
        assert_eq!(a.technical["channels"], 2);
        assert_eq!(a.technical["sample_rate"], 48000);
        assert_eq!(
            a.technical["duration_ms"],
            if ext == "aac" { 1024 } else { 1000 }
        );
    }
}

#[test]
fn flac_header_and_unknown_sample_count() {
    let (dir, lib) = setup();
    let file = dir.path().join("synth.flac");
    let mut data = vec![0; 42];
    data[..8].copy_from_slice(b"fLaC\x80\0\0\x22");
    for count in [0, 48000u64] {
        data[18..26]
            .copy_from_slice(&((48000u64 << 44) | (1 << 41) | (23 << 36) | count).to_be_bytes());
        fs::write(&file, &data).unwrap();
        let a = lib.import(&file, Source::default()).unwrap();
        assert_eq!(a.technical["bits_per_sample"], 24);
        assert_eq!(a.technical["channels"], 2);
        if count > 0 {
            assert_eq!(a.technical["duration_ms"], 1000)
        } else {
            assert!(a.technical["duration_ms"].is_null())
        }
    }
}

#[test]
#[ignore = "requires FFmpeg clips and ffprobe-reference.json in MW_FORMAT_PROBES"]
fn actual_ffmpeg_video() {
    let (_dir, lib) = setup();
    let reference: serde_json::Value =
        serde_json::from_slice(&fs::read(probes().join("ffprobe-reference.json")).unwrap())
            .unwrap();
    for ext in ["mp4", "mov", "m4a", "avi", "mkv", "webm"] {
        let name = format!("sample.{ext}");
        let a = lib
            .import(&probes().join(&name), Source::default())
            .unwrap();
        eprintln!("{ext}: {}", a.technical);
        let duration = reference[&name]["format"]["duration"]
            .as_str()
            .unwrap()
            .parse::<f64>()
            .unwrap()
            * 1000.;
        let ms = a.technical["duration_ms"].as_u64().unwrap();
        assert!((ms as f64 - duration).abs() < 2.);
        if ext != "m4a" {
            assert_eq!(a.technical["width"], 96);
            assert_eq!(a.technical["height"], 64);
            assert!((a.technical["fps"].as_f64().unwrap() - 12.).abs() < 0.01);
        }
        assert_eq!(a.technical["channels"], 2);
        assert_eq!(a.technical["sample_rate"], 48000);
    }
}

#[test]
#[ignore = "requires FFmpeg 12-frame animation probes"]
fn actual_ffmpeg_animation() {
    let (_dir, lib) = setup();
    for ext in ["gif", "webp", "apng"] {
        let a = lib
            .import(&probes().join(format!("sample.{ext}")), Source::default())
            .unwrap();
        eprintln!("{ext}: {}", a.technical);
        assert_eq!(a.technical["frames"], 12);
        assert_eq!(a.technical["width"], 96);
        assert!(a.technical["duration_ms"].as_u64().unwrap().abs_diff(1000) < 10);
        assert!(lib.preview_path(&a).unwrap().is_some());
    }
}

#[test]
fn aseprite_frame_timing() {
    let (dir, lib) = setup();
    let file = dir.path().join("sprite.aseprite");
    let mut bytes = vec![0; 128];
    bytes[..4].copy_from_slice(&160u32.to_le_bytes());
    bytes[4..14].copy_from_slice(&[0xe0, 0xa5, 2, 0, 32, 0, 32, 0, 32, 0]);
    for delay in [80, 120] {
        bytes.extend([16, 0, 0, 0, 0xfa, 0xf1, 0, 0, delay, 0, 0, 0, 0, 0, 0, 0]);
    }
    fs::write(&file, &bytes).unwrap();
    let a = lib.import(&file, Source::default()).unwrap();
    assert_eq!(a.technical["frames"], 2, "{}", a.technical);
    assert_eq!(a.technical["fps"], 10.);
    assert_eq!(a.technical["duration_ms"], 200);
    bytes[128] = 0;
    fs::write(&file, bytes).unwrap();
    assert!(
        lib.import(&file, Source::default()).unwrap().technical["inspection_error"].is_string()
    );
}
