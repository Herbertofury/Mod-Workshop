//! Project a listing onto its visible downloaded original without changing any
//! receipt. A local file, other editions, and derivatives stay separate records.
use super::*;
use mw_sdk::ordering::{Card, Field};

#[derive(Default)]
pub struct Listings {
    files: HashMap<String, Vec<Arc<Asset>>>,
    offers: HashMap<String, Arc<RemoteAsset>>,
    grouped: HashMap<String, String>,
}
fn identity(site: &str, id: &str) -> Option<String> {
    (!site.is_empty() && !id.is_empty() && !site.contains(':')).then(|| format!("{site}:{id}"))
}
fn original(file: &Asset) -> Option<String> {
    (!file.source.mature && file.derivative.is_none())
        .then(|| identity(&file.source.site, &file.source.source_id))?
}
fn same_release(file: &Asset, offer: &RemoteAsset) -> bool {
    let version = offer.version.as_deref().unwrap_or_default();
    version.is_empty() || file.source.version.is_empty() || file.source.version == version
}
impl Listings {
    pub fn reload(&mut self, local: &[Item]) {
        self.files.clear();
        for item in local {
            if let Item::Local(a) = item
                && let Some(key) = original(a)
            {
                self.files.entry(key).or_default().push(a.clone());
            }
        }
    }
    pub fn refresh(&mut self, offers: &[Item]) {
        self.offers.clear();
        for item in offers {
            if let Item::Web(a) = item {
                self.offers.insert(item.key(), a.clone());
            }
        }
    }
    pub fn combine(&mut self, rows: &mut Vec<Item>, discover: bool) {
        self.grouped.clear();
        if !discover || self.offers.is_empty() {
            return;
        }
        for i in rows.iter() {
            if let Item::Local(a) = i
                && let Some(key) = original(a)
                && let Some(live) = self.offers.get(&key)
                && same_release(a, live)
            {
                self.grouped.entry(key).or_insert_with(|| a.id.clone());
            }
        }
        rows.retain(|i| !matches!(i,Item::Web(_) if self.grouped.contains_key(&i.key())));
    }
    pub fn offer(&self, file: &Asset) -> Option<&Arc<RemoteAsset>> {
        self.offers.get(&original(file)?)
    }
    pub fn file(&self, offer: &RemoteAsset, variant: Option<&str>) -> Option<&Arc<Asset>> {
        self.files
            .get(&identity(&offer.source, &offer.id)?)?
            .iter()
            .find(|a| same_release(a, offer) && variant.is_none_or(|v| a.source.variant == v))
    }
    pub fn focus<'a>(&'a self, key: &'a str) -> &'a str {
        self.grouped.get(key).map(String::as_str).unwrap_or(key)
    }
    pub fn listing_key(&self, item: &Item) -> Option<String> {
        match item {
            Item::Local(a) => original(a),
            Item::Web(_) => Some(item.key()),
        }
    }
    pub fn card<'a>(&'a self, item: &'a Item, field: Field) -> Card<'a> {
        if let Item::Local(a) = item
            && matches!(
                field,
                Field::Downloads
                    | Field::Rating
                    | Field::Votes
                    | Field::Views
                    | Field::Likes
                    | Field::Updated
                    | Field::Variants
                    | Field::Rank
            )
            && let Some(offer) = self.offer(a)
        {
            let candidate = Card::Listing(offer);
            if field == Field::Rank || !candidate.key(field, false, None).missing() {
                return candidate;
            }
        }
        item.metric()
    }
}
#[cfg(test)]
mod tests {
    use super::{Arc, Asset, Field, Item, Listings, RemoteAsset};
    fn file(name: &str, id: &str, version: &str) -> Item {
        let source = mw_sdk::library::Source {
            site: "test".into(),
            source_id: "1".into(),
            variant: name.into(),
            version: version.into(),
            ..Default::default()
        };
        Item::Local(Arc::new(Asset {
            schema: 1,
            id: id.to_owned(),
            name: name.into(),
            category: "Image".into(),
            format: "jpg".into(),
            sha256: String::new(),
            path: String::new(),
            notes: String::new(),
            bytes: 5,
            imported_at: 0,
            favorite: false,
            linked: false,
            rating: 3,
            tags: vec![],
            collections: vec![],
            projects: vec![],
            source,
            technical: Default::default(),
            revision: 0,
            fields: Default::default(),
            link_id: String::new(),
            derivative: None,
            dependencies: vec![],
        }))
    }
    #[test]
    fn one_site_record_preserves_editions_across_filters() {
        let a = file("1k", "a", "v1");
        let b = file("2k", "b", "v1");
        let new = file("4k", "c", "v2");
        let web = Arc::new(RemoteAsset {
            source: "test".into(),
            id: "1".into(),
            version: Some("v1".into()),
            metadata: serde_json::json!({"download_count":123}),
            ..Default::default()
        });
        let offer = Item::Web(web.clone());
        let other = Item::Web(Arc::new(RemoteAsset {
            source: "other".into(),
            ..web.as_ref().clone()
        }));
        let mut links = Listings::default();
        links.reload(&[a.clone(), b.clone(), new.clone()]);
        links.refresh(&[offer.clone(), other.clone()]);
        let mut rows = vec![a.clone(), b.clone(), other.clone(), offer.clone()];
        links.combine(&mut rows, true);
        assert_eq!(
            rows.iter().map(Item::key).collect::<Vec<_>>(),
            ["a", "b", "other:1"]
        );
        assert_eq!(links.focus("test:1"), "a");
        assert_eq!(links.file(&web, Some("2k")).unwrap().id, "b");
        assert!(links.file(&web, Some("4k")).is_none());
        assert!(
            !links
                .card(&a, Field::Downloads)
                .key(Field::Downloads, true, None)
                .missing()
        );
        assert_eq!(
            links
                .card(&a, Field::Mine)
                .annotation(Field::Mine, None)
                .as_deref(),
            Some("3/5")
        );
        let mut rows = vec![new, offer.clone()];
        links.combine(&mut rows, true);
        assert_eq!(rows.len(), 2);
        let mut rows = vec![b, offer];
        links.combine(&mut rows, false);
        assert_eq!(rows.len(), 2);
    }
}
