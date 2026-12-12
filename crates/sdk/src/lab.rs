//! First-party account entry points. Sign-in is a direct user action in the
//! selected browser. No passwords, session import or token-returning API.
use crate::{
    Result, Source, config,
    library::{Asset, Library},
    msg, save_json,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Site {
    pub id: &'static str,
    pub name: &'static str,
    pub domain: &'static str,
}
pub const SITES: [Site; 3] = [
    Site {
        id: "open3dlab",
        name: "Open3DLab",
        domain: "open3dlab.com",
    },
    Site {
        id: "smutbase",
        name: "SmutBase",
        domain: "smutba.se",
    },
    Site {
        id: "sfmlab",
        name: "SFMLab",
        domain: "sfmlab.com",
    },
];
impl Site {
    pub fn login(self) -> String {
        format!("https://{}/accounts/login/", self.domain)
    }
    pub fn home(self) -> String {
        format!("https://{}/", self.domain)
    }
    pub fn from_id(key: &str) -> Result<Self> {
        SITES
            .iter()
            .find(|s| s.id == key)
            .copied()
            .ok_or_else(|| "Select a supported network site".to_string())
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub enabled: BTreeSet<String>,
}
impl Preferences {
    pub fn load() -> Result<Self> {
        match std::fs::read(config().join("private-sources.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|_| "Unreadable private source settings".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err("Cannot open private source settings".into()),
        }
    }
    pub fn set(&mut self, site: Site, enabled: bool) -> Result<()> {
        let mut state = Self::load()?;
        if enabled {
            state.enabled.insert(site.id.to_string());
        } else {
            state.enabled.remove(site.id);
        }
        save_json(&config().join("private-sources.json"), &state).map_err(msg)?;
        *self = state;
        Ok(())
    }
    pub fn allows(&self, site: Site) -> bool {
        self.enabled.contains(site.id)
    }
}
/// Accept only a manually supplied public project permalink, with no query or fragment.
pub fn identify(raw: &str) -> Result<(Site, String, String)> {
    let fail = "Use a public project permalink without query parameters or private delivery keys";
    if raw.len() > 480
        || !raw.is_ascii()
        || raw.contains(['%', '?', '#', '@', '\\'])
        || raw.contains("..")
        || raw.trim() != raw
    {
        return Err(fail.into());
    }
    let parsed = url::Url::parse(raw).map_err(|_| fail)?;
    let s = SITES
        .iter()
        .find(|s| parsed.host_str() == Some(s.domain))
        .copied()
        .ok_or(fail)?;
    if !raw.starts_with(&s.home()) || parsed.scheme() != "https" || parsed.port().is_some() {
        return Err(fail.into());
    }
    let parts = parsed
        .path()
        .trim_matches('/')
        .split('/')
        .collect::<Vec<_>>();
    let ["project", id] = parts.as_slice() else {
        return Err(fail.into());
    };
    let classic = !id.is_empty() && id.len() <= 16 && id.bytes().all(|b| b.is_ascii_digit());
    let guid = id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    if !classic && !guid {
        return Err(fail.into());
    }
    let id = id.to_ascii_lowercase();
    Ok((s, format!("{}project/{id}/", s.home()), id))
}
pub fn intake(
    root: &Path,
    file: &Path,
    listing: &str,
    meta: crate::provenance::Provenance,
    link: bool,
) -> Result<Asset> {
    let (site, url, source_id) = identify(listing)?;
    if !Preferences::load()?.allows(site) {
        return Err("Enable this site in Private sources before importing".into());
    }
    if meta.listing.is_some() {
        return Err("Supply one project permalink".into());
    }
    let source = Source {
        site: site.id.into(),
        source_id,
        url,
        mature: true,
        evidence: "user".into(),
        ..meta.source()?
    };
    let lib = Library::open(root).map_err(msg)?.with_mature(true);
    if link {
        lib.link(file, source)
    } else {
        lib.import(file, source)
    }
    .map_err(msg)
}
pub fn private_search(
    root: &Path,
    scope: &Preferences,
    site: Option<Site>,
    query: &str,
) -> Result<Vec<Asset>> {
    if scope.enabled.is_empty() || site.is_some_and(|s| !scope.allows(s)) {
        return Err("This source is off in Private sources".into());
    }
    let lib = Library::open(root).map_err(msg)?.with_mature(true);
    Ok(lib
        .search_page(query, 0, 100, |a| {
            a.source.mature
                && SITES.iter().any(|s| {
                    s.id == a.source.site && scope.allows(*s) && site.is_none_or(|f| f == *s)
                })
        })
        .map_err(msg)?
        .0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_scope_filters_every_site_and_keeps_public_view_empty() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("library");
        let file = t.path().join("sample.obj");
        std::fs::write(&file, b"v 0 0 0\n").unwrap();
        let lib = Library::open(&root).unwrap();
        let private = lib.clone().with_mature(true);
        for site in SITES {
            let (s, url, id) = identify(&format!("{}project/123/", site.home())).unwrap();
            assert_eq!(s, site);
            let asset = private
                .import(
                    &file,
                    Source {
                        site: s.id.into(),
                        source_id: id,
                        url,
                        mature: true,
                        evidence: "user".into(),
                        ..Default::default()
                    },
                )
                .unwrap();
            assert!(lib.get(&asset.id).is_err());
            assert!(private.plan_export(&[asset.id], "public").is_err());
        }
        assert_eq!(lib.list().unwrap().len(), 0);
        assert_eq!(private.list().unwrap().len(), 3);
        assert!(private_search(&root, &Preferences::default(), None, "").is_err());
        let p = Preferences {
            enabled: BTreeSet::from(["sfmlab".into()]),
        };
        assert_eq!(private_search(&root, &p, None, "").unwrap().len(), 1);
        assert!(private_search(&root, &p, Some(SITES[0]), "").is_err());
        for raw in [
            "http://open3dlab.com/project/12/",
            "https://sfmlab.com/accounts/login/",
            "https://sfmlab.com/project/1/?k=test",
            "https://sfmlab.com.example.org/project/1/",
            "https://smutba.se/project/x/",
            "https://smutba.se/project/1/download/",
        ] {
            assert!(identify(raw).is_err())
        }
    }
}
