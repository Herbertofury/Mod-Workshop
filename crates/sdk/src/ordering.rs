//! Shared gallery and agent comparison rules. Unreported values sort last in
//! both directions. Numeric evidence and a source's own ordinal remain distinct.
use crate::{Asset, Result, online::RemoteAsset};
use serde_json::Value;
use std::cmp::Ordering;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Field {
    #[default]
    Relevance,
    Name,
    Source,
    Size,
    Rank,
    Rating,
    Downloads,
    Published,
    Updated,
    Added,
    Quality,
    Resolution,
    Triangles,
    Creator,
    Format,
    Category,
    License,
    Likes,
    Views,
    Duration,
    Mine,
    Favorite,
    Animations,
    Projects,
    Local,
    SampleRate,
    Vertices,
    Votes,
    Variants,
    Bones,
    Meshes,
    Materials,
    Textures,
    Bitrate,
    Bpm,
    Channels,
}
pub const FIELDS: [Field; 36] = [
    Field::Relevance,
    Field::Name,
    Field::Source,
    Field::Size,
    Field::Rank,
    Field::Rating,
    Field::Downloads,
    Field::Published,
    Field::Updated,
    Field::Added,
    Field::Quality,
    Field::Resolution,
    Field::Triangles,
    Field::Creator,
    Field::Format,
    Field::Category,
    Field::License,
    Field::Likes,
    Field::Views,
    Field::Duration,
    Field::Mine,
    Field::Favorite,
    Field::Animations,
    Field::Projects,
    Field::Local,
    Field::SampleRate,
    Field::Vertices,
    Field::Votes,
    Field::Variants,
    Field::Bones,
    Field::Meshes,
    Field::Materials,
    Field::Textures,
    Field::Bitrate,
    Field::Bpm,
    Field::Channels,
];
impl Field {
    pub fn at(index: usize) -> Self {
        FIELDS.get(index).copied().unwrap_or_default()
    }
    pub fn info(self) -> (&'static str, &'static str, bool) {
        match self {
            Self::Relevance => ("relevance", "Relevance", false),
            Self::Name => ("name", "Name", false),
            Self::Source => ("source", "Source", false),
            Self::Size => ("size", "File size", true),
            Self::Rank => ("rank", "Source rank", false),
            Self::Rating => ("rating", "User rating", true),
            Self::Downloads => ("downloads", "Downloads", true),
            Self::Published => ("published", "Publish date", true),
            Self::Updated => ("updated", "Last update", true),
            Self::Added => ("added", "Date added", true),
            Self::Quality => ("quality", "Quality", true),
            Self::Resolution => ("resolution", "Resolution", true),
            Self::Triangles => ("triangles", "Triangle count", true),
            Self::Creator => ("creator", "Creator", false),
            Self::Format => ("format", "Format", false),
            Self::Category => ("category", "Asset type", false),
            Self::License => ("license", "License", false),
            Self::Likes => ("likes", "Likes", true),
            Self::Views => ("views", "Views", true),
            Self::Duration => ("duration", "Duration", true),
            Self::Mine => ("my-rating", "My rating", true),
            Self::Favorite => ("favorite", "Favorites first", true),
            Self::Animations => ("animations", "Animation count", true),
            Self::Projects => ("projects", "Project uses", true),
            Self::Local => ("local", "Local first", true),
            Self::SampleRate => ("sample-rate", "Sample rate", true),
            Self::Vertices => ("vertices", "Vertex count", true),
            Self::Votes => ("votes", "Rating count", true),
            Self::Variants => ("variants", "File variants", true),
            Self::Bones => ("bones", "Bones", true),
            Self::Meshes => ("meshes", "Meshes", true),
            Self::Materials => ("materials", "Materials", true),
            Self::Textures => ("textures", "Textures", true),
            Self::Bitrate => ("bitrate", "Bit rate", true),
            Self::Bpm => ("bpm", "Tempo", true),
            Self::Channels => ("channels", "Audio channels", true),
        }
    }
    pub fn parse(text: &str) -> Result<Field> {
        FIELDS
            .into_iter()
            .find(|s| s.info().0 == text)
            .ok_or_else(|| format!("Sort by one of {}", FIELDS.map(|f| f.info().0).join(", ")))
    }
    pub fn label(self) -> &'static str {
        self.info().1
    }
    pub fn desc(self) -> bool {
        self.info().2
    }
}
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Metric {
    Text(String),
    Number(u64),
}
#[derive(Debug, PartialEq, Eq)]
pub struct Key(Option<Metric>, bool);
impl Key {
    pub fn missing(&self) -> bool {
        self.0.is_none()
    }
}
impl Ord for Key {
    fn cmp(&self, b: &Self) -> Ordering {
        if self.1 != b.1 {
            return self.1.cmp(&b.1);
        }
        match (&self.0, &b.0) {
            (Some(x), Some(y)) if self.1 => y.cmp(x),
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            _ => Ordering::Equal,
        }
    }
}
impl PartialOrd for Key {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> {
        Some(self.cmp(b))
    }
}

#[derive(Copy, Clone)]
pub enum Card<'a> {
    File(&'a Asset),
    Listing(&'a RemoteAsset),
}
fn timestamp(raw: &str) -> Option<u64> {
    use time::{Date, Month, OffsetDateTime, format_description::well_known::Rfc3339};
    if let Ok(n) = raw.parse::<u64>() {
        return Some(if n > 100_000_000_000 { n / 1000 } else { n });
    }
    if let Ok(t) = OffsetDateTime::parse(raw, &Rfc3339) {
        return t.unix_timestamp().try_into().ok();
    }
    let day = raw.get(..10)?;
    if day.as_bytes()[4] != b'-' || day.as_bytes()[7] != b'-' {
        return None;
    }
    Date::from_calendar_date(
        day.get(..4)?.parse().ok()?,
        Month::try_from(day.get(5..7)?.parse::<u8>().ok()?).ok()?,
        day.get(8..)?.parse().ok()?,
    )
    .ok()?
    .midnight()
    .assume_utc()
    .unix_timestamp()
    .try_into()
    .ok()
}
fn num(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}
fn decimal(v: &Value) -> Option<u64> {
    let f = v.as_f64().or_else(|| v.as_str()?.parse().ok())?;
    (f.is_finite() && f >= 0.).then(|| (f * 1000.).round() as u64)
}
fn text(v: &str) -> Option<Metric> {
    let v = v.trim();
    (!v.is_empty() && !v.eq_ignore_ascii_case("unknown")).then(|| Metric::Text(v.to_lowercase()))
}
fn natural_name(v: &str) -> Option<Metric> {
    let Metric::Text(lower) = text(v)? else {
        return None;
    };
    if !lower.bytes().any(|c| c.is_ascii_digit()) {
        return Some(Metric::Text(lower));
    }
    let mut key = String::with_capacity(lower.len() + 10);
    let mut rest = lower.as_str();
    while let Some(n) = rest.find(|c: char| c.is_ascii_digit()) {
        key.push_str(&rest[..n]);
        rest = &rest[n..];
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let number = rest[..digits].trim_start_matches('0');
        // A length prefix sorts numeric runs without integer overflow.
        key.push_str(&format!("0{:0>10}{number}", number.len()));
        rest = &rest[digits..];
    }
    key.push_str(rest);
    Some(Metric::Text(key))
}
fn rating(meta: &Value) -> Option<u64> {
    if num(&meta["rating_count"]).or_else(|| num(&meta["num_ratings"])) == Some(0) {
        return None;
    }
    let value = ["user_rating", "average_rating", "rating", "ratingAvg"]
        .into_iter()
        .find_map(|k| decimal(&meta[k]))?;
    let (min, max) = match (decimal(&meta["rating_min"]), decimal(&meta["rating_max"])) {
        (None, None) if meta["rating_max"].is_null() => (0, 5000),
        (a, Some(b)) => (a.unwrap_or(0), b),
        _ => return None,
    };
    if min >= max || !(min..=max).contains(&value) {
        return None;
    }
    Some((((value - min) as u128 * 5000 + (max - min) as u128 / 2) / (max - min) as u128) as u64)
}
/// Short, locale-neutral formatting for crowded numeric columns.
pub fn grouped(n: u64) -> String {
    let raw = n.to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    for (i, b) in raw.bytes().enumerate() {
        if i != 0 && (raw.len() - i).is_multiple_of(3) {
            out.push(',')
        }
        out.push(b as char);
    }
    out
}
fn dimension(fragment: &str) -> Option<u64> {
    fragment
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|s| s.strip_suffix(['k', 'K'])?.parse::<u64>().ok())
        .filter(|x| *x > 0 && *x <= 64)
        .max()
        .map(|k| k * 1024)
}
fn number(v: Option<u64>) -> Option<Metric> {
    v.map(Metric::Number)
}
impl Card<'_> {
    pub fn key(self, field: Field, desc: bool, rank: Option<u64>) -> Key {
        use Field::*;
        let (item, offer) = match self {
            Self::File(a) => (Some(a), None),
            Self::Listing(a) => (None, Some(a)),
        };
        let (name, site, creator, category, license, published, meta) = match self {
            Self::File(a) => (
                a.name.as_str(),
                a.source.site.as_str(),
                a.source.creator.as_str(),
                a.category.as_str(),
                a.source.license.as_str(),
                a.source.published.as_str(),
                &a.source.extra["metadata"],
            ),
            Self::Listing(a) => (
                a.name.as_str(),
                a.source.as_str(),
                a.creator.as_str(),
                a.kind.as_str(),
                a.license.as_str(),
                a.published.as_deref().unwrap_or_default(),
                &a.metadata,
            ),
        };
        let tech = item.map(|i| &i.technical).unwrap_or(&Value::Null);
        let count = |key: &str| {
            num(&tech[key])
                .or_else(|| num(&meta["stats"][key]))
                .or_else(|| num(&meta[key]))
        };
        let resolution = || {
            let pixels = num(&tech["width"]).max(num(&tech["height"]));
            if item.is_some() {
                return pixels.or_else(|| dimension(&item?.source.variant));
            }
            let declared = meta["max_resolution"]
                .as_array()
                .and_then(|list| list.iter().filter_map(num).max())
                .or_else(|| num(&meta["max_resolution"]));
            declared.or_else(|| {
                offer?
                    .variants
                    .iter()
                    .filter_map(|v| dimension(&v.id))
                    .max()
            })
        };
        let v = match field {
            Relevance => None,
            Name => natural_name(name),
            Source => text(site),
            Creator => text(creator),
            Category => text(category),
            License => text(license),
            Format => text(
                item.map(|a| a.format.as_str())
                    .or_else(|| offer?.variants.first().map(|v| v.format.as_str()))
                    .unwrap_or_default(),
            ),
            Size => number(
                item.map(|a| a.bytes)
                    .or_else(|| offer?.variants.first()?.total_bytes())
                    .or_else(|| num(&meta["stats"]["fileSize"])),
            ),
            Rank => number(num(&meta["rank"]).filter(|n| *n > 0).or(rank)),
            Rating => number(rating(meta)),
            Downloads => number(num(&meta["download_count"]).or_else(|| num(&meta["downloads"]))),
            Published => number(timestamp(published).or_else(|| num(&meta["date_published"]))),
            Updated => number(item.and_then(|a| timestamp(&a.source.updated)).or_else(|| {
                ["updatedAt", "modified", "updated_at", "updated"]
                    .into_iter()
                    .find_map(|key| timestamp(meta[key].as_str()?))
            })),
            Added => number(item.map(|i| i.imported_at)),
            // Asset quality is an edition or image detail measurement only.
            // Never substitute popularity, byte size or personal taste.
            Quality => number(resolution().map(|px| px.saturating_mul(8)).or_else(|| {
                let ids: Vec<_> = match self {
                    Self::File(a) => vec![a.source.variant.as_str()],
                    Self::Listing(a) => a.variants.iter().map(|v| v.id.as_str()).collect(),
                };
                ids.into_iter()
                    .filter_map(|id| {
                        let k = id.to_ascii_lowercase();
                        if k.starts_with("hq-") || k == "original" {
                            Some(3)
                        } else if k.starts_with("mq-") {
                            Some(2)
                        } else if k.starts_with("lq-") {
                            Some(1)
                        } else {
                            None
                        }
                    })
                    .max()
            })),
            Resolution => number(resolution()),
            Triangles => number(count("triangles")),
            Vertices => number(count("vertices")),
            Votes => number(num(&meta["rating_count"]).or_else(|| num(&meta["num_ratings"]))),
            Variants => number(
                offer
                    .filter(|a| !a.variants.is_empty())
                    .map(|a| a.variants.len() as u64),
            ),
            Bones => number(count("bones")),
            Meshes => number(count("meshes")),
            Materials => number(count("materials")),
            Textures => number(count("textures")),
            Bitrate => number(count("bitrate").filter(|r| *r > 0)),
            Bpm => number(count("bpm").filter(|r| *r > 0)),
            Channels => number(count("channels").filter(|r| *r > 0)),
            Animations => number(count("animations").or_else(|| {
                meta["stats"]["animations"]
                    .as_array()
                    .map(|a| a.len() as u64)
            })),
            SampleRate => number(count("sample_rate").or_else(|| num(&meta["sampleRate"]))),
            Duration => number(
                count("duration_ms")
                    .or_else(|| decimal(&tech["duration_seconds"]))
                    .or_else(|| decimal(&meta["durationSeconds"]))
                    .or_else(|| decimal(&meta["duration_seconds"])),
            ),
            Views => number(count("views").or_else(|| num(&meta["view_count"]))),
            Likes => number(count("likes").or_else(|| num(&meta["like_count"]))),
            Mine => number(item.filter(|a| a.rating != 0).map(|a| a.rating as u64)),
            Favorite => number(item.map(|a| a.favorite as u64)),
            Projects => number(item.map(|a| a.projects.len() as u64)),
            Local => number(Some(item.is_some() as u64)),
        };
        Key(v, desc)
    }
    pub fn annotation(self, field: Field, rank: Option<u64>) -> Option<String> {
        let Metric::Number(n) = self.key(field, false, rank).0? else {
            return None;
        };
        Some(match field {
            Field::Downloads => format!("{} downloads", grouped(n)),
            Field::Votes => format!("{} votes", grouped(n)),
            Field::Variants => format!("{} files", grouped(n)),
            Field::Bones => format!("{} bones", grouped(n)),
            Field::Meshes => format!("{} meshes", grouped(n)),
            Field::Materials => format!("{} materials", grouped(n)),
            Field::Textures => format!("{} textures", grouped(n)),
            Field::Bitrate => format!("{} bit/s", grouped(n)),
            Field::Bpm => format!("{} BPM", grouped(n)),
            Field::Channels => format!("{} ch", grouped(n)),
            Field::Projects => format!("{} uses", grouped(n)),
            Field::Rating => format!("{:.2} rating", n as f64 / 1000.),
            Field::Mine => format!("{n}/5"),
            Field::Resolution => format!("{n} px"),
            Field::Quality if n >= 8 => format!("{} px", n / 8),
            Field::Quality => ["", "LQ", "MQ", "HQ"].get(n as usize)?.to_string(),
            Field::Rank => format!("#{n}"),
            Field::Triangles => format!("{n} tris"),
            Field::Vertices => format!("{n} verts"),
            Field::Views => format!("{n} views"),
            Field::Likes => format!("{n} likes"),
            Field::Animations => format!("{n} clips"),
            Field::SampleRate => format!("{n} Hz"),
            Field::Duration => format!("{:.1} s", n as f64 / 1000.),
            Field::Size if n < 1024 => format!("{n} B"),
            Field::Size if n < 1048576 => format!("{:.1} KiB", n as f64 / 1024.),
            Field::Size if n >= 1073741824 => format!("{:.1} GiB", n as f64 / 1073741824.),
            Field::Size => format!("{:.1} MiB", n as f64 / 1048576.),
            Field::Added | Field::Published | Field::Updated => {
                time::OffsetDateTime::from_unix_timestamp(n.try_into().ok()?)
                    .ok()?
                    .date()
                    .to_string()
            }
            _ => return None,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn compare_counts_ratings_and_natural_names() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(9282342), "9,282,342");
        assert_eq!(
            rating(&json!({"rating":9.5,"rating_max":10,"rating_count":20})),
            Some(4750)
        );
        for data in [
            json!({"rating":3,"rating_count":0}),
            json!({"rating":8}),
            json!({"rating":1,"rating_max":0}),
        ] {
            assert!(rating(&data).is_none())
        }
        assert!(natural_name("Ice 4 A") < natural_name("ice 11"));
        assert!(natural_name("Rock 9 sheet 2") < natural_name("Rock 9 sheet 10"));
        let a = RemoteAsset {
            metadata: json!({"duration_ms":4300,"rating_count":91,"bpm":128}),
            ..Default::default()
        };
        let card = Card::Listing(&a);
        assert_eq!(
            card.annotation(Field::Duration, None).as_deref(),
            Some("4.3 s")
        );
        assert_eq!(
            card.annotation(Field::Votes, None).as_deref(),
            Some("91 votes")
        );
        assert_eq!(
            card.annotation(Field::Bpm, None).as_deref(),
            Some("128 BPM")
        );
        for (i, f) in FIELDS.iter().enumerate() {
            assert_eq!(i, *f as usize);
            assert_eq!(Field::parse(f.info().0), Ok(*f))
        }
    }
    #[test]
    fn reported_values_before_missing_both_directions() {
        let a = RemoteAsset {
            metadata: json!({"download_count":0,"rating":4.75,"max_resolution":[2048,1024]}),
            ..Default::default()
        };
        let b = RemoteAsset {
            metadata: json!({"downloads":928,"rating":4.5,"max_resolution":[4096,4096]}),
            ..Default::default()
        };
        let empty = RemoteAsset::default();
        let (a, b, e) = (Card::Listing(&a), Card::Listing(&b), Card::Listing(&empty));
        for desc in [true, false] {
            assert!(a.key(Field::Downloads, desc, None) < e.key(Field::Downloads, desc, None));
            assert!(b.key(Field::Rating, desc, None) < e.key(Field::Rating, desc, None));
            assert_eq!(
                b.key(Field::Downloads, desc, None) < a.key(Field::Downloads, desc, None),
                desc
            );
            assert_eq!(
                b.key(Field::Quality, desc, None) < a.key(Field::Quality, desc, None),
                desc
            );
            assert_eq!(
                a.key(Field::Rating, desc, None) < b.key(Field::Rating, desc, None),
                desc
            );
        }
        assert_eq!(a.annotation(Field::Rating, None).unwrap(), "4.75 rating");
        assert_eq!(b.annotation(Field::Quality, None).unwrap(), "4096 px");
        assert_eq!(timestamp("2025-01-01"), timestamp("1735689600"));
        assert_eq!(
            timestamp("2024-12-31T19:00:00-05:00"),
            timestamp("1735689600000")
        );
        assert_eq!(timestamp("2025-02-31"), None);
        assert_eq!(dimension("hq-8K-jpg"), Some(8192));
    }
}
