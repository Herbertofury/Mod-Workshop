//! Curated game assets mirrored with explicit CC0 provenance by Zuujis.
//! Only the pinned GitHub release serves catalog and file data. Original
//! OpenGameArt pages and archive paths are retained as attribution evidence.
use super::{Pack, hash_hex};
use crate::{
    RemoteAsset, Result, Source, Variant, adapters::initial, check_id, http,
    transfer::validate_path,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

const CC0: &str = "ogEPNDSH0/dhiv/lT3ifVIdgIzHAqNA/SemnxUfPBJk=";
pub(super) const RELEASE: [Pack; 3] = [
    Pack {
        key: "art",
        name: "OpenGameArt Kenney 2D Art",
        repo: "zuujis-cc0/opengameart-kenney-2d-art",
        commit: "bd6afa5afcddfdf5b9ab147dec172a6dbe2ea265",
        proof: "LICENSE",
        proof_hash: CC0,
        scope_hash: "373ecc58950f02e53e83109a2b3f39ae2134d75aa8f6a3e8ac66dcae6efc4626",
    },
    Pack {
        key: "cues",
        name: "OpenGameArt Kenney Sound Effects",
        repo: "zuujis-cc0/opengameart-kenney-sound-effect",
        commit: "675577412f226513294863c9a4ef8271f46cd7f2",
        proof: "LICENSE",
        proof_hash: CC0,
        scope_hash: "d4a8f2cf49b8c3fc80f31ba646eb6ac18f2cd2b6e72f3d05b01ba386c55795a5",
    },
    Pack {
        key: "models",
        name: "OpenGameArt Kenney 3D Art",
        repo: "zuujis-cc0/opengameart-kenney-3d-art",
        commit: "4e655b0fc74d981543fe3a8ab024ef546bc8f5e5",
        proof: "LICENSE",
        proof_hash: CC0,
        scope_hash: "ca5a5b88259adc70d795a70bfbc7dc3f3af6db0000282f7b9195d8c6b3516a9d",
    },
];
pub(super) const QUATERNIUS: [Pack; 1] = [Pack {
    key: "blend",
    name: "OpenGameArt Quaternius Blender projects",
    repo: "zuujis-cc0/opengameart-quaternius-3d-art",
    commit: "dda1b40070b1a3a40711713a373caf404405108d",
    proof: "LICENSE",
    proof_hash: CC0,
    scope_hash: "d9321cff772df31e08800406e7d26815fe95db44f74c45fc5e97c9233c9f6242",
}];
struct Scope {
    credits_sha: &'static str,
    credits_count: usize,
    format: &'static str,
    rights: &'static str,
}
fn scope(pack: Pack) -> Result<Scope> {
    Ok(match pack.key {
        "art" => Scope {
            credits_sha: "a69ff330fb10128bc0148f7d5067a9e6cbc9e616c538e1986820f58fb48783f1",
            credits_count: 157,
            format: "png",
            rights: "Kenney PNG sprite sheets and tile maps",
        },
        "cues" => Scope {
            credits_sha: "50517c9968a62ce013f6270734e3c7bfd68f28a8dda665a893e763c29f2527a6",
            credits_count: 9,
            format: "ogg",
            rights: "Kenney Ogg sound effects and jingles",
        },
        "models" => Scope {
            credits_sha: "fab6e020dc5b8f227223b449304dc78de7e8860ca2f79f54b2af687cd0368cb5",
            credits_count: 54,
            format: "glb",
            rights: "Kenney GLB, FBX and OBJ models, MTL, original color maps and individual PNG previews",
        },
        "blend" => Scope {
            credits_sha: "fbcc9018eeccee1cbcec3bd347e9558da65c3d0f922bd29af724c4ab0831306b",
            credits_count: 52,
            format: "blend",
            rights: "Quaternius Blender projects, embedded thumbnails, FBX, OBJ and MTL companions",
        },
        _ => return Err("Unreviewed release scope".into()),
    })
}
const CATALOG_PREFIX: &str = "https://opengameart.org/content/";

const PALETTE: &str = "Textures/colormap.png";
const GLB_DIR: &str = "Models/GLB format/";
const FBX_DIR: &str = "Models/FBX format/";
const OBJ_DIR: &str = "Models/OBJ format/";
// Both all-glass marbles have the same MTL with no texture instruction.
const GLASS_ONLY: &str = "cedcaaa7b8622bf7dffb8c7bd3ee7570fa355ca578032b4eea04945439d0bb7b";

fn model_collection(slug: &str) -> bool {
    matches!(
        slug,
        "brick-kit"
            | "building-kit"
            | "car-kit"
            | "castle-kit"
            | "city-kit-commercial"
            | "city-kit-industrial"
            | "city-kit-roads"
            | "city-kit-suburban"
            | "coaster-kit"
            | "cube-pets"
            | "factory-kit"
            | "fantasy-town-kit"
            | "food-kit"
            | "graveyard-kit"
            | "hexagon-kit"
            | "holiday-kit"
            | "marble-kit"
            | "mini-arcade"
            | "mini-forest"
            | "mini-shop"
            | "mini-skate"
            | "minigolf-kit"
            | "modular-buildings"
            | "modular-cave-kit"
            | "modular-dungeon-kit"
            | "modular-space-kit"
            | "platformer-kit-0"
            | "space-station-kit"
            | "toy-car-kit"
            | "train-kit"
            | "watercraft-kit"
    )
}

fn model_root(path: &str) -> Option<(&str, &str)> {
    let (slug, rest) = path.split_once('/')?;
    let (_, member) = rest.split_once('/')?;
    model_collection(slug).then_some((path.strip_suffix(member)?, member))
}

fn encode(path: &str) -> String {
    path.replace(' ', "%20").replace('@', "%40")
}
fn decoded(raw: &str) -> Option<String> {
    let path = raw
        .replace("%20", " ")
        .replace("by %40Quaternius", "by @Quaternius");
    if path
        .replace("by @Quaternius", "")
        .contains(['@', '\'', '%'])
        || validate_path(&path).is_err()
    {
        return None;
    }
    Some(path)
}

fn blend_collection(slug: &str) -> bool {
    matches!(
        slug,
        "animated-animales-low-poly"
            | "animated-fish"
            | "furniture-low-poly"
            | "lowpoly-animated-farm-animal-pack"
            | "lowpoly-nature-pack"
    )
}

pub(super) fn attachment(pack: Pack, raw: &str) -> bool {
    let Some(path) = decoded(raw) else {
        return false;
    };
    if pack.key == "blend" {
        let parts = path.split('/').collect::<Vec<_>>();
        let [slug, _, _, folder, name] = parts.as_slice() else {
            return false;
        };
        return blend_collection(slug)
            && match *folder {
                "FBX" => name.ends_with(".fbx"),
                "OBJ" => name.ends_with(".obj") || name.ends_with(".mtl"),
                _ => false,
            };
    }
    if pack.key != "models" {
        return false;
    }
    let Some((_, member)) = model_root(&path) else {
        return false;
    };
    [GLB_DIR, FBX_DIR, OBJ_DIR]
        .iter()
        .any(|dir| member.strip_prefix(dir) == Some(PALETTE))
        || member
            .strip_prefix(FBX_DIR)
            .is_some_and(|file| !file.contains('/') && file.ends_with(".fbx"))
        || member.strip_prefix(OBJ_DIR).is_some_and(|file| {
            !file.contains('/') && (file.ends_with(".obj") || file.ends_with(".mtl"))
        })
        || member
            .strip_prefix("Previews/")
            .is_some_and(|file| !file.contains('/') && file.ends_with(".png"))
}

fn is_sheet(lower: &str) -> bool {
    ["tilemap", "tile-map", "sheet", "atlas"]
        .iter()
        .any(|k| lower.contains(k))
        && ![
            "logo",
            "input-prompts",
            "preview",
            "sample",
            "example",
            "game-icons-fighter",
        ]
        .iter()
        .any(|k| lower.contains(k))
}

pub(super) fn member_id(pack: Pack, raw: &str) -> Option<String> {
    let path = decoded(raw)?;
    let (slug, relative) = path.split_once('/')?;
    check_id(slug).ok()?;
    if !relative.contains('/') || slug.contains("--") {
        return None;
    }
    let lower = relative.to_ascii_lowercase();
    let allowed = match pack.key {
        "art" => path.ends_with(".png") && is_sheet(&path.to_ascii_lowercase()),
        "blend" => {
            blend_collection(slug)
                && (relative.contains("/Blends/") || relative.contains("/Blender/"))
                && path.ends_with(".blend")
        }
        "cues" => {
            matches!(
                slug,
                "50-rpg-sound-effects"
                    | "54-casino-sound-effects-cards-dice-chips"
                    | "85-short-music-jingles"
                    | "sci-fi-sounds"
            ) && path.ends_with(".ogg")
                && !["preview", "knife", "explosion", "laser"]
                    .iter()
                    .any(|p| lower.contains(p))
        }
        "models" => model_root(&path)?
            .1
            .strip_prefix(GLB_DIR)
            .is_some_and(|file| !file.contains('/') && file.ends_with(".glb")),
        _ => false,
    };
    if !allowed {
        return None;
    }
    let key = format!("{:x}", Sha256::digest(path.as_bytes()));
    let id = format!("{}--{slug}--{}", pack.key, &key[..16]);
    check_id(&id).ok().map(|_| id)
}

fn source_for(pack: Pack) -> Source {
    if pack.key == "blend" {
        Source::OgaQuaternius
    } else {
        Source::OgaKenney
    }
}

fn credits<'a>(
    readme: &'a str,
    expected: usize,
    author: &str,
) -> Result<HashMap<&'a str, &'a str>> {
    // Exact structure of the digest-checked, versioned release document.
    let mut titles = HashMap::new();
    let credit = format!("</a></b><br><sub>by {author} · <a href=\"");
    for cell in readme.split("<b><a href=\"").skip(1) {
        let (slug, rest) = cell.split_once("\">").ok_or("Missing archive identity")?;
        let (title, source) = rest.split_once(&credit).ok_or("Unverified pack author")?;
        if title.is_empty()
            || title.len() > 130
            || !source.starts_with(&format!("{CATALOG_PREFIX}{slug}\">source</a></sub>"))
            || titles.insert(slug, title).is_some()
        {
            return Err("Ambiguous pack provenance".into());
        }
    }
    if titles.len() != expected {
        return Err("Incomplete original credits".into());
    }
    Ok(titles)
}

#[derive(Clone, Copy)]
struct Member<'a> {
    path: &'a str,
    sha: &'a str,
    archive: &'a str,
    member: &'a str,
    size: u64,
}
impl<'a> Member<'a> {
    fn read(line: &'a str) -> Result<Self> {
        let mut columns = line.split('\t');
        let path = columns.next().ok_or("Missing archive path")?;
        let size = columns
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or("Missing member length")?;
        let sha = columns.next().ok_or("Missing member digest")?;
        let (archive, member) = columns
            .nth(1)
            .and_then(|v| v.split_once(" → "))
            .ok_or("Missing archive identity")?;
        if sha.len() != 64
            || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            || !archive.starts_with("https://opengameart.org/sites/default/files/")
            || !archive.to_ascii_lowercase().ends_with(".zip")
            || http::clean_url(archive)?.query().is_some()
            || !path.ends_with(member)
            || member.is_empty()
            || size == 0
        {
            return Err("Invalid archive member or original release".into());
        }
        Ok(Self {
            path,
            sha,
            archive,
            member,
            size,
        })
    }
    fn variant(&self, pack: Pack, format: &str, filename: &str) -> Variant {
        Variant {
            id: format.into(),
            format: format.into(),
            filename: filename.into(),
            url: pack.raw(&encode(self.path)),
            bytes: Some(self.size),
            ..Default::default()
        }
    }
}

fn model_exports(
    item: &mut RemoteAsset,
    pack: Pack,
    original: Member<'_>,
    extras: &HashMap<&str, Member<'_>>,
) -> Result<()> {
    let (folder, file) = original
        .path
        .rsplit_once('/')
        .ok_or("Missing original model directory")?;
    let (base, _) = folder.rsplit_once('/').ok_or("Missing project root")?;
    let member_base = original
        .member
        .rsplitn(3, '/')
        .nth(2)
        .ok_or("Missing project archive root")?;
    let (primary, fbx_folder, obj_folder) = if pack.key == "models" {
        ("glb", "FBX format", "OBJ format")
    } else {
        ("blend", "FBX", "OBJ")
    };
    let stem = file
        .strip_suffix(&format!(".{primary}"))
        .ok_or("Missing project file suffix")?;
    // This release uses different space handling for one table model.
    let export = if stem == "Coffee Table 2" && base.starts_with("furniture-low-poly/") {
        "CoffeeTable2"
    } else {
        stem
    };
    let companion = |folder: &str, ext: &str, cap: u64| {
        let path = format!("{folder}/{export}.{ext}");
        extras
            .get(format!("{base}/{path}").as_str())
            .filter(|entry| {
                entry.archive == original.archive
                    && entry.member == format!("{member_base}/{path}")
                    && entry.size <= cap
            })
            .copied()
            .ok_or("Expected a matching original 3D export and its license evidence")
    };
    let fbx = companion(fbx_folder, "fbx", 2 << 20)?;
    let obj = companion(obj_folder, "obj", 1 << 20)?;
    let mtl = companion(obj_folder, "mtl", 16 << 10)?;
    let material_name = format!("{export}.mtl");
    let mut geometry = obj.variant(pack, "obj", &format!("{export}.obj"));
    geometry
        .includes
        .push(mtl.variant(pack, "mtl", &material_name));
    item.variants
        .push(fbx.variant(pack, "fbx", &format!("{export}.fbx")));
    item.variants.push(geometry);
    item.metadata["variant_sha256"] = json!({(primary):original.sha,"fbx":fbx.sha,"obj":obj.sha});
    item.metadata["variant_members"] =
        json!({(primary):original.member,"fbx":fbx.member,"obj":obj.member});
    item.metadata["variant_paths"] = json!({(primary):original.path,"fbx":fbx.path,"obj":obj.path});
    item.metadata["dependency_sha256"] = json!({(material_name.clone()):mtl.sha});
    item.metadata["dependency_members"] = json!({(material_name):mtl.member});
    if pack.key == "models" {
        kenney_preview(item, pack, original, extras, mtl.sha != GLASS_ONLY)?;
    }
    Ok(())
}

fn kenney_preview(
    item: &mut RemoteAsset,
    pack: Pack,
    original: Member<'_>,
    extras: &HashMap<&str, Member<'_>>,
    textured: bool,
) -> Result<()> {
    let (root, member) = model_root(original.path).ok_or("Unknown model folder")?;
    let stem = member
        .strip_prefix(GLB_DIR)
        .and_then(|file| file.strip_suffix(".glb"))
        .ok_or("Missing GLB filename")?;
    let companion = |member: &str| {
        extras
            .get(format!("{root}{member}").as_str())
            .filter(|file| {
                file.archive == original.archive && file.member == member && file.size <= 128 * 1024
            })
            .ok_or("The model requires its original texture and thumbnail")
    };
    let preview = companion(&format!("Previews/{stem}.png"))?;
    item.preview_url = Some(pack.raw(&encode(preview.path)));
    item.metadata["thumbnail_sha256"] = preview.sha.into();
    item.metadata["thumbnail_bytes"] = preview.size.into();
    item.metadata["thumbnail_member"] = preview.member.into();
    if textured {
        let palette = companion(&format!("{GLB_DIR}{PALETTE}"))?;
        item.metadata["dependency_sha256"][PALETTE] = palette.sha.into();
        item.metadata["dependency_members"][PALETTE] = palette.member.into();
        for (variant, dir) in item.variants.iter_mut().zip([GLB_DIR, FBX_DIR, OBJ_DIR]) {
            let map = companion(&format!("{dir}{PALETTE}"))?;
            if map.sha != palette.sha || map.size != palette.size {
                return Err("Original color maps disagree across 3D exports".into());
            }
            item.metadata["variant_palette_members"][&variant.id] = map.member.into();
            variant.includes.push(map.variant(pack, "png", PALETTE));
        }
    }
    Ok(())
}

fn classify(pack: Pack, path: &str) -> (&'static str, Vec<String>) {
    let lower = path.to_ascii_lowercase();
    match pack.key {
        "cues" if lower.contains("jingle") => (
            "Music",
            vec!["audio".into(), "jingle".into(), "music".into()],
        ),
        "cues" => (
            "Sound Effect",
            vec![
                "audio".into(),
                "sfx".into(),
                "sound".into(),
                "effect".into(),
            ],
        ),
        "blend" => {
            let mut tags = vec![
                "3d".into(),
                "model".into(),
                "blender".into(),
                "blend".into(),
                "low poly".into(),
            ];
            if lower.contains("animated") {
                tags.extend(["animated".into(), "animation".into()]);
            }
            if lower.contains("nature") {
                tags.extend(["forest".into(), "foliage".into()]);
            }
            ("Model", tags)
        }
        "models" => (
            "Model",
            vec!["3d".into(), "model".into(), "mesh".into(), "glb".into()],
        ),
        _ => {
            let mut tags = ["sprite", "sheet", "2d", "spritesheet"]
                .map(String::from)
                .to_vec();
            let kind = if lower.contains("tile") {
                tags.extend(["tileset".into(), "tilemap".into()]);
                "Tile Sheet"
            } else {
                "Sprite Sheet"
            };
            if ["ui-pack", "icons", "controls", "hud", "cursor"]
                .iter()
                .any(|token| lower.contains(token))
            {
                tags.extend(["UI".into(), "interface".into()]);
            }
            if lower.contains("foliage") {
                tags.extend(["trees".into(), "forest".into()]);
            }
            (kind, tags)
        }
    }
}

pub(super) fn parse(pack: Pack, body: &Value) -> Result<Vec<RemoteAsset>> {
    let manifest = body
        .as_str()
        .ok_or("Missing OpenGameArt mirror file manifest")?;
    if format!("{:x}", Sha256::digest(manifest.as_bytes())) != pack.scope_hash {
        return Err("Reviewed artwork manifest changed".into());
    }
    let license_hash = hash_hex(pack.proof_hash)?;
    let rights = super::proof(source_for(pack), pack, pack.proof, &license_hash)?;
    if !rights.contains("CC0 1.0 Universal") {
        return Err("Expected the reviewed CC0 dedication".into());
    }
    let scope = scope(pack)?;
    let readme = super::proof(source_for(pack), pack, "README.md", scope.credits_sha)?;
    let (author, creator, creator_url) = if source_for(pack) == Source::OgaQuaternius {
        ("quaternius", "Quaternius", "https://quaternius.com/")
    } else {
        ("Kenney", "Kenney", "https://kenney.nl/")
    };
    let titles = credits(&readme, scope.credits_count, author)?;
    let mut lines = manifest.lines();
    if lines.next() != Some("path\tbytes\tsha256\tmd5\tsource") {
        return Err("Unexpected artwork manifest columns".into());
    }
    let mut items = vec![];
    let mut seen = HashSet::new();
    let mut copies = HashMap::<&str, Vec<usize>>::new();
    let mut extras = HashMap::new();
    if matches!(pack.key, "models" | "blend") {
        for line in lines.clone() {
            let Some((path, _)) = line.split_once('\t') else {
                continue;
            };
            if (path.contains("/Previews/")
                || path.ends_with(PALETTE)
                || path.contains("/OBJ/")
                || path.contains("/FBX/")
                || path.contains(OBJ_DIR)
                || path.contains(FBX_DIR))
                && attachment(pack, path)
                && extras.insert(path, Member::read(line)?).is_some()
            {
                return Err("Ambiguous companion file in the release".into());
            }
        }
    }
    for line in lines {
        let Some((path, _)) = line.split_once('\t') else {
            continue;
        };
        if path.rsplit_once('.').map(|p| p.1) != Some(scope.format) {
            continue;
        }
        let Some(id) = member_id(pack, path) else {
            continue;
        };
        let file = Member::read(line)?;
        let ceiling = if matches!(pack.key, "models" | "blend") {
            1 << 20
        } else {
            512 << 10
        };
        if file.size > ceiling {
            continue;
        }
        if !seen.insert(id.clone()) {
            return Err("Duplicate member identity".into());
        }
        let slug = path.split('/').next().ok_or("Missing release slug")?;
        let title = titles.get(slug).ok_or("Unverified original artist")?;
        let filename = path.rsplit('/').next().ok_or("Missing member name")?;
        let stem = filename
            .rsplit_once('.')
            .ok_or("Missing file format")?
            .0
            .replace(['_', '-'], " ");
        let name = format!("{title} · {stem}");
        let (kind, tags) = classify(pack, path);
        let mut item = initial(source_for(pack), &id, &name, kind, &pack.github(pack.proof))?;
        item.url = pack.github(&encode(path));
        let original = format!("{CATALOG_PREFIX}{slug}");
        item.creator = creator.into();
        item.description = format!(
            "{title} by {creator}. {} from {}, distributed by Zuujis from the OpenGameArt release.",
            scope.format.to_ascii_uppercase(),
            file.member
        );
        item.tags = tags;
        item.version = Some(pack.commit.into());
        item.metadata = json!({
            "collection":title,"publisher":"Zuujis","creator_url":creator_url,
            "original_provider":"OpenGameArt","original_url":original,"original_id":slug,
            "original_filename":filename,"archive_member":file.member,"archive_url":file.archive,
            "source_revision":pack.commit,"relative_path":path,"repository":format!("https://github.com/{}",pack.repo),
            "license_evidence":"reviewed CC0 mirror, release credits and file manifest",
            "license_document_sha256":license_hash,"release_manifest_sha256":pack.scope_hash,"sha256":file.sha,
            "credit_document":pack.github("README.md"),"credit_document_sha256":scope.credits_sha,
            "license_scope":scope.rights,
            "tag_evidence":"inferred from original archive path and collection title",
            "title_evidence":"original pack title and normalized file stem",
        });
        let variant = file.variant(pack, scope.format, filename);
        item.preview_url = Some(variant.url.clone());
        item.variants.push(variant);
        if pack.key == "blend" {
            item.description = format!(
                "{title} by {creator}. Original Blender project with FBX and Wavefront OBJ exports from the same OpenGameArt archive, distributed by Zuujis. The OBJ includes its material library and stores static geometry."
            );
            item.metadata["thumbnail_source"] =
                "embedded Blender TEST image from the original file".into();
            item.metadata["preview_transfer_bytes"] = file.size.into();
        }
        if pack.key == "models" {
            item.description = format!(
                "{title} by {creator}. GLB, FBX and Wavefront OBJ models from the same OpenGameArt archive, distributed by Zuujis. Model selections include their original companion files."
            );
        }
        if matches!(pack.key, "models" | "blend") {
            model_exports(&mut item, pack, file, &extras)?;
        }
        copies.entry(file.sha).or_default().push(items.len());
        items.push(item);
    }

    if items.is_empty() {
        return Err("No verified release members".into());
    }
    for indices in copies.values().filter(|ids| ids.len() > 1) {
        let refs=indices.iter().map(|&i|{
            let item=&items[i];
            json!({"id":item.id,"name":item.name,"url":item.url,"creator":item.creator,"license":item.license,
                "original_url":item.metadata["original_url"],"archive_member":item.metadata["archive_member"]})
        }).collect::<Vec<_>>();
        for &i in indices {
            items[i].metadata["same_content"] = Value::Array(refs.clone());
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn companion_and_main_file_authority_are_separate() {
        let model = RELEASE[2];
        let root = "cube-pets/kenney_cube-pets_1.0_0/";
        let link = |member: &str| format!("{root}{member}");
        let file = link("Models/GLB format/animal-bunny.glb");
        assert_eq!(
            member_id(model, &file).unwrap(),
            "models--cube-pets--af2594bd1d5664d1"
        );
        assert!(member_id(RELEASE[0], &file).is_none());
        assert!(member_id(RELEASE[1], &file).is_none());
        for member in [
            "Models/GLB format/Textures/colormap.png",
            "Previews/animal-bunny.png",
        ] {
            let path = link(member);
            assert!(attachment(model, &encode(&path)));
            assert!(!attachment(RELEASE[0], &path));
            assert!(member_id(model, &path).is_none());
            assert!(crate::identify_url(&model.github(&encode(&path))).is_err());
        }
        for member in [
            "Models/GLB format/Textures/other.png",
            "Previews/../animal-bunny.png",
            "Previews/nested/fake.png",
            "Previews/title.png?key=value",
        ] {
            assert!(!attachment(model, &link(member)));
        }
        let audio = RELEASE[1];
        assert!(member_id(audio, "interface-sounds/Audio/back_001.ogg").is_none());
        assert!(member_id(audio, "85-short-music-jingles/OGG/jingles_HIT00.wav").is_none());
        assert!(member_id(audio, "85-short-music-jingles/OGG/Preview.ogg").is_none());
    }

    #[test]
    fn blender_author_and_release_pins() {
        let pack = QUATERNIUS[0];
        let path = "animated-fish/Animated Fish Pack by @Quaternius/Animated Fish Pack by @Quaternius/Blends/Dolphin.blend";
        let id = member_id(pack, path).unwrap();
        assert_eq!(id, "blend--animated-fish--4c5128571357785d");
        assert_eq!(
            crate::identify_url(&pack.github(&encode(path))).unwrap(),
            ("oga-quaternius".into(), id)
        );
        for untrusted in [
            path.replace("@Quaternius", "@example"),
            path.replace("Dolphin.blend", "../Dolphin.blend"),
            path.replace("Dolphin.blend", "Dolphin.blend1"),
            path.replace("animated-fish", "unverified-pack"),
        ] {
            assert!(member_id(pack, &untrusted).is_none());
        }
        let evidence = "<b><a href=\"animated-fish\">Animated Fish</a></b><br><sub>by quaternius · <a href=\"https://opengameart.org/content/animated-fish\">source</a></sub>";
        assert!(credits(evidence, 1, "Kenney").is_err());
        assert_eq!(
            credits(evidence, 1, "quaternius").unwrap()["animated-fish"],
            "Animated Fish"
        );
    }
    #[test]
    fn identity_is_bound_to_a_selected_sheet_in_this_commit() {
        let pack = RELEASE[0];
        let tiny = "tiny-city/kenney_tiny-city/Tilemap/tilemap.png";
        assert_eq!(
            member_id(pack, tiny).unwrap(),
            "art--tiny-city--4cb2522d35f3add6"
        );
        let spaces = "platformer-pack-redux-360-assets/Platformer Pack Redux (360 assets)/Spritesheets/spritesheet_hud.png";
        let url = pack.github(&spaces.replace(' ', "%20"));
        assert_eq!(
            crate::identify_url(&url).unwrap(),
            ("oga-kenney".into(), member_id(pack, spaces).unwrap())
        );
        for bad in [
            "logo/pack/sheet.png",
            "pack/Tilemap/../tilemap.png",
            "pack/Tilemap/item.exe",
            "pack/Tilemap/code.php.png?x",
            "pack/Tilemap/preview.png",
            "pack/name/item.png",
            "pack/%2ftilemap/item.png",
        ] {
            assert!(member_id(pack, bad).is_none(), "{bad}");
        }
        assert!(parse(pack, &Value::String("changed".into())).is_err());
        assert!(credits("<b><a href=\"other\">Uncredited</a>", 157, "Kenney").is_err());
    }
}
