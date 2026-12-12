//! Native preview exercises only generated content under the ignored build area.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{Rgba, RgbaImage};
use mw_library::{Library, Source};
use mw_sdk::mesh::{Model, View};
use serde_json::{Value, json};
use std::{fs, io::Cursor, path::PathBuf};

#[path = "preview/workdir.rs"]
mod workdir;
use workdir::root;
fn sample() -> Value {
    let mut views = vec![];
    let mut accessors = vec![];
    let mut data = Vec::new();
    let mut acc = |kind: &str, width: usize, values: &[f32]| {
        let start = data.len();
        data.extend(values.iter().flat_map(|x| x.to_le_bytes()));
        let i = views.len();
        views.push(json!({"buffer":0,"byteOffset":start,"byteLength":data.len()-start}));
        accessors.push(
            json!({"bufferView":i,"componentType":5126,"type":kind,"count":values.len()/width}),
        );
        i
    };
    let pos = acc("VEC3", 3, &[-0.5, -0.5, 0., 0.5, -0.5, 0., 0., 0.5, 0.]);
    let uv = acc("VEC2", 2, &[0., 1., 1., 1., 0.5, 0.]);
    let displace = acc("VEC3", 3, &[0., 0., 0., 0., 0., 0., 0.32, 0., 0.]);
    let times = acc("SCALAR", 1, &[0., 1.]);
    let weights = acc("SCALAR", 1, &[0., 1.]);
    let mut png = Cursor::new(vec![]);
    let image = RgbaImage::from_fn(16, 16, |x, _| {
        if x < 8 {
            Rgba([240, 32, 32, 255])
        } else {
            Rgba([32, 240, 32, 255])
        }
    });
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut doc = json!({
        "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
        "nodes":[{"mesh":0,"extensions":{"MSFT_lod":{"ids":[1]}}},{"mesh":1,"scale":[0.5,0.5,0.5]}],
        "meshes":[
            {"primitives":[{"attributes":{"POSITION":pos,"TEXCOORD_0":uv},"material":0,"targets":[{"POSITION":displace}]}]},
            {"primitives":[{"attributes":{"POSITION":pos},"material":1}]}
        ],
        "animations":[{"name":"Flex","channels":[{"sampler":0,"target":{"node":0,"path":"weights"}}],
            "samplers":[{"input":times,"output":weights}]}],
        "images":[{"uri":format!("data:image/png;base64,{}",STANDARD.encode(png.into_inner()))}],
        "textures":[{"source":0}],"materials":[
            {"name":"Checker","pbrMetallicRoughness":{"baseColorTexture":{"index":0},"metallicFactor":0.2,"roughnessFactor":0.7}},
            {"name":"Blue","pbrMetallicRoughness":{"baseColorFactor":[0.,0.1,0.95,1.]}}
        ],
        "buffers":[{"byteLength":data.len(),"uri":format!("data:application/octet-stream;base64,{}",STANDARD.encode(&data))}],
        "accessors":accessors,"bufferViews":views
    });
    doc["accessors"][0]["min"] = json!([-0.5, -0.5, 0.]);
    doc["accessors"][0]["max"] = json!([0.5, 0.5, 0.]);
    doc
}
#[test]
fn public_tile_accepts_only_small_embedded_glb() {
    let mut doc = sample();
    let mut bin = STANDARD
        .decode(
            doc["buffers"][0]["uri"]
                .as_str()
                .unwrap()
                .split_once(',')
                .unwrap()
                .1,
        )
        .unwrap();
    doc["buffers"][0].as_object_mut().unwrap().remove("uri");
    let png = STANDARD
        .decode(
            doc["images"][0]["uri"]
                .as_str()
                .unwrap()
                .split_once(',')
                .unwrap()
                .1,
        )
        .unwrap();
    let views = doc["bufferViews"].as_array_mut().unwrap();
    let index = views.len();
    views.push(json!({"buffer":0,"byteOffset":bin.len(),"byteLength":png.len()}));
    bin.extend(png);
    doc["buffers"][0]["byteLength"] = json!(bin.len());
    doc["images"][0] = json!({"bufferView":index,"mimeType":"image/png"});
    let glb = |doc: &Value| {
        use std::borrow::Cow;
        gltf::binary::Glb {
            header: gltf::binary::Header {
                magic: *b"glTF",
                version: 2,
                length: 0,
            },
            json: Cow::Owned(serde_json::to_vec(doc).unwrap()),
            bin: Some(Cow::Borrowed(&bin)),
        }
        .to_vec()
        .unwrap()
    };
    let m = Model::from_embedded_glb(glb(&doc)).unwrap();
    assert_eq!((m.triangles, m.texture_count()), (1, 1));
    let mut large = glb(&doc);
    large.resize((256 << 10) + 1, 0);
    assert!(Model::from_embedded_glb(large).is_err());
    for key in ["images", "buffers"] {
        let mut external = doc.clone();
        external[key][0]["uri"] = json!("another-file.bin");
        assert!(
            Model::from_embedded_glb(glb(&external))
                .err()
                .unwrap()
                .contains("non-embedded")
        );
    }
    assert!(Model::from_embedded_glb(b"{}".to_vec()).is_err());
}

#[test]
#[ignore = "Requires the official KayKit catalog and native graphics"]
fn public_dungeon_tiles_render_distinct_models() {
    let d = tempfile::tempdir_in(root()).unwrap();
    let mut images = vec![];
    for (key, triangles) in [("dungeon--barrel-large", 561), ("dungeon--chest", 728)] {
        let listing = mw_sdk::online::details("kaykit", key).unwrap();
        let m = Model::from_embedded_glb(mw_sdk::online::glb_preview(&listing).unwrap()).unwrap();
        assert_eq!((m.triangles, m.texture_count()), (triangles, 1));
        let png = mw_sdk::preview::remote(d.path(), &listing).unwrap();
        assert_eq!(png, mw_sdk::preview::remote(d.path(), &listing).unwrap());
        let image = image::open(png).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (640, 640));
        let sample = image[(0, 0)];
        assert!(image.pixels().filter(|&&p| p != sample).count() > 6000);
        images.push(image);
    }
    assert!(images[0] != images[1]);
}
fn load(doc: Value) -> Result<Model, String> {
    let base = root();
    fs::create_dir_all(&base).unwrap();
    let d = tempfile::tempdir_in(base).unwrap();
    let p = d.path().join("model.gltf");
    fs::write(&p, serde_json::to_vec(&doc).unwrap()).unwrap();
    let l = Library::open(d.path().join("vault")).unwrap();
    let a = l.import(&p, Source::default()).map_err(mw_sdk::msg)?;
    Model::load(&l, &a)
}
#[test]
fn reads_embedded_assets_and_bounds_untrusted_data() {
    let m = load(sample()).unwrap();
    assert_eq!(
        (
            m.triangles,
            m.texture_count(),
            m.morph_count(),
            m.lod_count()
        ),
        (1, 1, 1, 2)
    );
    assert_eq!(m.materials().len(), 2);
    assert_eq!(m.materials()[0].name, "Checker");
    assert_eq!(m.materials()[0].texture, Some(0));
    assert_eq!(m.materials()[0].metallic, 0.2);
    assert_eq!(m.clips()[0].name, "Flex");
    assert_eq!(m.clips()[0].duration, 1.);
    for view in [
        View {
            clip: Some(8),
            ..Default::default()
        },
        View {
            material: Some(3),
            ..Default::default()
        },
        View {
            lod: 2,
            ..Default::default()
        },
        View {
            morph: 0.5,
            target: 42,
            ..Default::default()
        },
        View {
            time: f32::NAN,
            ..Default::default()
        },
    ] {
        assert!(m.render_view(&view).is_err())
    }
    for (key, v) in [
        ("/images/0/uri", json!("https://invalid.example/color.png")),
        ("/images/0/uri", json!("data:image/png;base64,ZW1wdHk=")),
        ("/nodes/0/extensions/MSFT_lod/ids/0", json!(0)),
        ("/accessors/0/count", json!(3200000)),
        ("/accessors/1/type", json!("SCALAR")),
        ("/accessors/4/count", json!(1)),
        ("/meshes/0/primitives/0/material", json!(42)),
    ] {
        let mut doc = sample();
        *doc.pointer_mut(key).unwrap() = v;
        assert!(load(doc).is_err(), "should reject {key}")
    }
}
fn sparse(index: u8) -> Value {
    let mut doc = sample();
    let b = &mut doc["buffers"][0];
    let mut bytes = STANDARD
        .decode(b["uri"].as_str().unwrap().split_once(',').unwrap().1)
        .unwrap();
    let start = bytes.len();
    bytes.push(index);
    b["uri"] = json!(format!(
        "data:application/octet-stream;base64,{}",
        STANDARD.encode(&bytes)
    ));
    b["byteLength"] = json!(bytes.len());
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer":0,"byteOffset":start,"byteLength":1}));
    doc["accessors"][2] = json!({"type":"VEC3","componentType":5126,"count":3,
        "sparse":{"count":1,"indices":{"bufferView":5,"componentType":5121},"values":{"bufferView":2,"byteOffset":24}}
    });
    doc
}
#[test]
fn sparse_morph_checks_index_and_ranges() {
    assert_eq!(load(sparse(2)).unwrap().morph_count(), 1);
    assert!(load(sparse(3)).is_err());
    let mut bad = sparse(0);
    bad["accessors"][2]["sparse"]["values"]["byteOffset"] = json!(28);
    assert!(load(bad).is_err());
}
fn covered(i: &RgbaImage) -> usize {
    i.pixels().filter(|p| p[3] > 0).count()
}
#[test]
#[ignore = "Requires DX12"]
fn pixels_reflect_texture_camera_morph_animation_and_lod() {
    let m = load(sample()).unwrap();
    let v = View {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let image = |view| m.render_view(&view).unwrap();
    let rest = image(v);
    assert!(covered(&rest) > 100_000);
    let left = rest.get_pixel(235, 410);
    let right = rest.get_pixel(405, 410);
    assert!(
        left[0] > left[1] * 2 && right[1] > right[0] * 2,
        "{left:?} {right:?}"
    );
    assert!(rest != image(View { wire: true, ..v }));
    assert!(rest != image(View { light: 2., ..v }));
    assert!(rest != image(View { exposure: -1., ..v }));
    let pan = image(View {
        pan: [0.1, 0.05],
        ..v
    });
    assert!(pan.get_pixel(299, 442) == left && pan.get_pixel(469, 442) == right);
    let morph = image(View { morph: 1., ..v });
    assert!(rest != morph);
    let alternate = load(sparse(2)).unwrap();
    assert!(alternate.render_view(&View { morph: 1., ..v }).unwrap() == morph);
    assert!(
        morph
            == image(View {
                clip: Some(0),
                time: 1.,
                ..v
            })
    );
    assert!(
        morph
            != image(View {
                clip: Some(0),
                time: 0.5,
                ..v
            })
    );
    assert!(
        rest == image(View {
            clip: Some(0),
            time: 0.,
            ..v
        })
    );
    assert_eq!(
        covered(&image(View {
            material: Some(1),
            ..v
        })),
        0
    );
    let low = image(View { lod: 1, ..v });
    assert!((0.24..0.26).contains(&(covered(&low) as f32 / covered(&rest) as f32)));
    assert!(low.get_pixel(320, 320)[2] > 120);
    assert!(rest == image(v))
}

#[test]
#[ignore = "Requires DX12 and the generated scene checkerboard fixture"]
fn native_scene_parity() {
    let root = root();
    let d = tempfile::tempdir_in(&root).unwrap();
    let l = Library::open(d.path().join("vault")).unwrap();
    let asset = l
        .import(&root.join("animated.glb"), Source::default())
        .unwrap();
    let m = Model::load(&l, &asset).unwrap();
    assert_eq!(
        (m.triangles, m.joint_count(), m.texture_count()),
        (12, 1, 1)
    );
    assert_eq!(m.clips()[0].name, "Bounce");
    let view = View {
        clip: Some(0),
        zoom: 0.92,
        ..Default::default()
    };
    let first = m.render_view(&view).unwrap();
    let rig = m
        .render_view(&View {
            skeleton: true,
            ..view
        })
        .unwrap();
    let middle = m.render_view(&View { time: 0.5, ..view }).unwrap();
    let end = m.render_view(&View { time: 1., ..view }).unwrap();
    assert!(covered(&first) > 50000 && covered(&middle) > 20000);
    assert!(first == end && first != middle && rig != first);
    assert!(rig.pixels().any(|p| p.0 == [255, 181, 60, 255]));
    first.save(root.join("checker-rest.png")).unwrap();
    middle.save(root.join("checker-mid.png")).unwrap();
}

#[test]
#[ignore = "Requires DX12"]
fn material_maps_affect_the_correct_channels() {
    let v = View {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let pixel = |doc: Value| {
        let m = load(doc).unwrap();
        let p = m.render_view(&v).unwrap()[(235, 410)];
        p.0
    };
    let mut doc = sample();
    let mut png = Cursor::new(vec![]);
    let layer = RgbaImage::from_pixel(8, 8, Rgba([0, 128, 200, 0]));
    layer.write_to(&mut png, image::ImageFormat::Png).unwrap();
    doc["images"]
        .as_array_mut()
        .unwrap()
        .push(json!({"uri":format!("data:image/png;base64,{}",STANDARD.encode(png.into_inner()))}));
    doc["textures"]
        .as_array_mut()
        .unwrap()
        .push(json!({"source":1}));
    let standard = pixel(doc.clone());
    let mut packed = doc.clone();
    packed["materials"][0]["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({"index":1});
    assert_ne!(standard, pixel(packed));
    let mut occlusion = doc.clone();
    occlusion["materials"][0]["occlusionTexture"] = json!({"index":1});
    assert!(pixel(occlusion)[0] < standard[0]);
    let mut emissive = doc.clone();
    emissive["materials"][0]["emissiveTexture"] = json!({"index":1});
    emissive["materials"][0]["emissiveFactor"] = json!([0., 0., 1.]);
    assert!(pixel(emissive)[2] > standard[2] + 40);
    let mut normal = doc.clone();
    normal["materials"][0]["normalTexture"] = json!({"index":1});
    assert_ne!(standard, pixel(normal));
    let mut mask = doc.clone();
    mask["materials"][0]["alphaMode"] = json!("MASK");
    mask["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index":1});
    assert_eq!(pixel(mask)[3], 0);
    doc["materials"][0]["extensions"]["KHR_materials_unlit"] = json!({});
    doc["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_1"] = json!(1);
    doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"]["KHR_texture_transform"] =
        json!({"texCoord":1,"offset":[0.5,0.]});
    let shifted = pixel(doc);
    assert!(shifted[1] > 225 && shifted[0] < 40, "{shifted:?}");
}

#[test]
#[ignore = "Requires DX12 and original Blender test exports under target"]
fn blender_bundle_matches_embedded_and_verifies_companions() {
    let root = root();
    let dir = tempfile::tempdir_in(&root).unwrap();
    let lib = Library::open(dir.path().join("library")).unwrap();
    let separate = lib
        .import_bundle(
            &root.join("artist.gltf"),
            Source::default(),
            &[root.join("artist.bin"), root.join("Pattern.png")],
        )
        .unwrap();
    let embedded = lib
        .import(&root.join("artist.glb"), Source::default())
        .unwrap();
    let glb = Model::load(&lib, &embedded).unwrap();
    let gltf = Model::load(&lib, &separate).unwrap();
    for model in [&glb, &gltf] {
        assert_eq!(
            (model.joint_count(), model.texture_count(), model.triangles),
            (2, 1, 12)
        );
        assert_eq!(model.materials()[0].name, "Copper textile");
        assert!((model.materials()[0].roughness - 0.33).abs() < 1e-5);
        assert!((model.materials()[0].metallic - 0.47).abs() < 1e-5);
        assert_eq!(model.clips()[0].name, "ArmatureAction");
        // Factory Blender exports frames 1–25 at 24 fps, including its initial offset.
        assert!((model.clips()[0].duration - 25. / 24.).abs() < 1e-5);
    }
    let mut first = None;
    for (index, time) in [0., 0.25, 0.5, 0.75, 1.].into_iter().enumerate() {
        let v = View {
            clip: Some(0),
            time,
            skeleton: true,
            zoom: 1.3,
            ..View::default()
        };
        let a = glb.render_view(&v).unwrap();
        let b = gltf.render_view(&v).unwrap();
        assert!(a == b, "GLB and separate glTF differ at {time} s");
        assert!(covered(&a) > 100000);
        assert!(a.pixels().any(|p| p.0 == [65, 243, 248, 255]));
        if index == 2 {
            assert!(first.as_ref().unwrap() != &a);
            a.save(root.join("artist-mid.png")).unwrap();
        }
        first.get_or_insert(a);
    }
    let file = lib.path(&separate).unwrap();
    let texture = file.parent().unwrap().join("Pattern.png");
    assert!(
        texture
            .canonicalize()
            .unwrap()
            .starts_with(dir.path().canonicalize().unwrap())
    );
    fs::write(texture, b"changed in isolated test library").unwrap();
    assert!(Model::load(&lib, &separate).is_err());
    assert!(Model::load(&lib, &embedded).is_ok());
}
#[test]
#[ignore = "Requires DX12 and generated factory samples"]
fn factory_exports_load_across_interchange_formats() {
    let probes = PathBuf::from(std::env::var_os("MW_FORMAT_PROBES").unwrap());
    let dir = tempfile::tempdir_in(root()).unwrap();
    let lib = Library::open(dir.path().join("library")).unwrap();
    for name in ["box.obj", "box.ply", "box.fbx", "box.stl", "panel.tcraft"] {
        let a = lib.import(&probes.join(name), Source::default()).unwrap();
        let m = Model::load(&lib, &a).unwrap_or_else(|e| panic!("{name} {e}"));
        let frame = m.render_view(&View::default()).unwrap();
        println!(
            "{name} {} triangles, {} pixels",
            m.triangles,
            covered(&frame)
        );
        assert!(m.triangles > 0 && covered(&frame) > 5000);
        assert_eq!(a.sha256, lib.verify(&a.id).unwrap().sha256);
    }
}

#[test]
#[ignore = "Requires DX12"]
fn environment_lighting_tracks_selected_panorama_and_azimuth() {
    use mw_sdk::preview::Media;
    let mut doc = sample();
    doc["materials"][0]["pbrMetallicRoughness"] =
        json!({"baseColorFactor":[0.65,0.65,0.65,1.],"metallicFactor":0.,"roughnessFactor":0.1});
    let mut rough_doc = doc.clone();
    rough_doc["materials"][0]["pbrMetallicRoughness"]["roughnessFactor"] = json!(1.);
    let rough = load(rough_doc).unwrap();
    let m = load(doc).unwrap();
    let base = View {
        yaw: 0.,
        pitch: 0.,
        ..Default::default()
    };
    let render = |v: View| m.render_view(&v).unwrap()[(320, 320)].0;
    let studio = render(base);
    for (ext, format) in [
        ("hdr", image::ImageFormat::Hdr),
        ("exr", image::ImageFormat::OpenExr),
    ] {
        let sky = image::Rgb32FImage::from_fn(256, 128, |x, _| {
            if (64..192).contains(&x) {
                image::Rgb([3., 0.04, 0.02])
            } else {
                image::Rgb([0.02, 0.04, 3.])
            }
        });
        let mut png = Cursor::new(vec![]);
        sky.write_to(&mut png, format).unwrap();
        let media = Media::decode(png.into_inner(), ext).unwrap();
        let lighting = media.lighting();
        assert!(lighting.is_some());
        assert_eq!(lighting, media.lighting());
        drop(media);
        let v = View { lighting, ..base };
        let front = render(v);
        let back = render(View {
            light: std::f32::consts::PI,
            ..v
        });
        assert!(front[0] > 160 && front[2] < 70, "front {front:?}");
        assert!(back[2] > 160 && back[0] < 70, "back {back:?}");
        assert!(front[0].abs_diff(back[2]) < 4 && front[2].abs_diff(back[0]) < 4);
        let broad = rough.render_view(&v).unwrap()[(320, 320)].0;
        assert!(
            broad[2] > front[2] && broad[0] >= 200 && broad[1] < 60,
            "rough {broad:?}"
        );
        assert_eq!(render(base), studio);
    }
}
