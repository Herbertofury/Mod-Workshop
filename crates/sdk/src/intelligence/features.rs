//! Domain labels, searchable concepts and measured media properties.
//! Library notes, creator data, URLs and arbitrary JSON are never model prompts.
use super::*;
use image::ImageReader;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Default)]
pub(super) struct Features {
    pub weights: BTreeMap<String, u16>,
}
fn canonical(t: &str) -> Option<&'static str> {
    Some(match t {
        "oak" | "pine" | "birch" | "cedar" | "spruce" | "fir" | "shrub" | "leaf" | "leaves"
        | "woodland" | "forest" | "foliage" | "woods" | "tree" | "vegetation" | "plant"
        | "bush" => "woodland",
        "stone" | "rock" | "boulder" | "granite" | "pebble" | "cliff" | "quarry" => "stone",
        "terrain" | "landscape" | "ground" | "gravel" | "soil" | "grass" | "meadow" | "hill"
        | "mountain" => "terrain",
        "water" | "river" | "lake" | "ocean" | "sea" | "stream" | "wave" | "waterfall"
        | "underwater" => "water",
        "winter" | "snow" | "snowy" | "ice" | "frost" | "glacier" | "frozen" => "winter",
        "sky" | "skybox" | "cloud" | "cloudy" | "sunset" | "sunrise" | "hdri" | "hdris"
        | "panorama" => "sky",
        "flame" | "fire" | "ember" | "campfire" | "burning" => "fire",
        "architecture" | "building" | "house" | "cottage" | "hut" | "barn" | "cabin" | "tower"
        | "castle" | "village" => "architecture",
        "street" | "city" | "urban" | "road" | "traffic" | "town" | "sidewalk" => "urban",
        "car" | "truck" | "automobile" | "vehicle" | "bus" | "motorcycle" | "bicycle" | "van"
        | "suv" => "vehicle",
        "boat" | "ship" | "vessel" | "yacht" | "sailboat" | "canoe" | "ferry" => "watercraft",
        "aircraft" | "jet" | "helicopter" | "airplane" | "plane" => "aircraft",
        "chair" | "table" | "stool" | "furniture" | "armchair" | "desk" | "sofa" | "couch"
        | "bench" | "shelf" => "furniture",
        "garment" | "clothing" | "clothes" | "jacket" | "shirt" | "pants" | "trouser" | "suit"
        | "outfit" | "apparel" => "clothing",
        "character" | "avatar" | "npc" | "humanoid" | "person" | "human" => "character",
        "animal" | "fish" | "dog" | "cat" | "bird" | "horse" | "wildlife" | "creature" => "animal",
        "animation" | "motion" | "walk" | "walking" | "run" | "running" | "jog" | "idle"
        | "jump" | "animated" | "dance" | "swim" | "swimming" => "motion",
        "rig" | "rigged" | "skeleton" | "skeletal" | "skinned" | "armature" | "bone" => "rigged",
        "model" | "geometry" | "mesh" | "meshes" | "3d" => "mesh",
        "interface" | "ui" | "gui" | "hud" | "menu" | "button" | "cursor" | "panel" | "tooltip" => {
            "interface"
        }
        "icon" | "glyph" | "symbol" | "pictogram" => "icon",
        "font" | "typeface" | "typography" | "lettering" => "typeface",
        "sprite" | "spritesheet" | "tileset" | "pixel" | "tilemap" | "tile" => "sprite",
        "sound" | "audio" | "sfx" | "effect" | "foley" | "cue" | "footstep" | "click"
        | "sample" => "audio",
        "music" | "musical" | "instrument" | "melody" | "beat" | "song" | "score"
        | "soundtrack" | "loop" => "music",
        "ambient" | "ambience" | "ambiance" | "soundscape" | "atmosphere" => "ambience",
        "texture" | "material" | "albedo" | "roughness" | "normal" | "pbr" | "diffuse"
        | "metallic" | "displacement" => "material",
        "transparent" | "transparency" | "alpha" | "cutout" => "alpha",
        "violet" | "purple" | "lavender" | "lilac" => "purple",
        "teal" | "turquoise" | "cyan" | "aqua" => "cyan",
        "scarlet" | "crimson" | "red" => "red",
        "navy" | "blue" | "azure" => "blue",
        "emerald" | "green" | "lime" => "green",
        _ => return None,
    })
}
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| (2..=48).contains(&w.len()))
        .map(str::to_lowercase)
        .filter(|w| {
            !matches!(
                w.as_str(),
                "the"
                    | "with"
                    | "and"
                    | "that"
                    | "for"
                    | "from"
                    | "this"
                    | "are"
                    | "an"
                    | "to"
                    | "of"
                    | "in"
                    | "by"
                    | "on"
                    | "is"
                    | "as"
                    | "or"
                    | "asset"
                    | "assets"
                    | "find"
                    | "show"
                    | "me"
                    | "some"
                    | "my"
                    | "use"
            )
        })
}
fn stem(token: &str) -> &str {
    if token.len() > 3
        && !["ss", "us", "is"]
            .iter()
            .any(|ending| token.ends_with(ending))
    {
        token.strip_suffix('s').unwrap_or(token)
    } else {
        token
    }
}
fn plain(s: &str) -> bool {
    let t = s.to_lowercase();
    !t.contains(['@', '/', '\\', ':', '?', '=', '&', '%', '#'])
        && ![
            "apikey",
            "api key",
            "accesskey",
            "access key",
            "bearer",
            "token",
            "secret",
            "password",
            "authorization",
            "api_key",
            "api-key",
            "session",
            "cookie",
            "credential",
            "ghp_",
            "github_pat_",
            "hf_",
            "www.",
            "private key",
        ]
        .iter()
        .any(|v| t.contains(v))
}
pub(super) fn valid_tag(s: &str) -> bool {
    (2..=48).contains(&s.len())
        && plain(s)
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | ' ' | '_'))
        && s.chars().next().is_some_and(char::is_alphanumeric)
        && !matches!(
            s.to_lowercase().as_str(),
            "free"
                | "cc0"
                | "commercial"
                | "licensed"
                | "unlicensed"
                | "redistributable"
                | "royalty-free"
                | "owned"
                | "paid"
        )
}
pub(super) fn valid_caption(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 480
        && plain(s)
        && s.chars()
            .all(|c| c.is_alphanumeric() || " -_.,()'’×".contains(c))
}
impl Features {
    fn add(&mut self, key: String, weight: u16) {
        let old = self.weights.entry(key).or_default();
        *old = (*old).max(weight);
    }
    fn text(&mut self, s: &str, strength: u16, max: usize) {
        for token in words(s).take(max) {
            let t = stem(&token);
            self.add(t.to_owned(), strength);
            if let Some(concept) = canonical(&token).or_else(|| canonical(t)) {
                self.add(format!("~{concept}"), strength);
            }
        }
    }
    pub fn query(s: &str) -> Result<Self> {
        if s.len() > 2048 || s.chars().any(char::is_control) {
            return Err("Use a short plain-text asset query".into());
        }
        let mut f = Self::default();
        f.text(s, 10, 128);
        if f.weights.is_empty() {
            return Err("Enter at least one searchable term".into());
        }
        Ok(f)
    }
    pub fn asset(a: &Asset) -> Self {
        let mut f = Self::default();
        f.text(&a.name, 10, 48);
        f.text(&a.source.title, 10, 48);
        f.text(&a.source.filename, 7, 48);
        for s in a.tags.iter().chain(&a.source.tags).take(64) {
            f.text(s, 9, 8);
        }
        for s in [&a.source.game, &a.source.franchise, &a.category, &a.format] {
            f.text(s, 6, 12);
        }
        for property in measured(a) {
            f.text(&property, 7, 6);
        }
        // Textual descriptions are useful for local matching, but never leave the Rust search.
        f.text(&a.source.description, 3, 96);
        f
    }
    pub fn terms(&self) -> Vec<(u64, u16)> {
        let mut terms: Vec<_> = self.weights.iter().map(|(s, w)| (key(s), *w)).collect();
        terms.sort_unstable();
        terms.dedup_by_key(|(k, _)| *k);
        terms
    }
}

pub(super) fn key(s: &str) -> u64 {
    let bytes = Sha256::digest(s.as_bytes());
    u64::from_le_bytes(bytes[..8].try_into().unwrap())
}

pub(super) fn measured(a: &Asset) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    let data = &a.technical;
    let mut add = |s: &str| {
        tags.insert(s.to_owned());
    };
    if let (Some(w), Some(h)) = (data["width"].as_u64(), data["height"].as_u64())
        && w > 0
        && h > 0
    {
        add(if w == h {
            "square"
        } else if w > h {
            "horizontal"
        } else {
            "vertical"
        });
        if w.max(h) >= 3840 {
            add("4k")
        } else if w.max(h) >= 1920 {
            add("hd")
        }
        if Some(w) == h.checked_mul(2) && a.category == "HDRIs" {
            add("panorama")
        }
    }
    if data["alpha"] == true {
        add("alpha channel")
    }
    if data["bones"].as_u64().is_some_and(|n| n > 0)
        || data["skins"].as_u64().is_some_and(|n| n > 0)
    {
        add("rigged")
    }
    if data["triangles"].as_u64().is_some_and(|n| n > 0) {
        add("mesh")
    }
    if data["frames"].as_u64().is_some_and(|n| n > 1)
        || data["animations"].as_array().is_some_and(|x| !x.is_empty())
    {
        add("animated")
    }
    if a.category == "Audio" {
        match data["channels"].as_u64() {
            Some(1) => add("mono"),
            Some(2) => add("stereo"),
            _ => {}
        }
        if data["duration_ms"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= 3000)
        {
            add("short clip")
        }
    }
    tags
}

pub(super) fn suggested(a: &Asset) -> BTreeMap<String, String> {
    let mut tags = BTreeMap::new();
    let mut add = |tag: &str, reason: &str| {
        let tag = tag.trim().to_lowercase();
        if valid_tag(&tag) && !a.tags.iter().any(|other| other.to_lowercase() == tag) {
            tags.entry(tag).or_insert_with(|| reason.to_string());
        }
    };
    for tag in measured(a) {
        add(&tag, "inspected media")
    }
    for tag in [&a.category, &a.format] {
        add(tag, "library type")
    }
    for tag in [&a.source.game, &a.source.franchise] {
        add(tag, "source context")
    }
    for s in [&a.source.title, &a.name] {
        for key in words(s)
            .take(40)
            .filter_map(|t| canonical(&t).or_else(|| canonical(stem(&t))))
        {
            add(key, "title concept")
        }
    }
    for tag in a.source.tags.iter().take(24) {
        add(tag, "source tag")
    }
    tags
}

pub(super) fn caption(a: &Asset) -> String {
    let mut facts = vec![a.category.to_lowercase()];
    let data = &a.technical;
    let n = |key: &str| data[key].as_u64();
    if let (Some(w), Some(h)) = (n("width"), n("height")) {
        facts.push(format!("{w} × {h} pixels"))
    }
    if let Some(count) = n("triangles") {
        facts.push(format!("{count} triangles"))
    }
    if let Some(length) = n("duration_ms") {
        facts.push(format!("{length} ms"))
    }
    if a.category == "Audio"
        && let Some(rate) = n("sample_rate")
    {
        facts.push(format!("{rate} Hz"))
    }
    let kind = if valid_tag(&a.format) {
        a.format.to_uppercase()
    } else {
        "Local".into()
    };
    format!("{kind} file ({})", facts.join(", "))
}

/// Only bounded descriptive labels are eligible as model input. In particular
/// custom fields, display names, personal tags, notes, descriptions and URLs
/// are excluded. An untitled file contributes known concepts, never its name.
pub(super) fn model_text(a: &Asset) -> String {
    let mut tokens = Vec::new();
    if a.source.title.is_empty() && plain(&a.source.filename) {
        for label in words(&a.source.filename)
            .take(16)
            .filter_map(|w| canonical(&w).or_else(|| canonical(stem(&w))))
        {
            if !tokens.iter().any(|t| t == label) {
                tokens.push(label.to_owned());
            }
        }
    }
    for s in [&a.source.title, &a.category, &a.format]
        .into_iter()
        .chain(a.source.tags.iter().take(16))
    {
        if s.len() <= 180 && plain(s) {
            for token in words(s).filter(|w| w.len() <= 28).take(16) {
                if !tokens.contains(&token) {
                    tokens.push(token);
                }
            }
        }
    }
    tokens.truncate(54);
    tokens.extend(measured(a));
    tokens.join(" ")
}
pub(super) fn model_query(s: &str) -> Result<String> {
    if !plain(s) || s.len() > 512 || s.chars().any(char::is_control) {
        return Err("Use a short query without paths, URLs or account information".into());
    }
    let text = words(s)
        .filter(|s| s.len() <= 28)
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return Err("An embedding query needs searchable words".into());
    }
    Ok(text)
}

/// Read only small native images. The image crate enforces decompression limits.
/// Alpha-channel presence and actual nonopaque samples are distinct facts.
pub(super) fn colors(a: &Asset, path: &Path) -> Result<Vec<String>> {
    if !matches!(
        a.format.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tga"
    ) || a.bytes > 12 * 1024 * 1024
        || a.technical["inspection_error"].is_string()
    {
        return Ok(vec![]);
    }
    let mut r = ImageReader::open(path)
        .map_err(msg)?
        .with_guessed_format()
        .map_err(msg)?;
    if r.format().is_none() {
        return Ok(vec![]);
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(72 * 1024 * 1024);
    r.limits(limits);
    let Ok(image) = r.decode() else {
        return Ok(vec![]);
    };
    let img = image.thumbnail(96, 96).into_rgba8();
    let mut counts = [0usize; 11];
    let mut transparent = false;
    for p in img.pixels() {
        let [r, g, b, alpha] = p.0;
        transparent |= alpha < 255;
        if alpha < 32 {
            continue;
        }
        let (r, g, b) = (r as f32, g as f32, b as f32);
        let high = r.max(g).max(b);
        let low = r.min(g).min(b);
        let delta = high - low;
        let slot = if high < 35. {
            8
        } else if delta / high < 0.15 {
            if high > 218. { 9 } else { 10 }
        } else {
            let hue = 60.0
                * (if high == r {
                    ((g - b) / delta).rem_euclid(6.)
                } else if high == g {
                    (b - r) / delta + 2.
                } else {
                    (r - g) / delta + 4.
                });
            match hue as u32 {
                0..=15 | 346..=359 => 0,
                16..=43 => 1,
                44..=69 => 2,
                70..=154 => 3,
                155..=195 => 4,
                196..=251 => 5,
                252..=290 => 6,
                _ => 7,
            }
        };
        counts[slot] += 1;
    }
    let mut out = Vec::new();
    let names = [
        "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink", "black", "white",
        "gray",
    ];
    let total = counts.iter().sum::<usize>();
    if let Some((slot, count)) = counts.iter().enumerate().max_by_key(|(_, v)| *v)
        && total > 0
        && *count * 3 >= total
    {
        out.push(names[slot].to_string())
    }
    if transparent {
        out.push("transparent".into())
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_input_only_uses_bounded_source_labels_and_known_concepts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Personalfile Oak.txt");
        std::fs::write(&path, "private body").unwrap();
        let lib = Library::open(dir.path().join("library")).unwrap();
        let mut a = lib.import(&path, Default::default()).unwrap();
        a.name = "Personal label".into();
        a.notes = "private note".into();
        a.tags = vec!["personal tag".into()];
        a.collections = vec!["personal group".into()];
        a.fields.insert("project".into(), "private field".into());
        a.source.creator = "Personal identity".into();
        a.source.description = "private description".into();
        a.source.url = "https://example.org/private".into();
        a.source.tags = vec![
            "large pine".into(),
            "example@example.org".into(),
            "API Key Example".into(),
        ];
        assert_eq!(model_text(&a), "woodland references txt large pine");
        a.source.title = "Green Ridge".into();
        assert_eq!(model_text(&a), "green ridge references txt large pine");
        for bad in [
            "https://example.org",
            "folder/file",
            "example@example.org",
            "api key example",
            "session value",
        ] {
            assert!(model_query(bad).is_err());
        }
        assert_eq!(model_query("Find large trees").unwrap(), "large trees");
    }
}
