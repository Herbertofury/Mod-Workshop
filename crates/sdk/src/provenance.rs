//! Optional public provenance on a file already obtained by the user.
//! This never fetches a page or grants rights on the strength of a URL.
use crate::{Result, Source, online};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Default, Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Provenance {
    pub listing: Option<String>,
    pub title: Option<String>,
    pub creator: Option<String>,
    pub license: Option<String>,
    pub version: Option<String>,
    pub game: Option<String>,
    pub franchise: Option<String>,
}

fn checked(field: Option<String>) -> Result<String> {
    let value = field.unwrap_or_default().trim().to_string();
    if value.len() > 512 || value.chars().any(char::is_control) || value.contains("://") {
        return Err("Use plain text for labels and a public item URL in the listing field".into());
    }
    Ok(value)
}

impl Provenance {
    pub fn source(self) -> Result<Source> {
        let mut source = Source {
            title: checked(self.title)?,
            creator: checked(self.creator)?,
            version: checked(self.version)?,
            game: checked(self.game)?,
            franchise: checked(self.franchise)?,
            ..Default::default()
        };
        let license = checked(self.license)?;
        // A typed label alone must never authorize redistribution, including CC0.
        if !license.is_empty() {
            source.license = format!("Unverified · {license}");
        }
        if let Some(url) = self.listing {
            let listing = online::manual_listing(&url)?;
            source.site = listing.provider.id;
            source.url = listing.url;
            source.source_id = listing.id;
            source.extra = json!({"provider":listing.provider.name, "origin":"manual", "license_label":license});
        }
        if source != Source::default() {
            source.evidence = "user".into();
        }
        Ok(source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn listing_grants_no_rights() {
        let src = Provenance {
            listing: Some("https://opengameart.org/content/forest-background".into()),
            creator: Some("Workshop Test".into()),
            license: Some("CC0-1.0".into()),
            ..Default::default()
        }
        .source()
        .unwrap();
        assert_eq!(src.site, "oga");
        assert_eq!(src.evidence, "user");
        assert_eq!(src.rights.redistribution, None);
        assert_ne!(src.license, "CC0-1.0");
        assert!(src.source_id.starts_with("manual-"));
        assert_eq!(Provenance::default().source().unwrap(), Source::default());
        assert!(
            Provenance {
                listing: Some("https://example.org/private?key=no".into()),
                ..Default::default()
            }
            .source()
            .is_err()
        );
    }
}
