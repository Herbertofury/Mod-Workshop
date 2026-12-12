//! Opt-in integration checks for public provider metadata, previews and
//! deliberately selected small downloads. No credentials, no installed library.
use mw_discovery::{TransferControl, details, download_controlled, preview, search_page, sources};
use sha2::{Digest, Sha256};
use std::{fs, time::Instant};

#[test]
#[ignore = "checks two bounded Commons API replies, original sound effects and local waveforms"]
fn commons_verified_recordings() {
    let page = search_page("", &["commons".into()], 20, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert_eq!(page.items.len(), 12);
    assert_eq!(
        page.items
            .iter()
            .map(|a| a.variants[0].bytes.unwrap())
            .sum::<u64>(),
        4_177_368
    );
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let stage = tempfile::tempdir_in(target).unwrap();
    for item in &page.items {
        assert!(!item.variants[0].url.contains('?'));
        assert_eq!(
            item.license_url,
            "https://creativecommons.org/publicdomain/zero/1.0/"
        );
        assert!(item.metadata["durationSeconds"].as_f64().unwrap() < 48.);
        let image = image::load_from_memory(&preview(item).unwrap()).unwrap();
        assert_eq!((image.width(), image.height()), (512, 192));
    }
    for (id, author, digest) in [
        (
            "34803865",
            "Mx. Granger",
            "3362b0bd105382bd8f5e0d268b8e7318233abd966c43449241bfee1f35b47c35",
        ),
        (
            "32225188",
            "Amada44",
            "3a00855408e16a823176c25052bc801b2f70023c382e75fa11d7d913609daa80",
        ),
    ] {
        let item = page.items.iter().find(|a| a.id == id).unwrap();
        assert_eq!(item.creator, author);
        checked_media(item, stage.path(), digest);
    }
}

fn checked_media(item: &mw_discovery::RemoteAsset, stage: &std::path::Path, expected: &str) {
    assert!(item.license == "CC0-1.0" && !item.creator.is_empty() && item.free);
    assert_eq!(
        mw_discovery::identify_url(&item.url).unwrap(),
        (item.source.clone(), item.id.clone())
    );
    assert!(item.metadata["user_rating"].is_null() && item.metadata["rating_count"].is_null());
    let file = &item.variants[0];
    let raw = preview(item).unwrap();
    let image = image::load_from_memory(&raw).unwrap();
    let receipt =
        mw_discovery::download(&item.source, &item.id, Some(&file.id), stage, |_, _| true).unwrap();
    let bytes = fs::read(receipt.path).unwrap();
    assert_eq!(receipt.sha256, expected);
    assert_eq!(file.bytes, Some(bytes.len() as u64));
    assert_eq!(item.metadata["sha256"], expected);
    if file.format == "ogg" {
        assert_eq!(bytes, mw_discovery::audio_preview(item).unwrap());
        let rate = u32::from_le_bytes(bytes[40..44].try_into().unwrap());
        let end = bytes.windows(4).rposition(|w| w == b"OggS").unwrap() + 6;
        let frames = u64::from_le_bytes(bytes[end..end + 8].try_into().unwrap());
        assert_eq!(item.metadata["frames"], frames);
        assert_eq!(item.metadata["sampleRate"], rate);
        assert_eq!(item.metadata["channels"], bytes[39]);
        assert_eq!(
            item.metadata["durationSeconds"].as_f64(),
            Some(frames as f64 / f64::from(rate))
        );
        assert!(image.width() >= 120);
    } else {
        assert_eq!(raw, bytes);
        assert_eq!(item.metadata["max_resolution"][0], image.width());
        assert_eq!(item.metadata["max_resolution"][1], image.height());
    }
    eprintln!(
        "{} {} bytes, {} × {} preview",
        item.id,
        bytes.len(),
        image.width(),
        image.height()
    );
}

#[test]
#[ignore = "checks the Superpowers Git tree, two PNGs and one Vorbis clip"]
fn superpowers_verified_assets() {
    let site = "superpowers".to_owned();
    let mut items = vec![];
    for offset in [0, 500] {
        let page = search_page("", std::slice::from_ref(&site), 500, offset);
        assert!(page.errors.is_empty(), "{:?}", page.errors);
        assert_eq!(page.providers[0].total, 839);
        items.extend(page.items);
    }
    assert_eq!(items.len(), 839);
    let count = |fmt: &str| items.iter().filter(|i| i.variants[0].format == fmt).count();
    assert_eq!((count("png"), count("ogg")), (762, 77));
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let stage = tempfile::tempdir_in(target).unwrap();
    for (id, hash) in [
        (
            "sparklin--medieval-fantasy--monsters--dragon",
            "938c05391ddeb48692a5b35b45c4fe3a24a4ab54556c387ac9ba02da29e63dd4",
        ),
        (
            "sparklin--ninja-adventure--sounds--menu-1",
            "df9e4489690fefd1e33cb4c75af24ff240b0e9a60268f2fbffd9b29c747e8b98",
        ),
        (
            "sparklin--rpg-battle-system--monster--slime--sprite-sheet-141x107",
            "4679b6cfeb276d828dca7f4c6e9032ed371b553af320cbeed05d639f7c90f9ee",
        ),
    ] {
        let item = items.iter().find(|i| i.id == id).unwrap();
        assert_eq!(item.creator, "Pixel-boy");
        checked_media(item, stage.path(), hash);
        let mut swapped = item.clone();
        swapped.preview_url = items[0].preview_url.clone();
        assert!(preview(&swapped).is_err());
    }
}

#[test]
#[ignore = "checks one public KayKit manifest, two small GLBs and the first-party pack artwork"]
fn kaykit_self_contained_models() {
    let source = "kaykit";
    let page = search_page("", &[source.into()], 300, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert_eq!(page.items.len(), 203);
    assert_eq!(
        page.items
            .iter()
            .map(|i| i.variants[0].bytes.unwrap())
            .sum::<u64>(),
        9_054_260
    );
    assert!(page.items.iter().all(|i| i.creator == "Kay Lousberg"
        && i.license == "CC0-1.0"
        && i.variants[0].bytes.unwrap() <= 256 << 10
        && i.variants[0].includes.is_empty()));
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let stage = tempfile::tempdir_in(target).unwrap();
    let icon = mw_discovery::site_icon(source, stage.path()).unwrap();
    let banner = image::load_from_memory(&preview(&page.items[0]).unwrap()).unwrap();
    assert_eq!((banner.width(), banner.height()), (600, 200));
    eprintln!(
        "KayKit 203 models, favicon {:?}, banner 600 × 200",
        image::image_dimensions(icon).unwrap()
    );
    for (id, size, hash) in [
        (
            "dungeon--barrel-large",
            44292,
            "9fae6a79056241baf253fe9272dc7a7ddb174e1caf153eb5013c58a596722148",
        ),
        (
            "dungeon--chest",
            81412,
            "f72fd2201cd42ad399928a0b7bcc34d5b0e6d0624aeaf824fef81852109955f8",
        ),
    ] {
        let item = page.items.iter().find(|i| i.id == id).unwrap();
        assert_eq!(
            mw_discovery::from_url(&item.url).unwrap().variants,
            item.variants
        );
        let glb = mw_discovery::glb_preview(item).unwrap();
        let receipt =
            mw_discovery::download(source, id, Some("glb"), stage.path(), |_, _| true).unwrap();
        assert_eq!(receipt.bytes, size);
        assert_eq!(receipt.sha256, hash);
        assert_eq!(glb, fs::read(receipt.path).unwrap());
        let n = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&glb[20..20 + n]).unwrap();
        let meshes = doc["meshes"].as_array().unwrap();
        let mut vertices = 0;
        let mut faces = 0;
        for mesh in meshes {
            for p in mesh["primitives"].as_array().unwrap() {
                let count = |idx: &serde_json::Value| {
                    doc["accessors"][idx.as_u64().unwrap() as usize]["count"]
                        .as_u64()
                        .unwrap()
                };
                vertices += count(&p["attributes"]["POSITION"]);
                faces += count(&p["indices"]) / 3;
            }
        }
        assert_eq!(item.metadata["stats"]["triangles"], faces);
        assert_eq!(item.metadata["stats"]["vertices"], vertices);
        assert_eq!(item.metadata["stats"]["meshes"], meshes.len());
        assert!(doc["buffers"][0]["uri"].is_null() && doc["images"][0]["uri"].is_null());
        let view = &doc["bufferViews"][doc["images"][0]["bufferView"].as_u64().unwrap() as usize];
        let at = 28 + n + view["byteOffset"].as_u64().unwrap_or_default() as usize;
        let image =
            image::load_from_memory(&glb[at..at + view["byteLength"].as_u64().unwrap() as usize])
                .unwrap();
        assert_eq!((image.width(), image.height()), (1024, 1024));
        let mut changed = item.clone();
        changed.url = page.items[0].url.clone();
        assert!(mw_discovery::glb_preview(&changed).is_err());
        eprintln!("{id} {size} bytes, {vertices} vertices, {faces} triangles");
    }
}

#[test]
#[ignore = "uses live public catalogs and preview CDNs"]
fn public_catalogs() {
    for (query, limit, offset) in [
        ("forest", 36, 0),
        ("forest", 36, 36),
        ("forest", 36, 0),
        ("wood", 4, 2),
        ("", 5, 0),
    ] {
        let now = Instant::now();
        let result = search_page(query, &[], limit, offset);
        eprintln!(
            "{query:?} +{offset} in {:?}: {:?}; {:?}",
            now.elapsed(),
            result.providers,
            result.errors
        );
        assert!(result.errors.is_empty());
        assert_eq!(result.providers.len(), sources().len());
        if query.is_empty() {
            let filter = mw_discovery::AssetFilter {
                license: Some("CC0".into()),
                commercial: Some(true),
                free: Some(true),
                ..Default::default()
            };
            assert!(
                result
                    .items
                    .iter()
                    .all(|asset| asset.matches_filter(&filter) == Some(true))
            );
            let mut filtered = result.clone();
            filtered.apply_filter(&mw_discovery::AssetFilter {
                format: Some("glb".into()),
                ..filter
            });
            assert!(filtered.items.iter().all(|item| matches!(
                item.source.as_str(),
                "3dassets"
                    | "huggingface"
                    | "ambientcg"
                    | "oga-kenney"
                    | "kitpile"
                    | "godot-library"
                    | "kaykit"
            )));
            assert_eq!(
                filtered
                    .providers
                    .iter()
                    .find(|p| p.source == "polyhaven")
                    .unwrap()
                    .unchecked,
                limit
            );
            let barn = mw_discovery::search_filtered_page(
                "barn",
                &["huggingface".into()],
                20,
                0,
                &mw_discovery::AssetFilter {
                    creator: Some("quaternius".into()),
                    ..Default::default()
                },
            );
            assert!(
                barn.items
                    .iter()
                    .any(|item| item.id == "quaternius--farmbuildings__Barn")
            );
        }
        for page in result.providers {
            let rows: Vec<_> = result
                .items
                .iter()
                .filter(|r| r.source == page.source)
                .collect();
            assert!(
                rows.iter()
                    .all(|r| r.free && r.license == "CC0-1.0" && !r.url.is_empty())
            );
            assert_eq!(rows.len(), page.returned);
            if matches!(page.source.as_str(), "polyhaven" | "ambientcg" | "3dassets") {
                for item in &rows {
                    assert!(
                        item.metadata["download_count"].is_u64(),
                        "{:?}",
                        item.metadata
                    );
                    assert!(item.published.is_some());
                    if page.source == "ambientcg" {
                        assert_eq!(
                            item.metadata["download_statistics"]["total"],
                            item.metadata["download_count"]
                        );
                    }
                }
            }
            assert_eq!(rows.len(), page.total.saturating_sub(offset).min(limit));
            if offset == 0 && (query.is_empty() || query == "forest" && !rows.is_empty()) {
                let first = rows.first().expect("no results in public catalog");
                let preview = preview(first).unwrap();
                eprintln!(
                    "  {} {} · {} preview bytes",
                    page.source,
                    first.id,
                    preview.len()
                );
            }
        }
    }
}

#[test]
#[ignore = "transfers selected free files including the Kelp Forest catalog discrepancy"]
fn public_files() {
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let stage = tempfile::tempdir_in(target).unwrap();
    let mut failures = Vec::new();
    for (source, id, variant) in [
        (
            "3dassets",
            "andean-terraces-and-stone-village-grinding-stone-1ca5c43d",
            "glb",
        ),
        (
            "3dassets",
            "underwater-reef-worlds-kelp-forest-55b5b2d9",
            "glb",
        ),
        ("polyhaven", "dirty_football", "gltf/1k/gltf"),
        ("polyhaven", "dirty_football", "blend/1k/blend"),
        ("ambientcg", "Wood099", "1K-JPG"),
        ("free-sound-effects", "kenney-interface-click-001", "ogg"),
        ("kitbitz", "halloween-kit:Mushroom medium", "svg"),
        ("kitbitz", "city-kit:Building 01@2x", "png2x"),
        ("kenney", "match3--sprites--tiles--tile-gem", "png"),
        ("kenney", "platformer--sounds--coin", "ogg"),
        ("github-icons", "pinhead--heart", "svg"),
        ("github-icons", "maki--aerialway", "svg"),
        ("github-icons", "temaki--abseiling", "svg"),
        ("oga-kenney", "art--tiny-city--4cb2522d35f3add6", "png"),
        ("oga-kenney", "models--cube-pets--af2594bd1d5664d1", "glb"),
        ("oga-kenney", "models--food-kit--ced170c6b3cbfc2e", "glb"),
        (
            "oga-kenney",
            "cues--85-short-music-jingles--20243cf45c656b84",
            "ogg",
        ),
        (
            "oga-kenney",
            "cues--50-rpg-sound-effects--81445cb784fd024e",
            "ogg",
        ),
        (
            "oga-kenney",
            "art--platformer-pack-redux-360-assets--a8c2692a49e0c440",
            "png",
        ),
        (
            "oga-kenney",
            "art--ui-pack-rpg-extension--704cfe2cf5cdf9be",
            "png",
        ),
        ("huggingface", "quaternius--farmbuildings__Barn", "engine"),
        ("huggingface", "quaternius--animatedfish__Dolphin", "engine"),
        ("huggingface", "kenney--nature-kit__bed", "web"),
        ("huggingface", "kinemiq--free-game-animations", "fbx"),
        ("huggingface", "kinemiq--free-game-animations", "glb"),
        (
            "blender",
            "rileyb3d--quorum-soap-dispenser-4805450",
            "blend",
        ),
        ("blender", "poly-haven--rubber_duck_toy", "blend"),
        ("blender", "ambientcg--DaySkyHDRI013B_1K-packed", "blend"),
        ("blender", "charge--M-guards_chair_meshing", "blend"),
        ("blender", "cube-diorama--cube_diorama", "blend"),
        (
            "blender",
            "cartesian-caramel-everyday-nodes--5-2-Everyday-Geometry-Node-Assets-v5",
            "blend",
        ),
    ] {
        let start = Instant::now();
        let result = (|| -> Result<(), String> {
            let item = details(source, id)?;
            if source == "kitbitz" && variant == "svg"
                || matches!(source, "huggingface" | "oga-kenney")
            {
                let from_url = mw_discovery::from_url(&item.url)?;
                assert_eq!(from_url.id, id);
                assert_eq!(from_url.variants, item.variants);
            }
            let selected = item
                .variants
                .iter()
                .find(|v| v.id == variant)
                .ok_or_else(|| format!("Missing {variant}"))?;
            let expected = selected.total_bytes().unwrap();
            assert!(expected < 12 * 1024 * 1024);
            if source == "blender" {
                assert_eq!(mw_discovery::from_url(&selected.url)?.id, id);
            }
            let preview = if id == "kinemiq--free-game-animations" {
                assert!(item.preview_url.is_none());
                assert!(selected.matches_format(variant));
                assert!(selected.matches_format("zip"));
                Vec::new()
            } else if id.starts_with("cartesian-caramel-everyday-nodes--") {
                assert!(item.preview_url.is_none());
                assert!(item.metadata["thumbnail_sha256"].is_null());
                assert_eq!(item.metadata["member_count"], 17);
                Vec::new()
            } else {
                preview(&item)?
            };
            let mut progress = 0;
            let control =
                TransferControl::with_limits(expected, std::time::Duration::from_secs(90));
            let mut paused_at = None;
            let mut resume_thread = None;
            let receipt =
                download_controlled(&item, variant, stage.path(), &control, |n, total| {
                    assert_eq!(total, Some(expected));
                    progress = n;
                    if source == "ambientcg"
                        && n > 128 * 1024
                        && n < expected
                        && paused_at.is_none()
                    {
                        paused_at = Some(n);
                        let other = control.clone();
                        control.pause();
                        resume_thread = Some(std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_millis(120));
                            other.resume();
                        }));
                    }
                    true
                })?;
            if source == "ambientcg" {
                resume_thread
                    .expect("missing resume operation")
                    .join()
                    .unwrap();
                assert_eq!(Some(control.resumed_bytes()), paused_at);
                eprintln!(
                    "  ZIP resumed at {} bytes with the same version and checksum",
                    control.resumed_bytes()
                );
                assert_eq!(
                    receipt.sha256,
                    "0079225aac7c93679f1a263a79f1d698c15069cea6e5898a262a489083eb7558"
                );
            }
            assert_eq!(progress, expected);
            assert_eq!(receipt.bytes, selected.bytes.unwrap());
            if source == "blender" {
                assert_eq!(item.metadata["sha256"], receipt.sha256);
                if item.preview_url.is_some() {
                    assert_eq!(
                        item.metadata["thumbnail_sha256"],
                        format!("{:x}", Sha256::digest(&preview))
                    );
                }
                if id == "cube-diorama--cube_diorama" {
                    assert_eq!(item.metadata["member_count"], 46);
                    assert_eq!(item.kind, "Scene");
                }
            }
            assert_eq!(receipt.dependencies.len(), selected.includes.len());
            if source == "oga-kenney" {
                assert_eq!(item.creator, "Kenney");
                assert_eq!(item.metadata["publisher"], "Zuujis");
                assert_eq!(item.metadata["sha256"], receipt.sha256);
                assert!(
                    item.metadata["original_url"]
                        .as_str()
                        .unwrap()
                        .starts_with("https://opengameart.org/content/")
                );
                match variant {
                    "png" => assert_eq!(fs::read(&receipt.path).unwrap(), preview),
                    "ogg" => assert_eq!(
                        mw_discovery::waveform(&fs::read(&receipt.path).unwrap())?,
                        preview
                    ),
                    "glb" => {
                        assert_eq!(receipt.dependencies.len(), 1);
                        assert_eq!(
                            item.metadata["thumbnail_sha256"],
                            format!("{:x}", Sha256::digest(&preview))
                        );
                        let glb = fs::read(&receipt.path).unwrap();
                        let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
                        let scene: serde_json::Value =
                            serde_json::from_slice(&glb[20..20 + len]).unwrap();
                        let uri = scene["images"][0]["uri"].as_str().unwrap();
                        assert_eq!(
                            receipt.path.parent().unwrap().join(uri),
                            receipt.dependencies[0].path
                        );
                        assert_eq!(
                            item.metadata["dependency_sha256"][uri],
                            receipt.dependencies[0].sha256
                        );
                    }
                    _ => panic!("new format requires evidence"),
                }
                let artwork = image::load_from_memory(&preview).unwrap();
                assert!(artwork.width() >= 32 && artwork.height() >= 32);
                if id.contains("tiny-city") {
                    assert_eq!(receipt.bytes, 3974);
                    assert_eq!(
                        receipt.sha256,
                        "2d39ee92a1deb20e54fab59c6b4742d8c6414b26c4b27c73f97eb520072b4c16"
                    );
                    assert_eq!(
                        item.metadata["original_url"],
                        "https://opengameart.org/content/tiny-city"
                    );
                }
            }
            if source == "3dassets" && id.starts_with("underwater-reef-") {
                assert_eq!(receipt.bytes, 469_984);
                assert_eq!(
                    receipt.sha256,
                    "063c5af87d3b8a37120d3d0b66e4e314b88d860f895c1979baf15f75f39f699f"
                );
            }
            if variant == "svg" {
                let rendered = mw_discovery::svg_preview(&fs::read(&receipt.path).unwrap())?;
                assert!(rendered.starts_with(b"\x89PNG"));
            }
            if source == "huggingface" {
                let serialized = serde_json::to_string(&receipt).unwrap();
                assert!(!serialized.contains("cdn.hf.co"));
                assert!(item.metadata["original_url"].is_string());
                if id == "kinemiq--free-game-animations" {
                    assert_eq!(item.metadata["variant_sha256"][variant], receipt.sha256);
                    assert_eq!(item.metadata["clip_count"], 35);
                }
                if id == "quaternius--animatedfish__Dolphin" {
                    assert_eq!(expected, 57_520);
                    assert_eq!(item.metadata["animated"], true);
                    assert_eq!(item.metadata["rigged"], true);
                    let glb = fs::read(&receipt.path).unwrap();
                    assert_eq!(&glb[16..20], b"JSON");
                    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
                    let scene: serde_json::Value =
                        serde_json::from_slice(&glb[20..20 + length]).unwrap();
                    assert_eq!(scene["animations"][0]["name"], "Swim");
                    assert!(!scene["skins"][0]["joints"].as_array().unwrap().is_empty());
                    assert!(
                        !scene["animations"][0]["channels"]
                            .as_array()
                            .unwrap()
                            .is_empty()
                    );
                    let result =
                        search_page("swim rigged animation", &["huggingface".into()], 50, 0);
                    assert!(result.items.iter().any(|asset| asset.id == id));
                } else if variant == "engine" {
                    assert_eq!(expected, 116_676);
                    assert_eq!(
                        receipt.sha256,
                        "1d1caa5a97ec28436cd4379072b371771ae1387a2c25960c8bc33915086dfaf6"
                    );
                }
            }
            if variant == "blend/1k/blend" {
                assert_eq!(receipt.bytes, 1_736_192);
                assert_eq!(receipt.dependencies.len(), 3);
                assert_eq!(expected, 3_530_774);
                let filter = mw_discovery::AssetFilter {
                    format: Some(".blend".into()),
                    ..Default::default()
                };
                assert_eq!(item.matches_filter(&filter), Some(true));
                for file in &receipt.dependencies {
                    assert!(
                        file.path
                            .starts_with(receipt.path.parent().unwrap().join("textures"))
                    );
                }
            }
            if variant == "ogg" {
                let cue = mw_discovery::audio_preview(&item)?;
                assert_eq!(cue, fs::read(&receipt.path).unwrap());
                assert_eq!(mw_discovery::waveform(&cue)?, preview);
                assert_eq!(item.metadata["sha256"], receipt.sha256);
            }
            assert_eq!(
                receipt.sha256,
                format!("{:x}", Sha256::digest(fs::read(&receipt.path).unwrap()))
            );
            for file in &receipt.dependencies {
                assert_eq!(
                    file.sha256,
                    format!("{:x}", Sha256::digest(fs::read(&file.path).unwrap()))
                );
            }
            eprintln!(
                "{source} {id} {variant}: preview={} total={expected} main_sha256={} dependencies={} elapsed={:?}",
                preview.len(),
                receipt.sha256,
                receipt.dependencies.len(),
                start.elapsed()
            );
            Ok(())
        })();
        if let Err(error) = result {
            failures.push(format!("{source} {id} {variant} {error}"))
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
#[ignore = "checks all rated loops and reads eight selected WAV ranges per invocation"]
fn historical_loop_metrics_and_selected_ranges() {
    let site = "freesound-loops";
    let page = search_page("", &[site.into()], 32, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert_eq!(page.items.len(), 32);
    // Four independent, explicitly selected groups keep live checks within
    // the public service's per-minute guest budget.
    let group = std::env::var("MW_LOOP_TEST_PAGE")
        .ok()
        .map_or(0, |v| v.parse::<usize>().unwrap());
    assert!(group < 4);
    let mut ids = page
        .items
        .iter()
        .map(|item| item.id.as_str())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 32);
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let folder = tempfile::tempdir_in(target).unwrap();
    let mut total = 0;
    for item in &page.items {
        assert_eq!(
            mw_discovery::identify_url(&item.url).unwrap(),
            (site.into(), item.id.clone())
        );
        assert!(item.free);
        assert_eq!(item.license, "CC0-1.0");
        assert_eq!(item.metadata["dataset_license"], "CC-BY-4.0");
        assert_eq!(item.metadata["metrics_release_date"], "2020-07-30");
        assert!(
            item.metadata["user_rating"]
                .as_f64()
                .is_some_and(|n| (0.0..=5.0).contains(&n))
        );
        assert!(item.metadata["rating_count"].as_u64().unwrap() > 0);
        assert_eq!(item.metadata["bitrate"], 705600);
        let thumb = preview(item).unwrap();
        assert!(thumb.starts_with(b"\x89PNG"));
        if !ids[group * 8..group * 8 + 8].contains(&item.id.as_str()) {
            continue;
        }
        total += item.metadata["member_range_bytes"].as_u64().unwrap();
        let wav = if item.id == "150088" {
            assert_eq!(item.metadata["download_count"], 10072);
            assert_eq!(item.metadata["rating_count"], 53);
            assert_eq!(item.metadata["rating_max"], 5);
            assert_eq!(item.creator, "Vicces1212");
            assert!(
                (item.metadata["user_rating"].as_f64().unwrap() - 4.58490566037736).abs()
                    < 0.000001
            );
            assert!(
                !serde_json::to_string(item)
                    .unwrap()
                    .contains("FSL10K.zip/content")
            );
            let receipt = mw_discovery::download_checkpointed(
                item,
                "wav",
                folder.path(),
                &folder.path().join("cache"),
                &TransferControl::default(),
                |_, _| true,
            )
            .unwrap();
            assert_eq!(
                receipt.sha256,
                "9ff49c2e4640b18935d511b4cefab6852336f80d075b30356cc608b08e116540"
            );
            fs::read(receipt.path).unwrap()
        } else {
            mw_discovery::audio_preview(item).unwrap()
        };
        assert_eq!(
            format!("{:x}", Sha256::digest(&wav)),
            item.metadata["sha256"]
        );
        assert_eq!(thumb, mw_discovery::waveform(&wav).unwrap());
        eprintln!(
            "{} {} verified {} bytes, {} votes, {} downloads",
            site,
            item.id,
            wav.len(),
            item.metadata["rating_count"],
            item.metadata["download_count"]
        );
    }
    eprintln!("Total reviewed ZIP member range bytes {total}");
    assert!(total < 2 << 20);
}

#[test]
#[ignore = "checks the Godot records, two publisher pack thumbnails and two original animated GLBs"]
fn godot_verified_characters() {
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let temp = tempfile::tempdir_in(target).unwrap();
    let site = "godot-library";
    let page = search_page("", &[site.into()], 16, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert_eq!(page.items.len(), 9);
    for item in &page.items {
        assert_eq!(item.creator, "Kay Lousberg");
        assert_eq!(item.license, "CC0-1.0");
        assert_eq!(
            mw_discovery::identify_url(&item.url).unwrap(),
            (site.to_string(), item.id.clone())
        );
        assert_eq!(item.variants.len(), 1);
        assert_eq!(item.variants[0].id, "glb");
        assert!(item.metadata["user_rating"].is_null());
        assert_eq!(item.metadata["max_resolution"][0], 1024);
        assert_eq!(item.metadata["stats"]["bones"], 41);
        assert!(
            item.metadata["license_document_sha256"]
                .as_str()
                .is_some_and(|s| s.len() == 64)
        );
    }
    for (id, expected_size, clips) in [
        ("godot-2129--mage", 3_589_240, 76),
        ("godot-2566--skeleton-mage", 4_761_048, 95),
    ] {
        let item = page.items.iter().find(|m| m.id == id).unwrap();
        let thumbnail = preview(item).unwrap();
        assert!(thumbnail.starts_with(b"\x89PNG"));
        let mut swapped = item.clone();
        swapped.preview_url = page
            .items
            .iter()
            .find(|r| r.version != item.version)
            .unwrap()
            .preview_url
            .clone();
        assert!(preview(&swapped).is_err());
        let receipt = download_controlled(
            item,
            "glb",
            temp.path(),
            &TransferControl::default(),
            |_, _| true,
        )
        .unwrap();
        assert_eq!(receipt.bytes, expected_size);
        assert_eq!(receipt.sha256, item.metadata["sha256"]);
        assert!(receipt.dependencies.is_empty());
        let bytes = fs::read(receipt.path).unwrap();
        assert_eq!(&bytes[..4], b"glTF");
        let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let model: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
        assert_eq!(model["animations"].as_array().unwrap().len(), clips);
        assert_eq!(item.metadata["stats"]["animations"], clips);
        assert!(model["images"][0]["bufferView"].is_u64());
        eprintln!(
            "{site} {id} verified {expected_size} bytes, {clips} animations, {} preview bytes",
            thumbnail.len()
        );
    }
    let icon = mw_discovery::site_icon(site, temp.path()).unwrap();
    assert_eq!(
        mw_discovery::cached_site_icon(site, temp.path()).unwrap(),
        Some(icon.clone())
    );
    eprintln!(
        "Godot site icon {:?}",
        image::image_dimensions(icon).unwrap()
    );
}

#[test]
#[ignore = "checks public pinned release metadata and duplicate attribution"]
fn mirrored_sheet_provenance() {
    let source = ["oga-kenney".to_string()];
    let mut page = search_page("", &source, 500, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    let mut next = page.providers[0].next_offset;
    while let Some(offset) = next {
        let rest = search_page("", &source, 500, offset);
        assert!(rest.errors.is_empty());
        next = rest.providers[0].next_offset;
        assert!(next.is_none_or(|n| n > offset));
        page.items.extend(rest.items);
    }
    let count = |kind: &str| {
        page.items
            .iter()
            .filter(|row| row.variants[0].format == kind)
            .count()
    };
    assert_eq!(count("png"), 505);
    assert_eq!(count("glb"), 2818);
    assert_eq!(count("ogg"), 236);
    let mut textures = 0;
    for asset in page.items.iter().filter(|a| a.variants[0].id == "glb") {
        assert_eq!(
            asset
                .variants
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>(),
            ["glb", "fbx", "obj"]
        );
        let count = asset.variants[0].includes.len();
        assert!(count <= 1);
        assert_eq!(asset.variants[1].includes.len(), count);
        assert_eq!(asset.variants[2].includes.len(), count + 1);
        textures += count;
    }
    assert_eq!(textures, 2816);
    eprintln!(
        "Original files by format: {} PNG, {} Ogg, {} model sets with GLB/FBX/OBJ ({textures} textured)",
        count("png"),
        count("ogg"),
        count("glb")
    );
    let mut hashes = std::collections::HashSet::new();
    let mut packs = std::collections::HashSet::new();
    let mut records = 0;
    for item in &page.items {
        assert!(hashes.insert(item.metadata["sha256"].as_str().unwrap()));
        packs.insert(item.metadata["original_url"].as_str().unwrap());
        if let Some(refs) = item.metadata["same_content"].as_array() {
            assert!(refs.len() > 1);
            for r in refs {
                let (provider, id) =
                    mw_discovery::identify_url(r["url"].as_str().unwrap()).unwrap();
                assert_eq!(provider, source[0]);
                assert_eq!(r["id"], id);
                assert_eq!(r["creator"], "Kenney");
                packs.insert(r["original_url"].as_str().unwrap());
            }
            records += refs.len();
        } else {
            records += 1;
        }
    }
    eprintln!(
        "OpenGameArt via Zuujis {} unique files across {} entries in {} packs",
        hashes.len(),
        records,
        packs.len()
    );
    assert!(records > hashes.len());
}

#[test]
#[ignore = "downloads a verified Blender thumbnail input from each of five public releases"]
fn mirrored_blend_previews() {
    let source = "oga-quaternius";
    let page = search_page("", &[source.to_owned()], 100, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert_eq!(page.items.len(), 55);
    for asset in &page.items {
        assert_eq!(
            asset
                .variants
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>(),
            ["blend", "fbx", "obj"]
        );
        assert_eq!(asset.variants[2].includes.len(), 1);
        assert_eq!(asset.variants[2].includes[0].format, "mtl");
    }
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let stage = tempfile::tempdir_in(target).unwrap();
    for (id, filename) in [
        (
            "blend--animated-animales-low-poly--3adf631bcb0115a5",
            "Cat.blend",
        ),
        ("blend--animated-fish--4c5128571357785d", "Dolphin.blend"),
        ("blend--furniture-low-poly--e30ebc9e99ea2293", "Bed.blend"),
        (
            "blend--lowpoly-animated-farm-animal-pack--187bb2ac8b3814f7",
            "Cow.blend",
        ),
        (
            "blend--lowpoly-nature-pack--c2a1521deff9c383",
            "Bush1.blend",
        ),
    ] {
        let item = page.items.iter().find(|a| a.id == id).unwrap();
        assert_eq!(item.creator, "Quaternius");
        assert_eq!(item.variants[0].filename, filename);
        assert_eq!(
            mw_discovery::identify_url(&item.url).unwrap(),
            (source.into(), id.into())
        );
        let png = preview(item).unwrap();
        let pixels = image::load_from_memory(&png).unwrap().into_rgba8();
        assert!(pixels.width() >= 32 && pixels.height() >= 32);
        let corner = pixels.get_pixel(0, 0);
        assert!(pixels.pixels().any(|pixel| pixel != corner));
        eprintln!(
            "{filename} {:?} embedded PNG {} bytes",
            pixels.dimensions(),
            png.len()
        );
        if filename == "Dolphin.blend" {
            let receipt =
                mw_discovery::download(source, id, Some("blend"), stage.path(), |_, _| true)
                    .unwrap();
            assert_eq!(receipt.bytes, 539900);
            assert_eq!(
                receipt.sha256,
                "875fd6451f3ea286a47ab8a49aaf41890628f80debef840f41b6e87284d3a1bd"
            );
            let bytes = fs::read(receipt.path).unwrap();
            assert_eq!(mw_blend::thumbnail(&bytes).unwrap(), pixels);
            for (variant, hash) in [
                (
                    "fbx",
                    "4b6f1ff9487bf25bd3dd7e3397723a356579ee9e3d62e915f978c003ee41644f",
                ),
                (
                    "obj",
                    "55fa0ed3a84b5a71a920729ae773babc5cb035b08663250f8bf3ae0310b7e5f0",
                ),
            ] {
                let selected =
                    mw_discovery::download(source, id, Some(variant), stage.path(), |_, _| true)
                        .unwrap();
                assert_eq!(selected.sha256, hash);
                assert_eq!(selected.asset.metadata["sha256"], hash);
                assert_eq!(selected.asset.metadata["variant_sha256"][variant], hash);
                let raw = fs::read(&selected.path).unwrap();
                if variant == "fbx" {
                    assert!(raw.starts_with(b"Kaydara FBX Binary"));
                    assert!(raw.windows(14).any(|w| w == b"AnimationStack"));
                } else {
                    assert_eq!(selected.dependencies.len(), 1);
                    let mtl = &selected.dependencies[0];
                    assert_eq!(
                        selected.asset.metadata["dependency_sha256"]["Dolphin.mtl"],
                        mtl.sha256
                    );
                    assert_eq!(mtl.bytes, 411);
                    assert!(
                        std::str::from_utf8(&raw)
                            .unwrap()
                            .lines()
                            .any(|line| line == "mtllib Dolphin.mtl")
                    );
                }
                eprintln!(
                    "Dolphin {variant} verified {} bytes",
                    selected.variant.total_bytes().unwrap()
                );
            }
        }
    }
}

#[test]
#[ignore = "checks the official Kitpile API, three small file versions and first-party artwork"]
fn kitpile_verified_offers() {
    let source = "kitpile";
    let page = search_page("", &[source.to_owned()], 300, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert!(page.items.len() >= 90);
    let count = |label: &str| {
        page.items
            .iter()
            .filter(|item| item.variants[0].format == label)
            .count()
    };
    eprintln!(
        "Kitpile {} offers, {} PNG, {} GLB, {} with AI disclosure, {} animated",
        page.items.len(),
        count("png"),
        count("glb"),
        page.items
            .iter()
            .filter(|item| item.metadata["ai_generated"] == true)
            .count(),
        page.items
            .iter()
            .filter(|item| item.metadata["animated"] == true)
            .count()
    );
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let stage = tempfile::tempdir_in(target).unwrap();
    let logo = mw_discovery::site_icon(source, stage.path()).unwrap();
    eprintln!(
        "Kitpile favicon {:?}",
        image::image_dimensions(&logo).unwrap()
    );
    for (id, format, bytes, hash) in [
        (
            "pixel-oak-tree-1",
            "png",
            2436,
            "710bccb4e703b33cd1a6b4de48e3980f42e093da81a177a13053d018fc731372",
        ),
        (
            "wooden-mugs-30",
            "glb",
            47292,
            "f7e4a2bccd866372d19a7d371e3d45f28497b3561c86ebe701830a2b381eda8e",
        ),
        (
            "mage-19",
            "glb",
            981252,
            "473663c92ef3f3940bde4202dcede5c8c301b2ffac28855641bb4f10a2b5be7d",
        ),
    ] {
        let item = page.items.iter().find(|item| item.id == id).unwrap();
        assert_eq!(item.metadata["ai_generated"], id == "pixel-oak-tree-1");
        assert!(item.metadata["download_count"].is_u64());
        assert!(item.published.is_some());
        assert_eq!(item.version.as_deref(), Some(&hash[..12]));
        assert_eq!(item.metadata["delivery"]["bits"], 48);
        assert!(item.metadata["sha256"].is_null());
        assert_eq!(
            mw_discovery::from_url(&item.url).unwrap().variants,
            item.variants
        );
        let png = preview(item).unwrap();
        let image = image::load_from_memory(&png).unwrap();
        assert!(image.width() >= 16 && image.height() >= 16);
        let receipt =
            mw_discovery::download(source, id, Some(format), stage.path(), |_, _| true).unwrap();
        assert_eq!(receipt.sha256, hash);
        assert_eq!(receipt.bytes, bytes);
        if id == "mage-19" {
            let glb = fs::read(&receipt.path).unwrap();
            let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
            let gltf: serde_json::Value = serde_json::from_slice(&glb[20..20 + len]).unwrap();
            let clips = gltf["animations"].as_array().unwrap();
            assert_eq!(clips.len(), 25);
            assert_eq!(item.metadata["clip_count"], clips.len());
            assert!(gltf["images"][0]["bufferView"].is_u64());
        }
        eprintln!(
            "{id} {} {format} {bytes} bytes verified, {} preview bytes, {} downloads",
            item.creator,
            png.len(),
            item.metadata["download_count"]
        );
    }
}
