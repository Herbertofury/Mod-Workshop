//! First-party Godot Asset Library records and their publisher's exact GLBs.
//! Accessory files, project code, archives and unreviewed revisions are excluded.

use super::{Pack, hash_hex};
use crate::{RemoteAsset, Result, Source, Variant, adapters::initial};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SOURCE: Source = Source::Godot;
pub(super) const RELEASE: [Pack; 2] = [
    Pack {
        key: "godot-2129",
        name: "KayKit Adventurers",
        repo: "KayKit-Game-Assets/KayKit-Character-Pack-Adventures-1.0",
        commit: "672074b73ba276876a19e8816ecdc5241817ab47",
        proof: "addons/kaykit_character_pack_adventures/LICENSE.txt",
        proof_hash: "rjIhQYFAVt2g3up1QNdMQdh67h2jGZd80b2E7lqSNik=",
        scope_hash: "00dab0429b8a84166903f5e0caf9bf16a980d3810bbd203105c48853e7b553e1",
    },
    Pack {
        key: "godot-2566",
        name: "KayKit Skeletons",
        repo: "KayKit-Game-Assets/KayKit-Character-Pack-Skeletons-1.0",
        commit: "15b62b9bad122f72926c10fb14d622c73819fa54",
        proof: "addons/kaykit_character_pack_skeletons/LICENSE.txt",
        proof_hash: "XYIqvKTgjFqR0ynlNys9xgXLqNmU91LLD339t6CnmVQ=",
        scope_hash: "94f60317a2b880c53f5d6a5e0e0678493474ea42a7e3bf3babd4e6857f66d496",
    },
];

/// Counts measured from the exact glTF JSON, using unique POSITION
/// accessors for vertices and indexed triangle primitives for faces.
struct Character {
    stem: &'static str,
    bytes: u64,
    sha: &'static str,
    meshes: u16,
    vertices: u16,
    triangles: u16,
}
const ADVENTURERS: [Character; 5] = [
    Character {
        stem: "Barbarian",
        bytes: 3613268,
        sha: "cefc311a0e10c7858b6141f5ada7e33268727564fb8ac1347aab97d000669cc6",
        meshes: 13,
        vertices: 5922,
        triangles: 6543,
    },
    Character {
        stem: "Knight",
        bytes: 3659532,
        sha: "60428e3abc09ba83e595d256e3af8c5c976b46cdae599f0802fc82b4a3445168",
        meshes: 15,
        vertices: 7024,
        triangles: 6952,
    },
    Character {
        stem: "Mage",
        bytes: 3589240,
        sha: "cf898585da33fab50c724d31605fb931eb2912e6d2280092141e98ca81ad507d",
        meshes: 12,
        vertices: 5279,
        triangles: 5683,
    },
    Character {
        stem: "Rogue",
        bytes: 3616284,
        sha: "e825437cd4d2ee9c1960b517a74a69101e33eb409ae7fa8cedc7134a998fbb7d",
        meshes: 12,
        vertices: 5901,
        triangles: 6377,
    },
    Character {
        stem: "Rogue_Hooded",
        bytes: 3597652,
        sha: "93e6e25213009952276d9cf34f5d96a243767334c66f280db0433ddfabb91545",
        meshes: 12,
        vertices: 5586,
        triangles: 6035,
    },
];
const SKELETONS: [Character; 4] = [
    Character {
        stem: "Skeleton_Mage",
        bytes: 4761048,
        sha: "e05b0f5cfa395271c9f75fd07c0a0613c56f401ece4ab644e080001a79971075",
        meshes: 9,
        vertices: 4056,
        triangles: 4588,
    },
    Character {
        stem: "Skeleton_Minion",
        bytes: 4814296,
        sha: "6ffc003f895bed0b074791e0e490846210a2e2f8fc7da300aba53cc185f95968",
        meshes: 9,
        vertices: 4858,
        triangles: 5288,
    },
    Character {
        stem: "Skeleton_Rogue",
        bytes: 4827024,
        sha: "4003f2b77891bb56f7e0de7d555abcb497aebbcaee35b614211f16275f9ccae3",
        meshes: 10,
        vertices: 5259,
        triangles: 5278,
    },
    Character {
        stem: "Skeleton_Warrior",
        bytes: 4863620,
        sha: "178b6fda810b814c250d8a2010c24dfd9b458b9006dd323353e620b7ff118bbe",
        meshes: 10,
        vertices: 6117,
        triangles: 5934,
    },
];

struct Edition {
    id: &'static str,
    characters: &'static [Character],
    created: &'static str,
    thumbnail: &'static str,
    animations: u8,
    materials: u8,
}

fn edition(pack: Pack) -> Option<Edition> {
    Some(match pack.key {
        "godot-2129" => Edition {
            id: "2129",
            characters: &ADVENTURERS,
            created: "2023-03-13",
            thumbnail: "aad02c5c697bb5db99aa1403e5dfc6eae3f63f0c9ecffdba67edba1685bea549",
            animations: 76,
            materials: 1,
        },
        "godot-2566" => Edition {
            id: "2566",
            characters: &SKELETONS,
            created: "2024-02-02",
            thumbnail: "bbf6ba288e57bdd5283add38b59bf27a73c4314156021d8ecb0c27c55fc8cc82",
            animations: 95,
            materials: 2,
        },
        _ => return None,
    })
}

pub(super) fn index(pack: Pack) -> Option<String> {
    Some(format!(
        "https://godotengine.org/asset-library/api/asset/{}",
        edition(pack)?.id
    ))
}
pub(super) fn preview(url: &Url) -> bool {
    RELEASE
        .iter()
        .any(|pack| url.as_str() == pack.raw("icon.png"))
}

impl Character {
    fn id(&self, pack: Pack) -> String {
        format!(
            "{}--{}",
            pack.key,
            self.stem.replace('_', "-").to_ascii_lowercase()
        )
    }
    fn path(&self, pack: Pack) -> String {
        format!(
            "{}Characters/gltf/{}.glb",
            pack.proof.trim_end_matches("LICENSE.txt"),
            self.stem
        )
    }
}
pub(super) fn member_id(pack: Pack, path: &str) -> Option<String> {
    edition(pack)?
        .characters
        .iter()
        .find(|c| c.path(pack) == path)
        .map(|c| c.id(pack))
}

fn validate(pack: Pack, row: &Value) -> Result<Edition> {
    let release = edition(pack).ok_or("Unsupported Godot release")?;
    let repository = format!("https://github.com/{}", pack.repo);
    if row["asset_id"] != release.id
        || row["author_id"] != "10235"
        || row["author"] != "KayKit Game Assets"
        || row["cost"] != "CC0"
        || row["type"] != "addon"
        || row["searchable"] != "1"
        || row["version"] != "1"
        || row["version_string"] != "1.0"
        || row["download_provider"] != "GitHub"
        || row["download_commit"] != pack.commit
        || row["browse_url"] != repository
        || row["download_url"] != format!("{repository}/archive/{}.zip", pack.commit)
    {
        return Err("Godot publisher, license or release changed. Review this pack".into());
    }
    let mut digest = Sha256::new();
    for model in release.characters {
        digest.update(format!(
            "/{} {} {}\n",
            model.path(pack),
            model.bytes,
            model.sha
        ));
    }
    if format!("{:x}", digest.finalize()) != pack.scope_hash {
        return Err("Godot model set differs from the reviewed release".into());
    }
    Ok(release)
}

pub(super) fn parse(pack: Pack, row: &Value) -> Result<Vec<RemoteAsset>> {
    let release = validate(pack, row)?;
    let proof_hash = hash_hex(pack.proof_hash)?;
    super::proof(SOURCE, pack, pack.proof, &proof_hash)?;
    let mut rows = Vec::with_capacity(release.characters.len());
    for model in release.characters {
        let id = model.id(pack);
        let name = model.stem.replace('_', " ");
        let path = model.path(pack);
        let filename = format!("{}.glb", model.stem);
        let mut item = initial(
            SOURCE,
            &id,
            &name,
            "Animated Character",
            &pack.github(pack.proof),
        )?;
        item.creator = "Kay Lousberg".into();
        item.url = pack.github(&path);
        item.published = Some(release.created.into());
        item.version = Some(pack.commit.into());
        item.tags = [
            "Godot",
            "KayKit",
            "character",
            "3D",
            "animated",
            "rigged",
            "low poly",
            "fantasy",
            "glTF",
            pack.name,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        item.description = format!(
            "{} by Kay Lousberg. {} animation clips, 41 joints and one embedded 1024 × 1024 texture. Preview shows the pack.",
            pack.name, release.animations
        );
        item.preview_url = Some(pack.raw("icon.png"));
        // Godot reports a zero placeholder without a vote count. It supplies
        // no rating evidence. Asset quality uses the embedded image dimensions.
        item.metadata = json!({
            "collection":pack.name,"creator_url":"https://kaylousberg.com/",
            "publisher":"KayKit Game Assets","provider_id":release.id,"godot_version":row["godot_version"],
            "listing_url":format!("https://godotengine.org/asset-library/asset/{}",release.id),
            "listing_title":row["title"], "info_url":pack.index_url()?.as_str(),
            "repository":format!("https://github.com/{}",pack.repo),"source_revision":pack.commit,
            "release_version":"1.0","relative_path":path,"original_filename":filename,
            "published_scope":"Creation date from the author's dated release license",
            "updated":row["modify_date"].as_str().and_then(|s|s.split_once(' ')).map(|(date,_)|date),
            "license_evidence":"Godot CC0 listing and publisher's dated license at this commit",
            "license_document_sha256":proof_hash, "license_scope":"Selected GLB and its embedded texture",
            "sha256":model.sha,"release_manifest_sha256":pack.scope_hash,
            "thumbnail_sha256":release.thumbnail,"preview_scope":"Publisher's pack icon",
            "stats":{"animations":release.animations,"bones":41,"meshes":model.meshes,"materials":release.materials,
                "textures":1,"triangles":model.triangles,"vertices":model.vertices},
            "max_resolution":[1024,1024],"resolution_scope":"Embedded PNG atlas",
            "stats_evidence":"Measured from the reviewed original GLB"
        });
        item.variants.push(Variant {
            id: "glb".into(),
            format: "glb".into(),
            filename,
            url: pack.raw(&path),
            bytes: Some(model.bytes),
            ..Default::default()
        });
        rows.push(item);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_exact_publisher_commits_and_reviewed_characters() {
        for pack in RELEASE {
            let ed = edition(pack).unwrap();
            let mut row = json!({"asset_id":ed.id,"author_id":"10235","author":"KayKit Game Assets","cost":"CC0",
                "type":"addon","searchable":"1","version":"1","version_string":"1.0",
                "download_provider":"GitHub","download_commit":pack.commit,"browse_url":format!("https://github.com/{}",pack.repo),
                "download_url":format!("https://github.com/{}/archive/{}.zip",pack.repo,pack.commit)});
            assert!(validate(pack, &row).is_ok());
            for key in [
                "asset_id",
                "author_id",
                "cost",
                "download_commit",
                "version",
                "browse_url",
                "download_url",
            ] {
                let old = row[key].take();
                assert!(validate(pack, &row).is_err());
                row[key] = old;
            }
            assert!(member_id(pack, pack.proof).is_none());
            for model in ed.characters {
                let path = model.path(pack);
                assert_eq!(member_id(pack, &path).unwrap(), model.id(pack));
                assert!(member_id(pack, &path.replace(".glb", ".gd")).is_none());
                assert!(!preview(&Url::parse(&pack.raw(&path)).unwrap()));
            }
        }
    }
}
