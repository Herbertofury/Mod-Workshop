//! KayKit's original Dungeon Remastered 1.0 pack. The public manifest
//! contains hashes for every approved file. No archive or scripts are used.
use super::*;

pub(super) const RELEASE: [Pack; 1] = [Pack {
    key: "dungeon",
    name: "KayKit Dungeon Remastered",
    repo: "KayKit-Game-Assets/KayKit-Dungeon-Remastered-1.0",
    commit: "b0ca9bd96a8072ab36a3a5464f00ed1e06a16d07",
    proof: "addons/kaykit_dungeon_remastered/Assets/LICENSE.txt",
    proof_hash: "xfF6v2GXMfV/a7/0UPZIQhRgXBOqlrt1u8/HCTCUH/c=",
    scope_hash: "76100c8c37ec013bc3e2f631e98b3a6986658c8ff8bd07b311d5019037b686fd",
}];
pub(crate) const BANNER: &str =
    "https://img.itch.zone/aW1nLzExNjQzMTQ2LnBuZw==/original/VSmSPQ.png";
const BANNER_SHA: &str = "b63aba8f1201843e4652119f6952e40639c4f7be7dc4dd2bb617726577a2f9e2";
const ROOT: &str = "addons/kaykit_dungeon_remastered/Assets/gltf/";
const MAX: u64 = 256 << 10;

fn model(path: &str) -> Option<(&'static str, u16, u16, u8)> {
    let file = path.strip_prefix(ROOT)?;
    let index = MODELS.binary_search_by_key(&file, |entry| entry.0).ok()?;
    Some(MODELS[index])
}
fn name(file: &str) -> &str {
    file.strip_suffix(".gltf.glb")
        .or_else(|| file.strip_suffix(".glb"))
        .unwrap_or("")
}
pub(super) fn member_id(pack: Pack, path: &str) -> Option<String> {
    let stem = name(model(path)?.0);
    Some(format!(
        "{}--{}",
        pack.key,
        stem.replace('_', "-").to_ascii_lowercase()
    ))
}
pub(super) fn parse(
    pack: Pack,
    entries: BTreeMap<&str, (String, u64, &str)>,
) -> Result<Vec<RemoteAsset>> {
    if entries.len() != MODELS.len() {
        return Err("Incomplete KayKit release".into());
    }
    let license = hash_hex(pack.proof_hash)?;
    super::proof(Source::KayKit, pack, pack.proof, &license)?;
    let mut items = Vec::with_capacity(entries.len());
    for (path, (id, bytes, digest)) in entries {
        let (file, vertices, triangles, meshes) = model(path).ok_or("Unknown KayKit member")?;
        if bytes > MAX {
            return Err("KayKit model exceeds the reviewed size".into());
        }
        let title = name(file).replace('_', " ");
        let kind = if ["wall ", "floor ", "stairs "]
            .iter()
            .any(|prefix| title.starts_with(prefix))
        {
            "Modular 3D Model"
        } else {
            "3D Prop"
        };
        let mut item = initial(Source::KayKit, &id, &title, kind, &pack.github(pack.proof))?;
        item.creator = "Kay Lousberg".into();
        item.url = pack.github(path);
        item.published = Some("2023-03-13".into());
        item.version = Some(pack.commit.into());
        item.tags = [
            "KayKit", "fantasy", "low poly", "modular", "dungeon", "3D", "glTF",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        item.description = format!(
            "Dungeon Remastered by Kay Lousberg. {triangles} triangles and one embedded 1024 × 1024 color atlas."
        );
        item.preview_url = Some(BANNER.into());
        item.metadata = json!({
            "collection":pack.name, "creator_url":"https://kaylousberg.com/",
            "publisher":"KayKit Game Assets","repository":format!("https://github.com/{}",pack.repo),
            "listing_url":"https://kaylousberg.itch.io/kaykit-dungeon-remastered",
            "source_revision":pack.commit, "release_version":"1.0","original_filename":file,
            "info_url":pack.index_url()?.as_str(),"relative_path":path,
            "published_scope":"Creation date in the author's release license",
            "updated":"2023-09-29T13:31:42Z","updated_scope":"Repository release commit",
            "license_evidence":"Publisher license at the exact release commit",
            "license_document_sha256":license,"license_scope":"Original public GLB and embedded texture",
            "sha256":hash_hex(digest)?,"release_manifest_sha256":pack.scope_hash,
            "thumbnail_sha256":BANNER_SHA,"preview_scope":"Publisher pack banner or local render of verified GLB",
            "stats":{"meshes":meshes,"vertices":vertices,"triangles":triangles,
                "animations":0,"bones":0,"materials":1,"textures":1},
            "max_resolution":[1024,1024],"resolution_scope":"Embedded PNG atlas",
            "stats_evidence":"Measured from the reviewed original GLB"
        });
        item.variants.push(Variant {
            id: "glb".into(),
            filename: file.into(),
            format: "glb".into(),
            bytes: Some(bytes),
            url: pack.raw(path),
            ..Default::default()
        });
        items.push(item);
    }
    Ok(items)
}

/// Return one verified self-contained GLB for rendering a visible KayKit tile.
/// No local import, library mutation or request for the rest of the pack.
pub fn glb_preview(asset: &RemoteAsset) -> Result<Vec<u8>> {
    if asset.source != Source::KayKit.id()
        || asset.version.as_deref() != Some(RELEASE[0].commit)
        || asset.preview_url.as_deref() != Some(BANNER)
        || crate::identify_url(&asset.url)? != (asset.source.clone(), asset.id.clone())
    {
        return Err("Expected a reviewed KayKit model".into());
    }
    crate::transfer::verified_clip(asset, "glb")
}

// Sorted original filenames, POSITION vertices, indexed triangles and meshes.
// Each approved file has one embedded PNG atlas, one material and no animations.
// These counts bind to the exact file set verified by RELEASE[0].scope_hash.
const MODELS: [(&str, u16, u16, u8); 203] = [
    ("banner_blue.gltf.glb", 205, 97, 1),
    ("banner_brown.gltf.glb", 205, 97, 1),
    ("banner_green.gltf.glb", 205, 97, 1),
    ("banner_patternA_blue.gltf.glb", 232, 110, 1),
    ("banner_patternA_brown.gltf.glb", 232, 110, 1),
    ("banner_patternA_green.gltf.glb", 232, 110, 1),
    ("banner_patternA_red.gltf.glb", 232, 110, 1),
    ("banner_patternA_white.gltf.glb", 232, 110, 1),
    ("banner_patternA_yellow.gltf.glb", 232, 110, 1),
    ("banner_patternB_blue.gltf.glb", 205, 97, 1),
    ("banner_patternB_brown.gltf.glb", 205, 97, 1),
    ("banner_patternB_green.gltf.glb", 205, 97, 1),
    ("banner_patternB_red.gltf.glb", 205, 97, 1),
    ("banner_patternB_white.gltf.glb", 205, 97, 1),
    ("banner_patternB_yellow.gltf.glb", 205, 97, 1),
    ("banner_patternC_blue.gltf.glb", 205, 97, 1),
    ("banner_patternC_brown.gltf.glb", 205, 97, 1),
    ("banner_patternC_green.gltf.glb", 205, 97, 1),
    ("banner_patternC_red.gltf.glb", 205, 97, 1),
    ("banner_patternC_white.gltf.glb", 205, 97, 1),
    ("banner_patternC_yellow.gltf.glb", 205, 97, 1),
    ("banner_red.gltf.glb", 205, 97, 1),
    ("banner_shield_blue.gltf.glb", 1068, 639, 1),
    ("banner_shield_brown.gltf.glb", 1068, 639, 1),
    ("banner_shield_green.gltf.glb", 1068, 639, 1),
    ("banner_shield_red.gltf.glb", 1068, 639, 1),
    ("banner_shield_white.gltf.glb", 1068, 639, 1),
    ("banner_shield_yellow.gltf.glb", 1068, 639, 1),
    ("banner_thin_blue.gltf.glb", 172, 83, 1),
    ("banner_thin_brown.gltf.glb", 172, 83, 1),
    ("banner_thin_green.gltf.glb", 172, 83, 1),
    ("banner_thin_red.gltf.glb", 172, 83, 1),
    ("banner_thin_white.gltf.glb", 172, 83, 1),
    ("banner_thin_yellow.gltf.glb", 172, 83, 1),
    ("banner_triple_blue.gltf.glb", 549, 263, 1),
    ("banner_triple_brown.gltf.glb", 549, 263, 1),
    ("banner_triple_green.gltf.glb", 549, 263, 1),
    ("banner_triple_red.gltf.glb", 549, 263, 1),
    ("banner_triple_white.gltf.glb", 549, 263, 1),
    ("banner_triple_yellow.gltf.glb", 549, 263, 1),
    ("banner_white.gltf.glb", 205, 97, 1),
    ("banner_yellow.gltf.glb", 205, 97, 1),
    ("barrel_large.gltf.glb", 745, 561, 1),
    ("barrel_large_decorated.gltf.glb", 1570, 1047, 1),
    ("barrel_small.gltf.glb", 429, 207, 1),
    ("barrel_small_stack.gltf.glb", 2316, 1149, 1),
    ("barrier.gltf.glb", 180, 90, 1),
    ("barrier_colum_half.gltf.glb", 176, 86, 1),
    ("barrier_column.gltf.glb", 224, 110, 1),
    ("barrier_corner.gltf.glb", 260, 128, 1),
    ("barrier_half.gltf.glb", 84, 42, 1),
    ("bed_decorated.gltf.glb", 2162, 1410, 1),
    ("bed_floor.gltf.glb", 222, 232, 1),
    ("bed_frame.gltf.glb", 370, 304, 1),
    ("bottle_A_brown.gltf.glb", 256, 144, 1),
    ("bottle_A_green.gltf.glb", 266, 144, 1),
    ("bottle_A_labeled_brown.gltf.glb", 260, 144, 1),
    ("bottle_A_labeled_green.gltf.glb", 270, 144, 1),
    ("bottle_B_brown.gltf.glb", 256, 144, 1),
    ("bottle_B_green.gltf.glb", 266, 144, 1),
    ("bottle_C_brown.gltf.glb", 256, 144, 1),
    ("bottle_C_green.gltf.glb", 266, 144, 1),
    ("box_large.gltf.glb", 330, 188, 1),
    ("box_small.gltf.glb", 330, 188, 1),
    ("box_small_decorated.gltf.glb", 1565, 928, 1),
    ("box_stacked.gltf.glb", 3651, 2173, 1),
    ("candle.gltf.glb", 104, 66, 1),
    ("candle_lit.gltf.glb", 152, 120, 1),
    ("candle_melted.gltf.glb", 104, 66, 1),
    ("candle_thin.gltf.glb", 104, 66, 1),
    ("candle_thin_lit.gltf.glb", 152, 120, 1),
    ("candle_triple.gltf.glb", 312, 198, 1),
    ("chair.gltf.glb", 544, 294, 1),
    ("chest.glb", 1204, 728, 2),
    ("chest_gold.glb", 2322, 1568, 2),
    ("coin.gltf.glb", 132, 80, 1),
    ("coin_stack_large.gltf.glb", 2292, 1776, 1),
    ("coin_stack_medium.gltf.glb", 1284, 968, 1),
    ("coin_stack_small.gltf.glb", 588, 416, 1),
    ("column.gltf.glb", 92, 44, 1),
    ("crates_stacked.gltf.glb", 2457, 1331, 1),
    ("floor_dirt_large.gltf.glb", 216, 104, 1),
    ("floor_dirt_large_rocky.gltf.glb", 375, 187, 1),
    ("floor_dirt_small_A.gltf.glb", 97, 45, 1),
    ("floor_dirt_small_B.gltf.glb", 70, 36, 1),
    ("floor_dirt_small_C.gltf.glb", 69, 33, 1),
    ("floor_dirt_small_D.gltf.glb", 40, 20, 1),
    ("floor_dirt_small_corner.gltf.glb", 105, 56, 1),
    ("floor_dirt_small_weeds.gltf.glb", 676, 416, 1),
    ("floor_foundation_allsides.gltf.glb", 804, 360, 1),
    ("floor_foundation_corner.gltf.glb", 430, 202, 1),
    ("floor_foundation_diagonal_corner.gltf.glb", 229, 111, 1),
    ("floor_foundation_front.gltf.glb", 243, 123, 1),
    ("floor_foundation_front_and_back.gltf.glb", 430, 202, 1),
    ("floor_foundation_front_and_sides.gltf.glb", 617, 281, 1),
    ("floor_tile_big_grate.gltf.glb", 548, 292, 1),
    ("floor_tile_big_grate_open.gltf.glb", 532, 284, 1),
    ("floor_tile_big_spikes.glb", 1202, 638, 2),
    ("floor_tile_extralarge_grates.gltf.glb", 1398, 772, 1),
    ("floor_tile_extralarge_grates_open.gltf.glb", 1382, 764, 1),
    ("floor_tile_grate.gltf.glb", 276, 142, 1),
    ("floor_tile_grate_open.gltf.glb", 272, 140, 1),
    ("floor_tile_large.gltf.glb", 311, 188, 1),
    ("floor_tile_large_rocks.gltf.glb", 604, 338, 1),
    ("floor_tile_small.gltf.glb", 104, 66, 1),
    ("floor_tile_small_broken_A.gltf.glb", 142, 94, 1),
    ("floor_tile_small_broken_B.gltf.glb", 129, 76, 1),
    ("floor_tile_small_corner.gltf.glb", 52, 31, 1),
    ("floor_tile_small_decorated.gltf.glb", 670, 390, 1),
    ("floor_tile_small_weeds_A.gltf.glb", 733, 589, 1),
    ("floor_tile_small_weeds_B.gltf.glb", 708, 447, 1),
    ("floor_wood_large.gltf.glb", 530, 272, 1),
    ("floor_wood_large_dark.gltf.glb", 530, 272, 1),
    ("floor_wood_small.gltf.glb", 146, 78, 1),
    ("floor_wood_small_dark.gltf.glb", 146, 78, 1),
    ("keg.gltf.glb", 1187, 807, 1),
    ("keg_decorated.gltf.glb", 3519, 2058, 1),
    ("key.gltf.glb", 200, 160, 1),
    ("keyring.gltf.glb", 864, 728, 1),
    ("keyring_hanging.gltf.glb", 864, 728, 1),
    ("pillar.gltf.glb", 241, 136, 1),
    ("pillar_decorated.gltf.glb", 1276, 761, 1),
    ("plate.gltf.glb", 159, 120, 1),
    ("plate_food_A.gltf.glb", 652, 547, 1),
    ("plate_food_B.gltf.glb", 408, 306, 1),
    ("plate_small.gltf.glb", 159, 120, 1),
    ("plate_stack.gltf.glb", 515, 360, 1),
    ("rubble_half.gltf.glb", 607, 390, 1),
    ("rubble_large.gltf.glb", 1200, 788, 1),
    ("shelf_large.gltf.glb", 142, 76, 1),
    ("shelf_small.gltf.glb", 110, 60, 1),
    ("shelf_small_candles.gltf.glb", 362, 231, 1),
    ("shelves.gltf.glb", 284, 152, 1),
    ("stairs.gltf.glb", 756, 358, 1),
    ("stairs_narrow.gltf.glb", 756, 358, 1),
    ("stairs_wall_left.gltf.glb", 1162, 574, 1),
    ("stairs_wall_right.gltf.glb", 1164, 574, 1),
    ("stairs_walled.gltf.glb", 1572, 790, 1),
    ("stairs_wide.gltf.glb", 756, 358, 1),
    ("stairs_wood.gltf.glb", 494, 296, 1),
    ("stairs_wood_decorated.gltf.glb", 4337, 2537, 1),
    ("stool.gltf.glb", 326, 172, 1),
    ("sword_shield.gltf.glb", 857, 542, 1),
    ("sword_shield_broken.gltf.glb", 641, 396, 1),
    ("sword_shield_gold.gltf.glb", 857, 542, 1),
    ("table_long.gltf.glb", 513, 280, 1),
    ("table_long_broken.gltf.glb", 1088, 550, 1),
    ("table_long_decorated_A.gltf.glb", 2873, 1961, 1),
    ("table_long_decorated_C.gltf.glb", 6047, 3499, 1),
    ("table_long_tablecloth.gltf.glb", 601, 354, 1),
    ("table_long_tablecloth_decorated_A.gltf.glb", 2961, 2035, 1),
    ("table_medium.gltf.glb", 477, 256, 1),
    ("table_medium_broken.gltf.glb", 519, 247, 1),
    ("table_medium_decorated_A.gltf.glb", 1825, 1186, 1),
    ("table_medium_tablecloth.gltf.glb", 515, 270, 1),
    (
        "table_medium_tablecloth_decorated_B.gltf.glb",
        1863,
        1200,
        1,
    ),
    ("table_small.gltf.glb", 366, 192, 1),
    ("table_small_decorated_A.gltf.glb", 1396, 986, 1),
    ("table_small_decorated_B.gltf.glb", 2454, 1576, 1),
    ("torch.gltf.glb", 344, 216, 1),
    ("torch_lit.gltf.glb", 392, 270, 1),
    ("torch_mounted.gltf.glb", 452, 278, 1),
    ("trunk_large_A.gltf.glb", 371, 204, 1),
    ("trunk_large_B.gltf.glb", 371, 204, 1),
    ("trunk_large_C.gltf.glb", 371, 204, 1),
    ("trunk_medium_A.gltf.glb", 264, 148, 1),
    ("trunk_medium_B.gltf.glb", 264, 148, 1),
    ("trunk_medium_C.gltf.glb", 264, 148, 1),
    ("trunk_small_A.gltf.glb", 371, 204, 1),
    ("trunk_small_B.gltf.glb", 371, 204, 1),
    ("trunk_small_C.gltf.glb", 371, 204, 1),
    ("wall.gltf.glb", 1037, 494, 1),
    ("wall_Tsplit.gltf.glb", 1234, 596, 1),
    ("wall_Tsplit_sloped.gltf.glb", 1152, 555, 1),
    ("wall_arched.gltf.glb", 1492, 724, 1),
    ("wall_archedwindow_gated.gltf.glb", 1354, 732, 1),
    ("wall_archedwindow_gated_scaffold.gltf.glb", 1247, 674, 1),
    ("wall_archedwindow_open.gltf.glb", 1163, 635, 1),
    ("wall_broken.gltf.glb", 1486, 784, 1),
    ("wall_corner.gltf.glb", 923, 443, 1),
    ("wall_corner_gated.gltf.glb", 961, 557, 1),
    ("wall_corner_scaffold.gltf.glb", 1065, 515, 1),
    ("wall_corner_small.gltf.glb", 477, 223, 1),
    ("wall_cracked.gltf.glb", 3416, 2010, 1),
    ("wall_crossing.gltf.glb", 1427, 698, 1),
    ("wall_doorway.glb", 1563, 1068, 2),
    ("wall_doorway_Tsplit.gltf.glb", 2173, 1096, 1),
    ("wall_doorway_scaffold.glb", 1736, 1150, 2),
    ("wall_doorway_sides.gltf.glb", 2293, 1160, 1),
    ("wall_endcap.gltf.glb", 480, 222, 1),
    ("wall_gated.gltf.glb", 833, 449, 1),
    ("wall_half.gltf.glb", 568, 272, 1),
    ("wall_half_endcap.gltf.glb", 565, 268, 1),
    ("wall_half_endcap_sloped.gltf.glb", 467, 230, 1),
    ("wall_open_scaffold.gltf.glb", 366, 196, 1),
    ("wall_pillar.gltf.glb", 1091, 540, 1),
    ("wall_scaffold.gltf.glb", 1216, 584, 1),
    ("wall_shelves.gltf.glb", 2992, 1582, 1),
    ("wall_sloped.gltf.glb", 544, 257, 1),
    ("wall_window_closed.gltf.glb", 1264, 664, 1),
    ("wall_window_closed_scaffold.gltf.glb", 1408, 736, 1),
    ("wall_window_open.gltf.glb", 1144, 604, 1),
    ("wall_window_open_scaffold.gltf.glb", 1288, 676, 1),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_reviewed_models_have_local_file_links() {
        let pack = RELEASE[0];
        let mut ids = std::collections::HashSet::new();
        for (file, _, _, _) in MODELS {
            let path = format!("{ROOT}{file}");
            let id = member_id(pack, &path).unwrap();
            assert_eq!(
                crate::identify_url(&pack.github(&path)).unwrap(),
                (Source::KayKit.id().into(), id.clone())
            );
            assert!(ids.insert(id));
        }
        for path in [
            "../barrel_large.gltf.glb",
            "large.glb",
            "chest.glb.tt",
            "README.md",
            "chest.glb?other",
        ] {
            assert!(member_id(pack, &format!("{ROOT}{path}")).is_none());
        }
        assert!(glb_preview(&RemoteAsset::default()).is_err());
    }
}
