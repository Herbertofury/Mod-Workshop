//! Original CC0 sprites and short sound effects released by Sparklin Labs.
//! One public Git Trees request supplies current membership, sizes and Git
//! blob IDs. The checked-in measurements bind each selected file to SHA-256.
use super::*;
use std::sync::OnceLock;

const SOURCE: Source = Source::Superpowers;
const COUNT: usize = 839;
const READ_ME: &str = "210e3d9edc0530c8893d28ebc8e65f0285144aad4f0ba556f2ba5c18aa0e033e";
pub(super) const RELEASE: [Pack; 1] = [Pack {
    key: "sparklin",
    name: "Superpowers Asset Packs",
    repo: "sparklinlabs/superpowers-asset-packs",
    commit: "e8674a03ab4456802f71f848c4df79eccca23f7a",
    proof: "LICENSE.txt",
    proof_hash: "Nv/Z3AhdUpp+YOEnbXOuWgMLAgMT5sVAhZOmrirzlnM=",
    scope_hash: "5c0924bddeee39b25e7ebec87557fc8249ae255a8811393d47bbf1b1ff2b2f43",
}];
pub(super) fn index(pack: Pack) -> String {
    format!(
        "https://api.github.com/repos/{}/git/trees/{}?recursive=1",
        pack.repo, pack.commit
    )
}

// Each sorted line contains a relative path, base64 SHA-256 and either
// PNG width and height or Vorbis channel count, sample rate and PCM frames.
struct Member {
    sha256: String,
    metrics: Metrics,
}
enum Metrics {
    Image {
        width: u32,
        height: u32,
    },
    Sound {
        channels: u32,
        rate: u32,
        frames: u32,
    },
}
type Members = BTreeMap<&'static str, Member>;
fn load_table() -> Result<Members> {
    let mut members = BTreeMap::new();
    let number = |s: &str| {
        s.parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or("Invalid media measurement")
    };
    for line in include_str!("superpowers.tsv").lines() {
        let mut fields = line.split('\t');
        let path = fields.next().ok_or("Missing release path")?;
        validate_path(path)?;
        let sha256 = hash_hex(fields.next().ok_or("Missing release digest")?)?;
        let nums = fields
            .map(number)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let metrics = match *nums.as_slice() {
            [width, height] if path.ends_with(".png") && width <= 4096 && height <= 4096 => {
                Metrics::Image { width, height }
            }
            [channels, rate, frames]
                if path.ends_with(".ogg")
                    && channels <= 2
                    && (8000..=192000).contains(&rate)
                    && frames <= rate * 60 =>
            {
                Metrics::Sound {
                    channels,
                    rate,
                    frames,
                }
            }
            _ => return Err("Unsupported release measurements".into()),
        };
        if members.insert(path, Member { sha256, metrics }).is_some() {
            return Err("Duplicate Superpowers filename".into());
        }
    }
    if members.len() != COUNT {
        return Err("Incomplete Superpowers measurements".into());
    }
    Ok(members)
}
fn table() -> Result<&'static Members> {
    static MEMBERS: OnceLock<Result<Members>> = OnceLock::new();
    MEMBERS
        .get_or_init(load_table)
        .as_ref()
        .map_err(Clone::clone)
}
pub(super) fn member_id(pack: Pack, path: &str) -> Option<String> {
    table().ok()?.get(path)?;
    let base = path.rsplit_once('.')?.0;
    let id = format!("{}--{}", pack.key, base.replace('/', "--"));
    check_id(&id).ok().map(|_| id)
}

fn catalog(pack: Pack, body: &Value) -> Result<BTreeMap<&str, (u64, &str)>> {
    if body["sha"] != pack.commit
        || body["truncated"] != false
        || body["url"] != index(pack).split_once('?').unwrap().0
    {
        return Err("Unexpected or partial Superpowers Git tree".into());
    }
    let table = table()?;
    let mut selected = BTreeMap::new();
    for f in body["tree"].as_array().ok_or("Missing Git tree")? {
        let path = require(f, "path")?;
        if !table.contains_key(path) {
            continue;
        }
        let size = require_positive(f, "size")?;
        let blob = require(f, "sha")?;
        if f["type"] != "blob"
            || f["mode"] != "100644"
            || size > 256 << 10
            || blob.len() != 40
            || !blob.bytes().all(|v| v.is_ascii_hexdigit())
            || selected.insert(path, (size, blob)).is_some()
        {
            return Err("Unexpected Superpowers member".into());
        }
    }
    let mut digest = Sha256::new();
    for (path, (size, blob)) in &selected {
        digest.update(format!("/{path} {size} {blob}\n"));
    }
    if selected.len() != COUNT || format!("{:x}", digest.finalize()) != pack.scope_hash {
        return Err("Superpowers release membership changed".into());
    }
    Ok(selected)
}

fn kind(group: &str, stem: &str) -> &'static str {
    match group {
        "backgrounds" | "background-elements" | "layers" => "Background",
        "fx" => "Visual Effect",
        "HUD" | "hud" => "UI Sprite",
        "sounds" | "sound" => "Sound Effect",
        _ if stem.contains("sprite-sheet") => "Sprite Sheet",
        _ => "Sprite",
    }
}

pub(super) fn parse(pack: Pack, body: &Value) -> Result<Vec<RemoteAsset>> {
    let selected = catalog(pack, body)?;
    let proof = hash_hex(pack.proof_hash)?;
    super::proof(SOURCE, pack, pack.proof, &proof)?;
    super::proof(SOURCE, pack, "README.md", READ_ME)?;
    let table = table()?;
    let mut items = Vec::with_capacity(COUNT);
    for (path, (bytes, blob)) in selected {
        let member = &table[path];
        let id = member_id(pack, path).ok_or("Unsupported Superpowers filename")?;
        let (stem, format) = path
            .rsplit_once('.')
            .ok_or("Missing Superpowers extension")?;
        let (pack_name, relative) = stem.split_once('/').ok_or("Missing Superpowers pack")?;
        let group = relative
            .split_once('/')
            .ok_or("Missing Superpowers group")?
            .0;
        let file = path
            .rsplit('/')
            .next()
            .ok_or("Missing Superpowers filename")?;
        let label = match pack_name {
            "backgrounds" => "Backgrounds",
            "medieval-fantasy" => "Medieval Fantasy",
            "ninja-adventure" => "Ninja Adventure",
            "prehistoric-platformer" => "Prehistoric Platformer",
            "rpg-battle-system" => "RPG Battle System",
            _ => return Err("Unsupported Superpowers pack".into()),
        };
        let kind = kind(group, stem);
        let title = format!("{label} · {}", relative.replace(['/', '-', '_'], " "));
        let mut item = initial(SOURCE, &id, &title, kind, &pack.github(pack.proof))?;
        item.creator = "Pixel-boy".into();
        item.url = pack.github(path);
        item.published = Some("2019-09-21T20:04:11Z".into());
        item.version = Some(pack.commit.into());
        item.tags = vec![
            "Superpowers".into(),
            label.into(),
            group.into(),
            kind.into(),
        ];
        let url = pack.raw(path);
        item.preview_url = Some(url.clone());
        item.metadata = json!({
            "collection":label,"publisher":"Sparklin Labs","creator_url":"https://twitter.com/2pblog1",
            "repository":format!("https://github.com/{}",pack.repo),"source_revision":pack.commit,
            "published_scope":"Repository release commit. Original file creation date unknown.",
            "relative_path":path,"original_filename":file,"info_url":index(pack),
            "license_evidence":"Sparklin Labs release README and CC0 license at the reviewed commit",
            "license_scope":"Selected PNG and Ogg game assets","license_document_sha256":proof,
            "credits_url":pack.github("README.md"),"credits_sha256":READ_ME,"git_blob_sha1":blob,
            "release_manifest_sha256":pack.scope_hash,"sha256":member.sha256,
            "stats_evidence":"Measured from the selected release file",
            "title_evidence":"Collection and original relative path with normalized separators",
        });
        let mut add = |key: &str, v: Value| item.metadata[key] = v;
        match member.metrics {
            Metrics::Image { width, height } => {
                item.tags
                    .extend(["2D".into(), "pixel art".into(), "sprite".into()]);
                item.description =
                    format!("{label} by Pixel-boy. Original {width} × {height} PNG.");
                add("max_resolution", json!([width, height]));
                add("stats", json!({"height":height,"width":width}));
            }
            Metrics::Sound {
                channels,
                rate,
                frames,
            } => {
                item.tags
                    .extend(["SFX".into(), "audio".into(), "cue".into()]);
                let duration = f64::from(frames) / f64::from(rate);
                item.description =
                    format!("{label} by Pixel-boy. Ogg Vorbis, {duration:.2} seconds.");
                add("channels", json!(channels));
                add("sampleRate", json!(rate));
                add("durationSeconds", json!(duration));
                add("frames", json!(frames));
                add("codec", json!("Vorbis"));
            }
        }
        item.variants.push(Variant {
            id: format.into(),
            format: format.into(),
            filename: file.into(),
            url,
            bytes: Some(bytes),
            ..Default::default()
        });
        items.push(item);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_members_and_complete_trees() {
        let pack = RELEASE[0];
        let counts = table().unwrap();
        assert_eq!(counts.len(), 839);
        let mut hashes = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        for (path, m) in counts {
            let id = member_id(pack, path).unwrap();
            assert_eq!(
                crate::identify_url(&pack.github(path)).unwrap(),
                (SOURCE.id().into(), id.clone())
            );
            assert!(ids.insert(id));
            assert!(hashes.insert(&m.sha256));
        }
        for path in [
            "README.md",
            "shaders/code.glsl",
            "ninja-adventure/musics/theme-1.ogg",
            "ninja-adventure/../sounds/menu-1.ogg",
            "ninja-adventure/sounds/menu-1.ogg?token=x",
        ] {
            assert!(member_id(pack, path).is_none());
        }
        let url = index(pack);
        let mut tree = json!({"sha":pack.commit,"truncated":true,"url":url.split_once('?').unwrap().0,"tree":[]});
        assert!(catalog(pack, &tree).is_err());
        tree["truncated"] = false.into();
        assert!(catalog(pack, &tree).is_err());
    }
}
