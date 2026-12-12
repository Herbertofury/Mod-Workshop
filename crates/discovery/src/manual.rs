//! Offline provenance for files obtained by the user through official tools.
//! This module does not fetch pages or receive browser state. Recognizing an
//! address establishes neither access to the listing nor rights to its files.
use crate::{Result, http};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManualProvider {
    pub id: String,
    pub name: String,
    pub url: String,
    pub operation: String,
    pub reason: String,
    pub mature: bool,
    pub listing_supported: bool,
    /// Whether the site has a reviewed public browser search destination.
    pub search_supported: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManualListing {
    pub provider: ManualProvider,
    /// Reference-only namespace. Never pass this ID to the transfer service.
    pub id: String,
    /// Public listing address, without query parameters or fragments.
    pub url: String,
}

#[derive(Deserialize)]
struct Directory {
    schema_version: u32,
    providers: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    url: String,
    #[serde(default)]
    audience: String,
}

fn reason(id: &str, private: bool) -> Option<&'static str> {
    if private {
        return matches!(id,"smutbase"|"open3dlab"|"sfmlab").then_some(
            "Private, opt-in source. Use manually authorized file intake outside public discovery. User settings and provider restrictions apply. No automated sessions or downloads."
        );
    }
    Some(match id {
        "blenderkit" => {
            "Use the official Blendkit add-on. Check the selected asset’s license and plan."
        }
        "sketchfab" => {
            "Use a signed-in Sketchfab account for authorized downloads. Record the creator and model license."
        }
        "fab" => {
            "Review the offer, license and library access on Fab. Use the publisher’s delivery options."
        }
        "kenney" => {
            "For packs outside the reviewed starter kits, use Kenney’s asset page and retain the bundled license."
        }
        "oga" => {
            "Review the asset and its available license choices on OpenGameArt. Record the exact license selected."
        }
        "quaternius" => {
            "Check the selected kit tier on Quaternius. Free samples and source editions can have different contents."
        }
        "itch" => "Use the creator’s itch.io page. Keep any purchase or download keys private.",
        "mixamo" => {
            "Choose and export the animation in Adobe Mixamo. Record the title and export settings manually."
        }
        "models-resource" | "sounds-resource" | "textures-resource" => {
            "A community archive entry is a reference only. Verify authorization from the rights holder before importing a file."
        }
        "freesound" => {
            "Use Freesound for the authorized original. Review the sound’s exact license and attribution terms."
        }
        "github" => {
            "For other public releases, check the asset’s license separately from the code license."
        }
        "hugging-face" => {
            "For other public datasets, review the dataset card, access terms and individual file rights."
        }
        "unity" => {
            "Use Unity’s official Asset Store and Package Manager. Confirm the license for the selected seat and project."
        }
        "nexus" => {
            "Use the author’s Nexus Mods listing. Review its permissions, dependencies and exact file version."
        }
        _ => return None,
    })
}

// Use the project's existing curated identities, including separate audience
// settings. A new directory entry cannot implicitly enable a manual route.
fn entries(private: bool) -> impl Iterator<Item = &'static Entry> {
    static ROWS: OnceLock<Vec<Entry>> = OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_str::<Directory>(include_str!("../../../spec/asset-source-registry.json"))
            .ok()
            .filter(|directory| directory.schema_version == 1)
            .map(|directory| directory.providers)
            .unwrap_or_default()
    })
    .iter()
    .filter(move |entry| {
        if private {
            entry.audience == "mature"
        } else {
            matches!(entry.audience.as_str(), "" | "general")
        }
    })
}

pub(super) fn public_origins() -> impl Iterator<Item = (&'static str, &'static str)> {
    entries(false).map(|row| (row.id.as_str(), row.url.as_str()))
}

fn read_directory(private: bool) -> Vec<ManualProvider> {
    entries(private)
        .filter_map(|entry| {
            let reason = reason(&entry.id, private)?;
            let url = http::clean_url(&entry.url).ok()?;
            if url.query().is_some() {
                return None;
            }
            Some(ManualProvider {
                listing_supported: !private && entry.id != "mixamo",
                search_supported: !private
                    && search_route(&entry.id)
                        .and_then(|(site, _)| http::clean_url(site).ok())
                        .is_some_and(|site| site.host_str() == url.host_str()),
                id: entry.id.clone(),
                name: entry.name.clone(),
                url: entry.url.clone(),
                operation: if private {
                    "unsupported"
                } else {
                    "manual-import"
                }
                .into(),
                reason: reason.into(),
                mature: private,
            })
        })
        .collect()
}

fn general() -> &'static [ManualProvider] {
    static GENERAL: OnceLock<Vec<ManualProvider>> = OnceLock::new();
    GENERAL.get_or_init(|| read_directory(false))
}

/// General manual routes only. Never merged into automatic discovery.
pub fn manual_sources() -> Vec<ManualProvider> {
    general().to_vec()
}

// Official search forms and destinations. The application does not retrieve
// or parse search results, make account requests or attach these addresses
// to an asset record. The user chooses which site receives the public terms.
fn search_route(provider: &str) -> Option<(&'static str, &'static str)> {
    Some(match provider {
        "blenderkit" => ("https://www.blendkit.com/", "query"),
        "sketchfab" => ("https://sketchfab.com/search?type=models", "q"),
        "fab" => ("https://www.fab.com/search", "q"),
        "kenney" => ("https://kenney.nl/assets", "search"),
        "oga" => ("https://opengameart.org/art-search", "keys"),
        // c.2 is the Game assets facet linked by itch.io's search form.
        "itch" => ("https://itch.io/search?facets=c.2", "q"),
        "freesound" => ("https://freesound.org/search/", "q"),
        "github" => ("https://github.com/search?type=repositories", "q"),
        "hugging-face" => ("https://huggingface.co/datasets", "search"),
        "unity" => ("https://assetstore.unity.com/search", "q"),
        _ => return None,
    })
}

/// Pure local check for reviewed destinations in the general directory.
pub fn manual_search_supported(provider: &str) -> bool {
    general()
        .iter()
        .any(|entry| entry.id == provider && entry.search_supported)
}

/// Build a public browser destination. No HTTP call or account operation.
/// The caller must let the user choose the site before opening this URL.
pub fn manual_search(provider: &str, query: &str) -> Result<String> {
    let (base, key) = search_route(provider)
        .filter(|_| manual_search_supported(provider))
        .ok_or("This site has no reviewed public search address")?;
    let query = query.trim_matches(' ');
    if query.chars().count() > 120
        || !query.chars().any(char::is_alphanumeric)
        || !query
            .chars()
            .all(|c| c.is_alphanumeric() || " -_.,'()&+".contains(c))
    {
        return Err("Enter up to 120 characters of public keywords. Omit addresses, private details and links".into());
    }
    let mut url = http::clean_url(base)?;
    url.query_pairs_mut().append_pair(key, query);
    Ok(url.into())
}

/// Separate opt-in metadata only. Neither public lookup nor transfer routes
/// accept these providers, even after the private directory has been viewed.
pub fn private_manual_sources(opt_in: bool) -> Vec<ManualProvider> {
    if opt_in { read_directory(true) } else { vec![] }
}

fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 130
        && !s.starts_with('.')
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
}
fn number(value: &str) -> bool {
    value.len() <= 18
        && !value.starts_with('0')
        && value.bytes().all(|c| c.is_ascii_digit())
        && !value.is_empty()
}
fn hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|c| c.is_ascii_hexdigit())
}
fn uuid(value: &str) -> bool {
    let sizes = [8, 4, 4, 4, 12];
    value.split('-').count() == sizes.len() && value.split('-').zip(sizes).all(|(s, n)| hex(s, n))
}

fn reserved(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    matches!(
        s.as_str(),
        "login"
            | "logout"
            | "signin"
            | "sign-in"
            | "signup"
            | "account"
            | "accounts"
            | "auth"
            | "settings"
            | "oauth"
            | "oauth2"
            | "api"
            | "purchase"
            | "purchases"
            | "payment"
            | "checkout"
            | "cart"
            | "download"
            | "downloads"
            | "dashboard"
            | "admin"
            | "profile"
            | "private"
            | "new"
            | "user"
            | "users"
            | "session"
            | "token"
            | "access"
            | "recovery"
            | "password"
            | "keys"
            | "billing"
            | "register"
            | "redeem"
            | "invite"
            | "raw"
            | "resolve"
            | "organizations"
            | "orgs"
            | "notifications"
            | "search"
            | "marketplace"
    ) || [
        "ghp_",
        "ghs_",
        "github_pat_",
        "hf_",
        "sk-",
        "access_token",
        "api_key",
        "bearer_",
    ]
    .iter()
    .any(|prefix| s.starts_with(prefix))
        || [
            ".zip", ".rar", ".7z", ".exe", ".dmg", ".blend", ".fbx", ".glb", ".png", ".jpg",
            ".ogg", ".wav",
        ]
        .iter()
        .any(|suffix| s.ends_with(suffix))
}

fn parse(host: &str, path: &[&str]) -> Option<(&'static str, String)> {
    if path.iter().any(|part| !slug(part) || reserved(part)) {
        return None;
    }
    let pair = match (host, path) {
        (
            "www.blendkit.com" | "blendkit.com" | "www.blenderkit.com" | "blenderkit.com",
            [
                "get-blendkit" | "get-blenderkit" | "asset-gallery-detail",
                id,
            ],
        ) if uuid(id) => ("blenderkit", id.to_ascii_lowercase()),
        ("sketchfab.com" | "www.sketchfab.com", ["3d-models", slug]) => {
            let id = slug.rsplit('-').next()?;
            if !hex(id, 32) {
                return None;
            }
            ("sketchfab", id.to_ascii_lowercase())
        }
        ("www.fab.com" | "fab.com", ["listings", id]) if uuid(id) => {
            ("fab", id.to_ascii_lowercase())
        }
        ("www.kenney.nl" | "kenney.nl", ["assets", id]) => ("kenney", (*id).into()),
        ("opengameart.org" | "www.opengameart.org", ["content", id]) => ("oga", (*id).into()),
        ("www.quaternius.com" | "quaternius.com", ["packs", id]) => {
            let pack = id.strip_suffix(".html").unwrap_or(id);
            if pack.contains('.') {
                return None;
            }
            ("quaternius", pack.into())
        }
        (host, [project]) if host.ends_with(".itch.io") => {
            let creator = host.strip_suffix(".itch.io")?;
            if !slug(creator)
                || creator.contains('.')
                || creator == "www"
                || creator.starts_with("xn--")
                || reserved(creator)
            {
                return None;
            }
            ("itch", format!("{creator}/{project}"))
        }
        (
            "models.spriters-resource.com"
            | "sounds.spriters-resource.com"
            | "textures.spriters-resource.com",
            [_, _, "asset", id],
        ) if number(id) => {
            let provider = match host {
                "models.spriters-resource.com" => "models-resource",
                "sounds.spriters-resource.com" => "sounds-resource",
                _ => "textures-resource",
            };
            (provider, (*id).into())
        }
        ("www.models-resource.com" | "models-resource.com", [_, _, "model", id]) if number(id) => {
            ("models-resource", (*id).into())
        }
        ("www.sounds-resource.com" | "sounds-resource.com", [_, _, "sound", id]) if number(id) => {
            ("sounds-resource", (*id).into())
        }
        ("www.textures-resource.com" | "textures-resource.com", [_, _, "texture", id])
            if number(id) =>
        {
            ("textures-resource", (*id).into())
        }
        ("www.freesound.org" | "freesound.org", ["people", _, "sounds", id]) if number(id) => {
            ("freesound", (*id).into())
        }
        ("github.com", [owner, repo]) => ("github", format!("{owner}/{repo}").to_ascii_lowercase()),
        ("github.com", [owner, repo, "releases", "tag", tag]) => (
            "github",
            format!(
                "{}/releases/tag/{tag}",
                format!("{owner}/{repo}").to_ascii_lowercase()
            ),
        ),
        ("huggingface.co", ["datasets", owner, repo]) => {
            ("hugging-face", format!("datasets/{owner}/{repo}"))
        }
        ("huggingface.co", ["datasets", owner, repo, "tree", revision]) if hex(revision, 40) => (
            "hugging-face",
            format!("datasets/{owner}/{repo}/tree/{revision}"),
        ),
        ("assetstore.unity.com", ["packages", category @ .., item]) if !category.is_empty() => {
            let (_, number_id) = item.rsplit_once('-')?;
            if !number(number_id) {
                return None;
            }
            ("unity", number_id.into())
        }
        ("www.nexusmods.com" | "nexusmods.com", [game, "mods", id]) if number(id) => {
            ("nexus", format!("{game}/mods/{id}"))
        }
        _ => return None,
    };
    Some(pair)
}

/// Recognize only public item page shapes. No network access, fallback
/// fetch, query stripping, credential processing or site-derived rights.
pub fn manual_listing(raw: &str) -> Result<ManualListing> {
    const MESSAGE: &str =
        "Use a supported public item page without account data, parameters or fragments";
    let raw = raw.trim();
    if raw.len() > 600 || !raw.is_ascii() || raw.contains(['%', '?', '#', '@', '\\']) {
        return Err(MESSAGE.into());
    }
    let parsed = http::clean_url(raw).map_err(|_| MESSAGE)?;
    if parsed.as_str() != raw {
        return Err(MESSAGE.into());
    }
    let path = parsed.path().strip_prefix('/').ok_or(MESSAGE)?;
    let parts = path
        .strip_suffix('/')
        .unwrap_or(path)
        .split('/')
        .collect::<Vec<_>>();
    let (source, key) = parse(parsed.host_str().ok_or(MESSAGE)?, &parts).ok_or(MESSAGE)?;
    let provider = general()
        .iter()
        .find(|p| p.id == source && p.listing_supported)
        .ok_or(MESSAGE)?
        .clone();
    // Preserve canonical identity across host/slug aliases, and keep the
    // complete item reference independently of any particular local file.
    let id = format!("manual-{source}-{:x}", Sha256::digest(key.as_bytes()));
    Ok(ManualListing {
        provider,
        url: raw.into(),
        id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reviewed_search_addresses_are_local_and_separate_from_listings() {
        let mut supported = 0;
        for row in manual_sources() {
            assert_eq!(manual_search_supported(&row.id), row.search_supported);
            if !row.search_supported {
                assert!(manual_search(&row.id, "forest").is_err());
                continue;
            }
            let query = "forest & lake + 森林";
            let destination = manual_search(&row.id, query).unwrap();
            let url = http::clean_url(&destination).unwrap();
            assert_eq!(
                url.host_str(),
                http::clean_url(&row.url).unwrap().host_str()
            );
            let pairs = url.query_pairs().collect::<Vec<_>>();
            assert_eq!(pairs.last().unwrap().1, query);
            assert!(pairs.len() <= 2);
            assert!(manual_listing(&destination).is_err());
            supported += 1;
        }
        assert_eq!(supported, 10);
        assert_eq!(
            manual_search("itch", "  UI icons  ").unwrap(),
            "https://itch.io/search?facets=c.2&q=UI+icons"
        );
        assert_eq!(
            manual_search("oga", "grass & trees").unwrap(),
            "https://opengameart.org/art-search?keys=grass+%26+trees"
        );
        for entry in private_manual_sources(true) {
            assert!(!entry.search_supported && !manual_search_supported(&entry.id));
            assert!(manual_search(&entry.id, "forest").is_err());
        }
        for invalid in [
            "",
            "  ",
            "...",
            "https://example.test",
            "one\nother",
            "account@example.org",
            "q=hello",
            "a?b",
            &"a".repeat(121),
        ] {
            assert!(manual_search("kenney", invalid).is_err());
        }
        assert!(manual_search("https://kenney.nl", "forest").is_err());
    }
    use std::collections::BTreeSet;

    #[test]
    fn public_references_cover_the_supported_shapes_only() {
        let cases = [
            (
                "blenderkit",
                "https://www.blendkit.com/get-blendkit/1aa07dc4-e625-42de-8444-858512933ae1/",
            ),
            (
                "sketchfab",
                "https://sketchfab.com/3d-models/oak-tree-0123456789abcdef0123456789abcdef",
            ),
            (
                "fab",
                "https://www.fab.com/listings/59fa87ec-50d5-4a3a-a143-01e62f70cf9c",
            ),
            ("kenney", "https://kenney.nl/assets/city-kit-commercial"),
            ("oga", "https://opengameart.org/content/forest-background"),
            (
                "quaternius",
                "https://quaternius.com/packs/universalanimationlibrary.html",
            ),
            ("itch", "https://kaylousberg.itch.io/kaykit-adventurers"),
            (
                "models-resource",
                "https://models.spriters-resource.com/pc/examplegame/asset/123/",
            ),
            (
                "sounds-resource",
                "https://sounds.spriters-resource.com/pc/examplegame/asset/123/",
            ),
            (
                "textures-resource",
                "https://textures.spriters-resource.com/pc/examplegame/asset/123/",
            ),
            (
                "freesound",
                "https://freesound.org/people/klankbeeld/sounds/743326/",
            ),
            ("github", "https://github.com/Kinemiq/free-game-animations"),
            (
                "hugging-face",
                "https://huggingface.co/datasets/codepawl/quaternius-glb",
            ),
            (
                "unity",
                "https://assetstore.unity.com/packages/3d/environments/environmental-asset-pack-170036",
            ),
            (
                "nexus",
                "https://www.nexusmods.com/skyrimspecialedition/mods/86617",
            ),
        ];
        let list = manual_sources();
        assert_eq!(list.len(), 16);
        let mut ids = BTreeSet::new();
        for (provider, url) in cases {
            let parsed = manual_listing(url).expect(provider);
            assert_eq!(parsed.provider.id, provider);
            assert_eq!(parsed.provider.operation, "manual-import");
            assert!(parsed.id.starts_with(&format!("manual-{provider}-")));
            assert_eq!(parsed.url, url);
            assert_eq!(
                manual_listing(url.trim_end_matches('/')).unwrap().id,
                parsed.id
            );
            assert!(ids.insert(parsed.id));
            assert!(!parsed.provider.mature);
            assert!(crate::identify_url(url).is_err());
        }
        assert!(
            list.iter()
                .any(|p| p.id == "mixamo" && !p.listing_supported)
        );
        let original = manual_listing(
            "https://www.blenderkit.com/get-blenderkit/1aa07dc4-e625-42de-8444-858512933ae1/",
        )
        .unwrap();
        assert_eq!(original.id, manual_listing(cases[0].1).unwrap().id);
        assert_ne!(
            manual_listing("https://github.com/Kinemiq/free-game-animations/releases/tag/v1.0.0")
                .unwrap()
                .id,
            manual_listing("https://github.com/Kinemiq/free-game-animations")
                .unwrap()
                .id
        );
    }

    #[test]
    fn private_directory_is_opt_in_and_never_confers_live_capabilities() {
        assert!(private_manual_sources(false).is_empty());
        let before = manual_sources();
        let private = private_manual_sources(true);
        assert_eq!(private.len(), 3);
        for row in private {
            assert!(row.mature && !row.listing_supported);
            assert_eq!(row.operation, "unsupported");
            assert!(before.iter().all(|p| p.id != row.id && !p.mature));
            assert!(crate::source_id(&row.id).is_err());
            assert!(manual_listing(&row.url).is_err());
            assert!(crate::identify_url(&row.url).is_err());
        }
        assert_eq!(before, manual_sources());
        assert!(private_manual_sources(false).is_empty());
    }

    #[test]
    fn no_secrets_or_delivery_addresses_in_manual_provenance() {
        for raw in [
            "http://kenney.nl/assets/game",
            "https://kenney.nl/assets/../assets/game",
            "https://kenney.nl/assets/%2e%2e/assets/game",
            "https://person:private@kenney.nl/assets/game",
            "https://kenney.nl/assets/game?private=1",
            "https://kenney.nl/assets/game#private",
            "https://kenney.nl/assets/demo.zip",
            "https://github.com/settings/private",
            "https://github.com/user/repo/releases/download/latest/file.zip",
            "https://github.com/valid/ghp_example",
            "https://github.com//owner/repo",
            "https://huggingface.co/datasets/account/hf_example",
            "https://github.com.evil.example/owner/repo",
            "https://creator.itch.io/project/download/private",
            "https://test.creator.itch.io/project",
            "https://www.fab.com/listings/1234",
            "https://freesound.org/people/artist/sounds/1234/download/",
            "https://www.mixamo.com/#/?type=Motion",
            "https://sketchfab.com/3d-models/no-uid",
        ] {
            let msg = manual_listing(raw).unwrap_err();
            assert!(!msg.contains(raw));
            assert!(!msg.contains("private"));
        }
    }
}
