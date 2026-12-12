//! Opt-in integration checks for public provider metadata, previews and
//! deliberately selected small downloads. No credentials, no installed library.
use mw_discovery::{TransferControl, details, download_controlled, preview, search_page, sources};
use sha2::{Digest, Sha256};
use std::{fs, time::Instant};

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
                "3dassets" | "huggingface" | "ambientcg"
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
                assert_eq!(fs::read(&receipt.path).unwrap(), preview);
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
#[ignore = "reads only the eight explicitly reviewed, digest-bound CC0 WAV ranges (under 1 MiB compressed in total)"]
fn historical_loop_metrics_and_selected_ranges() {
    let site = "freesound-loops";
    let page = search_page("", &[site.into()], 32, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    assert_eq!(page.items.len(), 8);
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
        total += item.metadata["member_range_bytes"].as_u64().unwrap();
        let thumb = preview(item).unwrap();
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
    assert!(total < 1 << 20);
}

#[test]
#[ignore = "checks public pinned release metadata and duplicate attribution"]
fn mirrored_sheet_provenance() {
    let source = ["oga-kenney".to_string()];
    let mut page = search_page("", &source, 500, 0);
    assert!(page.errors.is_empty(), "{:?}", page.errors);
    let rest = search_page("", &source, 500, page.providers[0].next_offset.unwrap());
    assert!(rest.errors.is_empty());
    page.items.extend(rest.items);
    assert_eq!(page.items.len(), 505);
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
        "OpenGameArt via Zuujis {} unique PNG sheets across {} entries in {} packs",
        hashes.len(),
        records,
        packs.len()
    );
    assert!(records > hashes.len());
}
