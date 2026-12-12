//! Shared, blocking public-source operations. Run them off the UI thread.
//! No browser state or credentials participate in these calls.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Public provider metadata. Empty fields indicate unavailable information.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct RemoteAsset {
    pub source: String,
    pub source_name: String,
    pub id: String,
    pub name: String,
    pub creator: String,
    pub license: String,
    pub license_url: String,
    pub url: String,
    pub kind: String,
    pub description: String,
    pub preview_url: Option<String>,
    pub tags: Vec<String>,
    /// Empty for search hits requiring a details call to enumerate files.
    pub variants: Vec<Variant>,
    pub free: bool,
    pub published: Option<String>,
    pub version: Option<String>,
    pub observed_at: u64,
    pub metadata: serde_json::Value,
}

impl RemoteAsset {
    /// Prefer the exact offered variant. A preselected original and its
    /// exports can have different checksums despite sharing one asset ID.
    fn transfer_digest(&self, variant: &str) -> &serde_json::Value {
        if self.metadata["variant_sha256"].is_object() {
            &self.metadata["variant_sha256"][variant]
        } else {
            &self.metadata["sha256"]
        }
    }
}

/// A named, provider-hosted file. An include is a member of the same selection.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Variant {
    pub id: String,
    pub filename: String,
    pub format: String,
    pub bytes: Option<u64>,
    pub url: String,
    pub md5: Option<String>,
    pub includes: Vec<Variant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub asset: RemoteAsset,
    pub variant: Variant,
    pub path: PathBuf,
    pub sha256: String,
    pub bytes: u64,
    pub dependencies: Vec<DownloadedFile>,
    pub downloaded_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadedFile {
    pub path: PathBuf,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchResult {
    pub items: Vec<RemoteAsset>,
    pub errors: Vec<String>,
    pub providers: Vec<ProviderPage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderPage {
    pub source: String,
    pub returned: usize,
    /// Page records excluded because a filter requires missing metadata.
    #[serde(default)]
    pub unchecked: usize,
    pub total: usize,
    pub next_offset: Option<usize>,
    pub stale: bool,
}

mod adapters;
mod audio;
mod blender;
mod catalog;
mod checkpoint;
mod commons;
mod control;
mod filter;
mod github;
mod http;
mod huggingface;
mod icons;
mod kitbitz;
mod kitpile;
mod loops;
mod manual;
mod svg;
mod transfer;
pub use audio::{audio_preview, waveform};
pub use catalog::{refresh_page, search, search_page};
pub use checkpoint::{
    CHECKPOINT_CAP_BYTES, TransferCheckpoint, checkpoint_id, checkpoints, discard_checkpoint,
};
pub use control::TransferControl;
pub use filter::{AssetFilter, search_filtered_page};
pub use github::{github_packs, glb_preview};
pub use icons::{
    cached_site_icon, fetch_account_icon, private_site_icon, site_icon, site_icon_url,
};
pub use manual::{
    ManualListing, ManualProvider, manual_listing, manual_search, manual_search_supported,
    manual_sources, private_manual_sources,
};
pub use svg::svg_preview;
pub use transfer::{
    download, download_checked, download_checkpointed, download_controlled, preview,
};

type Result<T> = std::result::Result<T, String>;

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Variant {
    /// Expected bytes of the exact choice, including required dependencies.
    pub fn total_bytes(&self) -> Option<u64> {
        self.includes.iter().try_fold(self.bytes?, |size, file| {
            size.checked_add(file.total_bytes()?)
        })
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
enum Source {
    PolyHaven,
    AmbientCg,
    ThreeDAssets,
    FreeSoundEffects,
    Kitbitz,
    Kenney,
    GithubIcons,
    HuggingFace,
    Blender,
    OgaKenney,
    FreesoundLoops,
    OgaQuaternius,
    Kitpile,
    Godot,
    KayKit,
    Superpowers,
    Commons,
}

const SOURCES: [Source; 17] = [
    Source::PolyHaven,
    Source::AmbientCg,
    Source::ThreeDAssets,
    Source::FreeSoundEffects,
    Source::Kitbitz,
    Source::Kenney,
    Source::GithubIcons,
    Source::HuggingFace,
    Source::Blender,
    Source::OgaKenney,
    Source::FreesoundLoops,
    Source::OgaQuaternius,
    Source::Kitpile,
    Source::Godot,
    Source::KayKit,
    Source::Superpowers,
    Source::Commons,
];

impl Source {
    fn check_id(self, id: &str) -> Result<()> {
        match self {
            Self::Kitbitz => kitbitz::check_asset_id(id).map(|_| ()),
            Self::Kitpile => kitpile::number(id).map(|_| ()),
            _ => check_id(id),
        }
    }
    fn full_catalog(self) -> bool {
        matches!(
            self,
            Self::PolyHaven
                | Self::Kitpile
                | Self::FreeSoundEffects
                | Self::Kenney
                | Self::GithubIcons
                | Self::Godot
                | Self::KayKit
                | Self::Superpowers
                | Self::Commons
                | Self::OgaKenney
                | Self::OgaQuaternius
                | Self::FreesoundLoops
                | Self::HuggingFace
                | Self::Blender
        )
    }
    fn id(self) -> &'static str {
        match self {
            Self::PolyHaven => "polyhaven",
            Self::AmbientCg => "ambientcg",
            Self::ThreeDAssets => "3dassets",
            Self::FreeSoundEffects => "free-sound-effects",
            Self::Kitbitz => "kitbitz",
            Self::Kitpile => "kitpile",
            Self::Kenney => "kenney",
            Self::GithubIcons => "github-icons",
            Self::Godot => "godot-library",
            Self::KayKit => "kaykit",
            Self::Superpowers => "superpowers",
            Self::Commons => "commons",
            Self::HuggingFace => "huggingface",
            Self::Blender => "blender",
            Self::OgaKenney => "oga-kenney",
            Self::OgaQuaternius => "oga-quaternius",
            Self::FreesoundLoops => "freesound-loops",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::PolyHaven => "Poly Haven",
            Self::AmbientCg => "ambientCG",
            Self::ThreeDAssets => "3DAssets.dev",
            Self::FreeSoundEffects => "Free Sound Effects",
            Self::Kitbitz => "Kitbitz",
            Self::Kitpile => "Kitpile",
            Self::Kenney => "Kenney Starter Kits",
            Self::GithubIcons => "GitHub Map Icons",
            Self::Godot => "Godot Asset Library",
            Self::KayKit => "KayKit",
            Self::Superpowers => "Superpowers Asset Packs",
            Self::Commons => "Wikimedia Commons",
            Self::HuggingFace => "Hugging Face 3D",
            Self::Blender => "Blender Asset Libraries",
            Self::OgaKenney => "OpenGameArt via Zuujis",
            Self::OgaQuaternius => "Quaternius via Zuujis",
            Self::FreesoundLoops => "Freesound Loops via Zenodo",
        }
    }
    fn parse(name: &str) -> Result<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "polyhaven"|"poly-haven"|"poly haven" => Ok(Self::PolyHaven),
            "ambientcg"|"ambient-cg" => Ok(Self::AmbientCg),
            "3dassets"|"3dassets.dev" => Ok(Self::ThreeDAssets),
            "free-sound-effects"|"free sound effects"|"fse" => Ok(Self::FreeSoundEffects),
            "kitbitz" | "kitbitz.art" => Ok(Self::Kitbitz),
            "kitpile" | "kitpile.com" => Ok(Self::Kitpile),
            "kenney" | "kenney starter kits" => Ok(Self::Kenney),
            "github-icons" | "github map icons" => Ok(Self::GithubIcons),
            "godot-library" | "godot asset library" | "godot" => Ok(Self::Godot),
            "kaykit" | "kaykit game assets" => Ok(Self::KayKit),
            "superpowers" | "superpowers asset packs" | "sparklin" => Ok(Self::Superpowers),
            "commons" | "wikimedia commons" | "wikimedia-commons" => Ok(Self::Commons),
            "oga-kenney" | "opengameart via zuujis" => Ok(Self::OgaKenney),
            "oga-quaternius" | "quaternius via zuujis" => Ok(Self::OgaQuaternius),
            "freesound-loops" | "freesound loops via zenodo" => Ok(Self::FreesoundLoops),
            "blender" | "blender asset libraries" | "blender-libraries" => Ok(Self::Blender),
            "huggingface" | "hugging-face" | "hugging face" | "hugging face 3d" => Ok(Self::HuggingFace),
            _ => Err("Unsupported asset source. Select a live adapter or import an authorized local file".into())
        }
    }
    fn page_url(self, id: &str) -> String {
        match self {
            Self::PolyHaven => format!("https://polyhaven.com/a/{id}"),
            Self::Kitpile => format!("https://kitpile.com/en/assets/{id}"),
            Self::AmbientCg => format!("https://ambientcg.com/a/{id}"),
            Self::ThreeDAssets => format!("https://3dassets.dev/assets/{id}"),
            Self::Blender | Self::FreesoundLoops | Self::Commons => String::new(),
            // The provider's stable IDs differ from its friendly listing slugs.
            Self::Kitbitz
            | Self::Kenney
            | Self::GithubIcons
            | Self::Godot
            | Self::KayKit
            | Self::Superpowers
            | Self::HuggingFace
            | Self::OgaKenney
            | Self::OgaQuaternius => String::new(),
            Self::FreeSoundEffects => {
                format!("https://hipdiscovery.github.io/Free-Sound-Effects/?q={id}")
            }
        }
    }
}

pub fn sources() -> Vec<String> {
    SOURCES.map(|s| s.id().to_owned()).to_vec()
}

/// Return the canonical adapter identifier, including the historical catalog alias.
pub fn source_id(source: &str) -> Result<&'static str> {
    Source::parse(source).map(Source::id)
}

pub fn source_name(source: &str) -> Result<&str> {
    Source::parse(source).map(Source::name)
}

fn check_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 180
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return Err("Expected the exact public source item ID".into());
    }
    Ok(())
}

/// Resolve fresh provider evidence and all supported variant metadata.
pub fn details(source: &str, id: &str) -> Result<RemoteAsset> {
    let source = Source::parse(source)?;
    if source == Source::Kitbitz && !id.contains(':') {
        return adapters::details(source, &kitbitz::resolve_alias(id)?);
    }
    source.check_id(id)?;
    adapters::details(source, id)
}

/// Parse supported public listings and Blender library file identities.
/// Blender file addresses must match the complete verified catalog entry
/// in from_url. Neither path downloads the referenced file.
/// Kitbitz URLs yield a listing alias. Details resolves its canonical asset ID.
pub fn identify_url(raw: &str) -> Result<(String, String)> {
    let url = http::clean_url(raw.trim())?;
    let path = url.path().trim_end_matches('/');
    let (source, id) = match (url.host_str(), path, url.query()) {
        (Some("github.com"), path, None) => return github::identify(path),
        (Some("commons.wikimedia.org"), _, None) => (Source::Commons, commons::identify(&url)?),
        (Some("freesound.org"), _, None) => {
            return Ok((
                Source::FreesoundLoops.id().into(),
                loops::identify(&url)?.into(),
            ));
        }
        (Some("huggingface.co"), path, None) => return huggingface::identify(path),
        (Some("kitpile.com"), path, None) => (
            Source::Kitpile,
            path.strip_prefix("/en/assets/")
                .or_else(|| path.strip_prefix("/zh/assets/"))
                .ok_or("Expected a Kitpile asset page")?,
        ),
        (Some("cdn.extensions.blender.org"), _, Some(_)) => return blender::identify(&url),
        (Some("kitbitz.art"), path, None) => {
            return Ok((Source::Kitbitz.id().into(), kitbitz::link_alias(path)?));
        }
        (Some("polyhaven.com" | "www.polyhaven.com"), path, None) => {
            let (_, id) = path
                .rsplit_once("/a/")
                .filter(|(lang, _)| {
                    lang.is_empty()
                        || lang.starts_with('/')
                            && lang.len() <= 7
                            && lang[1..]
                                .bytes()
                                .all(|c| c.is_ascii_alphabetic() || c == b'-')
                })
                .ok_or("Expected a Poly Haven asset page")?;
            (Source::PolyHaven, id)
        }
        (Some("ambientcg.com" | "www.ambientcg.com"), path, None) => (
            Source::AmbientCg,
            path.strip_prefix("/a/")
                .ok_or("Expected an ambientCG asset page")?,
        ),
        (Some("ambientcg.com" | "www.ambientcg.com"), "/view", Some(q)) => (
            Source::AmbientCg,
            q.strip_prefix("id=")
                .ok_or("Expected an ambientCG asset ID")?,
        ),
        (Some("3dassets.dev"), path, None) => (
            Source::ThreeDAssets,
            path.strip_prefix("/assets/")
                .ok_or("Expected a 3DAssets.dev asset page")?,
        ),
        (Some("hipdiscovery.github.io"), "/Free-Sound-Effects", Some(q)) => (
            Source::FreeSoundEffects,
            q.strip_prefix("q=")
                .ok_or("Expected a Kenney sound cue ID")?,
        ),
        _ => {
            return Err(
                "Paste a supported public listing URL without tracking or account parameters"
                    .into(),
            );
        }
    };
    source.check_id(id)?;
    Ok((source.id().to_owned(), id.to_owned()))
}

pub fn from_url(raw: &str) -> Result<RemoteAsset> {
    let (source, id) = identify_url(raw)?;
    let item = details(&source, &id)?;
    if source == Source::Blender.id() && !item.variants.iter().any(|file| file.url == raw.trim()) {
        return Err("Blender file address changed since review".into());
    }
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_sources_and_links() {
        assert_eq!(source_id("Poly Haven").unwrap(), "polyhaven");
        assert_eq!(source_id("poly-haven").unwrap(), "polyhaven");
        for provider in SOURCES {
            if !github::packs(provider).is_empty()
                || matches!(
                    provider,
                    Source::HuggingFace
                        | Source::Blender
                        | Source::FreesoundLoops
                        | Source::Commons
                )
            {
                continue;
            }
            if provider == Source::Kitbitz {
                assert_eq!(
                    identify_url(
                        "https://kitbitz.art/illustrations/halloween-kit/spotted-mushroom-28dbe5c2"
                    ),
                    Ok((
                        "kitbitz".into(),
                        "halloween-kit__spotted-mushroom-28dbe5c2".into()
                    ))
                );
                continue;
            }
            if provider == Source::Kitpile {
                assert_eq!(
                    identify_url(&provider.page_url("mage-19")),
                    Ok(("kitpile".into(), "mage-19".into()))
                );
                continue;
            }
            let url = provider.page_url("Asset_A-1");
            assert_eq!(
                identify_url(&url),
                Ok((provider.id().into(), "Asset_A-1".into()))
            );
        }
        assert_eq!(
            identify_url("https://ambientcg.com/view?id=Stone01"),
            Ok(("ambientcg".into(), "Stone01".into()))
        );
        for raw in [
            "https://ambientcg.com/view?id=X&token=private",
            "https://polyhaven.com/a/../a/m",
            "https://polyhaven.com/a/%2E./a/m",
            "https://polyhaven.com/a/test%2f",
            "https://polyhaven.com.evil.com/a/test",
            "https://polyhaven.com/a/test?signature=foo",
            "https://3dassets.dev/assets/a/model.glb",
            "https://cdn.3dassets.dev/assets/1/v1/model.glb",
        ] {
            assert!(identify_url(raw).is_err(), "{raw}");
        }
        assert!(details("unsupported", "secret").is_err());
        assert!(details("polyhaven", "x/../abc").is_err());
    }
}
