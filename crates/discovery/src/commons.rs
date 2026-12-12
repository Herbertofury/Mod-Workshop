//! A narrow Wikimedia Commons collection. Resolve the exact file pages and
//! corroborate original authorship, dedication and licensing via structured
//! statements before offering any recording. Never display upstream HTML.
use crate::{
    RemoteAsset, Result, Source, Variant,
    adapters::{initial, require, require_positive},
    audio, catalog, http,
};
use reqwest::Url;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SOURCE: Source = Source::Commons;
const API: &str = "https://commons.wikimedia.org/w/api.php";
const MEDIA: &str = "https://upload.wikimedia.org/wikipedia/commons/";
const LICENSE: &str = "https://creativecommons.org/publicdomain/zero/1.0/";
const PROPERTIES: [(&str, &str); 3] = [
    ("P275", "Q6938433"),   // CC0
    ("P6216", "Q88088423"), // dedicated to the public domain by the rights holder
    ("P7482", "Q66458942"), // original work by the uploader
];

struct Recording {
    id: &'static str,
    name: &'static str,
    tags: &'static str,
    creator: &'static str,
    uploader: &'static str,
    artist_digest: &'static str,
    path: &'static str,
    bytes: u64,
    channels: u8,
    rate: u32,
    frames: u32,
    sha1: &'static str,
    sha256: &'static str,
    bars: &'static str,
}

impl Recording {
    fn filename(&self) -> String {
        self.path
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .replace("%2C", ",")
    }
    fn page(&self) -> String {
        format!(
            "https://commons.wikimedia.org/wiki/File:{}",
            self.filename()
        )
    }
    fn url(&self) -> String {
        format!("{MEDIA}{}", self.path)
    }
    fn entity(&self) -> String {
        format!("M{}", self.id)
    }
}

pub(super) fn index(structured: bool) -> Result<Url> {
    let mut url = http::clean_url(API)?;
    let mut pairs = url.query_pairs_mut();
    pairs
        .append_pair("format", "json")
        .append_pair("formatversion", "2")
        .append_pair("action", if structured { "wbgetentities" } else { "query" })
        .append_pair("maxlag", "5");
    if structured {
        let ids = FILES
            .iter()
            .map(Recording::entity)
            .collect::<Vec<_>>()
            .join("|");
        pairs
            .append_pair("ids", &ids)
            .append_pair("props", "claims");
    } else {
        let ids = FILES.iter().map(|r| r.id).collect::<Vec<_>>().join("|");
        pairs
            .append_pair("pageids", &ids)
            .append_pair("prop", "imageinfo")
            .append_pair("iiprop", "url|mime|sha1|size|user|timestamp|extmetadata")
            .append_pair(
                "iiextmetadatafilter",
                "Artist|LicenseShortName|LicenseUrl|AttributionRequired|Attribution|Credit",
            );
    }
    drop(pairs);
    Ok(url)
}

pub(super) fn identify(url: &Url) -> Result<&'static str> {
    FILES
        .iter()
        .find(|r| r.page() == url.as_str())
        .map(|r| r.id)
        .ok_or_else(|| "Expected a reviewed Commons audio file page".into())
}

pub(super) fn valid_url(url: &Url) -> bool {
    url.as_str()
        .strip_prefix(MEDIA)
        .is_some_and(|p| FILES.iter().any(|r| r.path == p))
}

pub(super) fn waveform(asset: &RemoteAsset) -> Result<Vec<u8>> {
    let file = FILES
        .iter()
        .find(|f| f.id == asset.id)
        .ok_or("Unknown recording")?;
    if asset.source != SOURCE.id()
        || asset.url != file.page()
        || asset.version.as_deref() != Some(file.sha1)
        || asset.preview_url.as_deref() != Some(file.url().as_str())
        || asset.metadata["sha256"] != file.sha256
    {
        return Err("Refresh the Commons recording".into());
    }
    audio::render_envelope(file.bars)
}

fn clear_rights(entity: &Value, id: &str) -> bool {
    entity["id"] == id
        && entity["type"] == "mediainfo"
        && PROPERTIES.iter().all(|&(property, qid)| {
            let Some([statement]) = entity["statements"][property].as_array().map(Vec::as_slice)
            else {
                return false;
            };
            let snak = &statement["mainsnak"];
            statement["type"] == "statement"
                && matches!(statement["rank"].as_str(), Some("normal" | "preferred"))
                && statement["qualifiers"].is_null()
                && snak["property"] == property
                && snak["snaktype"] == "value"
                && snak["datavalue"]["type"] == "wikibase-entityid"
                && snak["datavalue"]["value"]["id"] == qid
        })
}

fn recording(file: &Recording, row: &Value, entity: &Value) -> Result<RemoteAsset> {
    let Some([info]) = row["imageinfo"].as_array().map(Vec::as_slice) else {
        return Err("Expected one current recording".into());
    };
    let duration = f64::from(file.frames) / f64::from(file.rate);
    let url = file.url();
    let current = require(info, "url")?;
    // Compare the complete file identity. No query from a response is ever
    // forwarded to the media host, included in a receipt or used as a URL.
    if row["ns"] != 6
        || row["imagerepository"] != "local"
        || row["title"] != format!("File:{}", file.filename().replace('_', " "))
        || info["mime"] != "application/ogg"
        || info["sha1"] != file.sha1
        || require_positive(info, "size")? != file.bytes
        || info["descriptionurl"] != file.page()
        || current
            .strip_suffix(
                "?utm_source=commons.wikimedia.org&utm_campaign=imageinfo&utm_content=original",
            )
            .unwrap_or(current)
            != url
        || info["duration"]
            .as_f64()
            .is_none_or(|v| (v - duration).abs() > 0.05)
    {
        return Err("Commons recording changed. Review its identity and measurements".into());
    }
    let metadata = &info["extmetadata"];
    let artist = require(&metadata["Artist"], "value")?;
    if info["user"] != file.uploader
        || format!("{:x}", Sha256::digest(artist.as_bytes())) != file.artist_digest
        || metadata["Credit"]["value"] != r#"<span class="int-own-work" lang="en">Own work</span>"#
        || metadata["LicenseShortName"]["value"] != "CC0"
        || metadata["LicenseUrl"]["value"]
            != "http://creativecommons.org/publicdomain/zero/1.0/deed.en"
        || metadata["AttributionRequired"]["value"] != "false"
        || !metadata["Attribution"].is_null()
        || !clear_rights(entity, &file.entity())
    {
        return Err("Commons artist, original work or CC0 dedication needs review".into());
    }
    let mut item = initial(SOURCE, file.id, file.name, "Sound Effect", LICENSE)?;
    item.creator = file.creator.into();
    item.url = file.page();
    item.description = format!(
        "{}. Original Ogg Vorbis by {} · {duration:.2} seconds.",
        file.name, file.creator
    );
    item.published = Some(require(info, "timestamp")?.into());
    item.version = Some(file.sha1.into());
    item.tags = ["SFX", "audio", "sound effect", "Vorbis"]
        .into_iter()
        .chain(file.tags.split_whitespace())
        .map(str::to_owned)
        .collect();
    item.preview_url = Some(url.clone());
    item.metadata = json!({
        "publisher":"Wikimedia Commons","uploader":file.uploader,"original_filename":file.filename(),
        "published_scope":"Current file revision uploaded to Wikimedia Commons",
        "source_revision":file.sha1,"sha1":file.sha1,"sha256":file.sha256,
        "license_evidence":"File page and structured statements agree on original work, CC0 and dedication by the copyright holder",
        "license_scope":"Original Ogg recording","commons_entity":file.entity(),
        "structured_rights":PROPERTIES,"artist_evidence_sha256":file.artist_digest,
        "stats_evidence":"Measured original Vorbis header, final granule and decoded waveform",
        "preview_scope":"Local waveform derived from the reviewed original",
        "frames":file.frames,"durationSeconds":duration,"sampleRate":file.rate,
        "channels":file.channels,"codec":"Vorbis"
    });
    item.variants.push(Variant {
        id: "ogg".into(),
        format: "ogg".into(),
        filename: format!("commons-{}.ogg", file.id),
        bytes: Some(file.bytes),
        url,
        ..Default::default()
    });
    Ok(item)
}

pub(super) fn parse(body: &Value) -> Result<Vec<RemoteAsset>> {
    let pages = body["query"]["pages"]
        .as_array()
        .filter(|p| p.len() == FILES.len())
        .ok_or("Incomplete Commons file metadata")?;
    let claims = catalog::fetch_json(SOURCE, &index(true)?, None)?
        .ok_or("Missing Commons statements")?
        .body;
    FILES
        .iter()
        .map(|file| {
            let row = pages
                .iter()
                .find(|p| {
                    p["pageid"]
                        .as_u64()
                        .is_some_and(|n| n.to_string() == file.id)
                })
                .ok_or("Missing reviewed Commons file")?;
            recording(file, row, &claims["entities"][file.entity()])
        })
        .collect()
}

// Technical measurements only. The 120 peak values per recording keep
// gallery thumbnails local. Audio is requested on playback or download.
#[rustfmt::skip]
const FILES:[Recording;12]=[
    Recording {
        id:"14465956", name:"Trickling stream · Swale", tags:"water stream nature ambience",
        creator:"Ksd5", uploader:"Sidpatil", artist_digest:"b2554b556e38ec92b35159b40695ce9be33b7255cb36c47317b49b780254ba8d",
        path:"8/84/Swale.ogg",
        bytes:1092440, channels:1, rate:48000, frames:1489351,
        sha1:"4f97748c715d90fda6357073f14a12e68f294d73",
        sha256:"b71def4798508e588229a5f801fefaed9ac51c5dbad224274123c92e6d183fff",
        bars:"HB4kHBhOID8aKzg5LSAoHxMiPxcoNjI8LRwtHCU8HysjFCQxGCAnMhUlKTYmOzsiIysaNE0YESUvGyobHB8gIzJVGiEmKR0YFzAmHiAsFCMuTD8lJSIvJhcbFyobKichISAhQx4dLCYiITgwRj4uIyETHh4gLy8v",
    },
    Recording {
        id:"25362013", name:"Synthetic bell", tags:"bell chime synthetic",
        creator:"Achim55", uploader:"Achim55", artist_digest:"3ca45fd60ad48f60269ba1c8c82fd2e2c320c6e4e19018942bec88a3b57c12da",
        path:"4/4f/Synthetic_bell_sound.ogg",
        bytes:116918, channels:2, rate:44100, frames:661288,
        sha1:"194896ec6f85f152f6d4a19ea43c6e9e5c2fa3c5",
        sha256:"b683707a6ca9f2ecabf7644611eb7b7ac122da078e83bbb490267dbfb7d50024",
        bars:"VUouLyQgGxUVGDctJSkjJyIiICJFM0A8JyQcFxYUNiQrKSQWHR4dIUpEOSQoIB4dFRYxMzMuHyAnIx8dU0ovKyQgGxUVGDgtJSkjJyMjICNFNEA8Jx8cFxYUNiMrKCQVHR4dIkw/MxwgGBUTDQwXFxIQCQcHBQMC",
    },
    Recording {
        id:"32225188", name:"Door bell", tags:"bell chime doorbell house",
        creator:"Amada44", uploader:"Amada44", artist_digest:"accb2181c7f7159bafe6f2ec81bea01f64781f80b5b6df87ed0f6a5914051df2",
        path:"3/34/Sound_Effect_-_Door_Bell.ogg",
        bytes:98867, channels:1, rate:44100, frames:163164,
        sha1:"aed3d54e71e1309b820c78b6e7d6aa3d8614eac3",
        sha256:"3a00855408e16a823176c25052bc801b2f70023c382e75fa11d7d913609daa80",
        bars:"AQEBAQEBAQEBAgRNLRURDgsLCwoJCgoJCQsNCgkJCVVFKycjHRwYGBcVFhYUFBMTEhISEREQEA8PDg4ODQ0MDAwMCwsKCgoKCQkJCQgICAcHBwcGBgYGBQUFBQUEBAQEBAQDAwMDAwMCAgICAgICAQEBAQEBAQEB",
    },
    Recording {
        id:"34803865", name:"Door knocker", tags:"knock house door",
        creator:"Mx. Granger", uploader:"Mx. Granger", artist_digest:"27e93a2ec3ebb623c0e5ff44505150c2bfc7f0f118d8f9a201bb04b33043a58f",
        path:"7/7c/Door_knocker_audio.ogg",
        bytes:30423, channels:1, rate:44100, frames:65000,
        sha1:"d10f205ab97fbfdfb3752209c24f1e9ee179b1c3",
        sha256:"3362b0bd105382bd8f5e0d268b8e7318233abd966c43449241bfee1f35b47c35",
        bars:"AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQYGBANVVVUeDAcIBgUFFw8EAwMEAwIJCAMCVFVVKxEHBQUHFgcDAwIKBgQFAwIBARIRBgMDBVVVSycMDQcFCAgOEAcGBTUVBwMDAgIBAQEBAQEBAQEBAQEBAQEBAQEBAQEB",
    },
    Recording {
        id:"68103692", name:"Birds of Cambodia", tags:"birdsong bird nature wildlife ambience",
        creator:"L. Shyamal", uploader:"Shyamal", artist_digest:"ec8da38bfe7a066e84e70e0b0dda146b0af5d7827a089e01876da8185fd19541",
        path:"e/e7/Cambodia_birds.ogg",
        bytes:401824, channels:2, rate:44100, frames:1707552,
        sha1:"155ae00210f8bf0c5414ebce009a54f98553d6e4",
        sha256:"7353eca2110b57edb2b62a339baacaca9785dad907acc30ddede49d691f5b6b0",
        bars:"RTcxMTEyMSEyDxQVEAosNTwYDw8QFBAMCwsLERQQEQoLDBoxQEQ6ODsTDg4WEQ0KEwoJFywWPQ4NCQkLCwsUEw4MDREODxgRCw0OEBILFRAKDQ8MCRQQDBMXFgsLEQwPFxgVDQoRDBEOExwTDRQQFBAPCw4QEhpV",
    },
    Recording {
        id:"115153958", name:"Desiro train departing", tags:"railway train transport departure",
        creator:"Bert76", uploader:"Bert76", artist_digest:"36f83da0c06834dc032d277ae3e2b54021eb1f19e7cff8c7a0769d24b05c9506",
        path:"b/b4/DesiroTrainDeparting.ogg",
        bytes:363350, channels:2, rate:44100, frames:976256,
        sha1:"4c7ff206a6264ce45e99fc4059af94fe0f98f9bd",
        sha256:"53d2e6641cae862895010175020f67884f52f206a53d2addb9685ecb75837de6",
        bars:"AgIDBAQEBAUGBgYHBwgHBwcGBwgJCgkKCAoLDQsLDQ0QEBQQFx0TISgdHS4kKDItQjI5RDM5NTAvJikpKSUyNyg4MkQ7QkI5NDg1LSwmKiQrKS83Ly9GSkZJUE1LPzYzMkBVRUA6SDo4KSocFxMTFQ8ODgsVIBcM",
    },
    Recording {
        id:"146247680", name:"SNCB NMBS Class 41 train departing", tags:"railway train transport departure",
        creator:"Bert76", uploader:"Bert76", artist_digest:"36f83da0c06834dc032d277ae3e2b54021eb1f19e7cff8c7a0769d24b05c9506",
        path:"9/9d/Sound_of_SNCB_NMBS_Class_41_departing.ogg",
        bytes:367205, channels:2, rate:44100, frames:986752,
        sha1:"93b1978ebafd9995cd6be9fc56670218c84918c5",
        sha256:"bff834138ac0eea1827e29375d9146ba3308d46c26ce219fe12edd7bf5e8159b",
        bars:"AQMEBQgKCgwNDxIQEhgdJDcyJyotLy0rKCkzOzEzNTBAMTE1PkM5MDQzOC08MTI4Mjc6MTk2PExIRk5USE5NTlFNT1FVTU9OSVBKTElPSEZIQDxDNjkuKiUpKCkiIiUeIRkZFxoWFRUQEg8MCwkKCAcGBQUDAwIB",
    },
    Recording {
        id:"150240552", name:"CRH6A-0640 train departure", tags:"railway train transport departure",
        creator:"沈澄心", uploader:"沈澄心", artist_digest:"ada0e072b75bf560672d09630abae9950fdf0b1762dd59b975ceb643ca12a7e4",
        path:"f/f1/Departure_sound_of_CRH6A-0640.ogg",
        bytes:143641, channels:2, rate:48000, frames:509952,
        sha1:"18a733ea1f5b05bb235e60166f0d479930ccd231",
        sha256:"cb4a5749f0869de0b6d95785a79bcbaa1b3ff5b0065500caf03cc02ac4b23bf4",
        bars:"AQEKQj9HR0NOPk49TENAUEY/RUY6Ozw1PEM9QUNIS0FGTUNMUFU7PzM/Pjg1Rkc4PjY4OEQ+PD01OzhCNDA3NTlBRD49PTEzNC48OTIzOjUrMzUxNy8yMDY1Ny05QCouLTEpMDo3Li8qKyUzKTApKjMoJCMkIxoj",
    },
    Recording {
        id:"150240554", name:"CRH6A-0640 train arrival", tags:"railway train transport arrival",
        creator:"沈澄心", uploader:"沈澄心", artist_digest:"ada0e072b75bf560672d09630abae9950fdf0b1762dd59b975ceb643ca12a7e4",
        path:"a/a9/Arrival_sound_of_CRH6A-0640.ogg",
        bytes:476794, channels:2, rate:48000, frames:1687552,
        sha1:"0cfa7baf0c82827fe6ad43ca08e296cc0b82dc7f",
        sha256:"4007469255401c94381bcf0b5342b1c534c6af9413857dce39e91f19217270be",
        bars:"DDM1MD4xKio6LipGRTkjPzk8JiNAKS0tKCkyIS0iIzYsMCs4K0lDNUApNDJDMDRENDUzQjRIPzQzND0zPEMvQUlHPjs7OTRARj9AQEZQPE5VQ0tCRD9LQ0BHS0FITEhDPzw2LTM1OUE5Q09QUU5QPDgyNDo8MTc9",
    },
    Recording {
        id:"153535654", name:"Bird call with separated chirps", tags:"birdsong bird nature wildlife chirping",
        creator:"Jidanni", uploader:"Jidanni", artist_digest:"f9548d2472d60cb1ef25d5456f4db2154f1519faf4221f7272f2b64137146b3e",
        path:"e/e5/Bird_call_with_so-called_separated_chirps.ogg",
        bytes:364608, channels:1, rate:44100, frames:1885107,
        sha1:"c27612d85addec63e95f61da51645a83c51d2a71",
        sha256:"59e49e5bfc8f3b0dee8f925f2731af5333c5e04ec251547c664e58d0afb9f2ac",
        bars:"EAgaJxgTCBgUHyoICBEhLRAjExkgFjYTECwxIxMdLRMTGRUfJwYQKBAeEBAXNEcPEBcHGCtVCh4qFjYYMyMcOhIWETU1OxkIFyQJEEEiNBUJCBQMMhE9IDgPKApBEglANw0wCBM/DQkVQQwmNRIJGzYhGQoOFhIq",
    },
    Recording {
        id:"154695402", name:"Kara-usu water scoops · Onta, Oita", tags:"water workshop ambience",
        creator:"Bpcon98", uploader:"Bpcon98", artist_digest:"622dc8e4c8cdded35c4daee29eb89bce60ed57a70e52fa071db0edcbfa75be5e",
        path:"c/cf/Sound_of_kara-usu_water_scoops_in_Onta%2C_Oita.ogg",
        bytes:146474, channels:2, rate:44100, frames:536512,
        sha1:"71695a454a4057bf141466088140f5b10a8fe305",
        sha256:"419ebc3dcf6e1b9c0a1c4c975de346796d801ad020beed8594a8d16c3ef23d54",
        bars:"BwgGBgcHCggMCwoLDgsMCw0ICQgJCAgICAoICAkLDg4RDg8ICQgJDSkaDAoLCAgIBwkICAoICAgJCggJCQoICgoKCgsKCg0QCwsMDgwNDxAPDQ8NDQ0ODQ4LDQsKCgoKCgkKCgoICgkJO1U8JRoTCgkLCAgICAoJ",
    },
    Recording {
        id:"155492037", name:"Cellular phone interference", tags:"phone static noise electronic",
        creator:"WXPMISAKORVAS", uploader:"WXPMISAKORVAS", artist_digest:"83f3dfb598e6e0bc0d3b113a94e9b0268efdc02d1a0c78f106470e8e5c733655",
        path:"e/e8/Cellular_phone_interference_noise._-Sound_effect.ogg",
        bytes:574824, channels:2, rate:44100, frames:2110464,
        sha1:"e4e54932c9489b984b88595a91976ecf66df317d",
        sha256:"c41b25de63e163e4ff1e9f7308d70f4dd6c2f7fccaeaa49e02afe7e47c1e41a7",
        bars:"Mz0/Ojg3PDs4PjlTU1A8QD1BO0A/S09RT1BUTzk1Oz0/MzY7O01SUUROUE5NMTNEPzw8JzQ0PDM2MAE0Qjs5Pj48ND1BQT5UUi8xNzM4OjMBPTs7Oz47Pj03RDs1Qjs6Ojg6VUxKRkdBMzkwNTEzOTQhMwEvNTIB",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_reviewed_recordings_and_local_thumbnails() {
        for r in &FILES {
            assert_eq!(
                crate::identify_url(&r.page()).unwrap(),
                (SOURCE.id().into(), r.id.into())
            );
            let url = http::clean_url(&r.url()).unwrap();
            assert!(valid_url(&url));
            assert!(!valid_url(
                &http::clean_url(&format!("{url}?session=123")).unwrap()
            ));
            let mut a = initial(SOURCE, r.id, r.name, "Sound Effect", LICENSE).unwrap();
            a.url = r.page();
            a.preview_url = Some(r.url());
            a.version = Some(r.sha1.into());
            a.metadata = json!({"sha256":r.sha256});
            assert!(waveform(&a).unwrap().starts_with(b"\x89PNG"));
            a.version = None;
            assert!(waveform(&a).is_err());
        }
        assert!(
            crate::identify_url("https://commons.wikimedia.org/wiki/File:Unknown.ogg").is_err()
        );
    }
    #[test]
    fn each_distinct_rights_claim_is_required() {
        let mut entity = json!({"type":"mediainfo","id":"M42","statements":{}});
        for (key, id) in PROPERTIES {
            entity["statements"][key] = json!([{"type":"statement","rank":"normal","mainsnak":{
                "property":key,"snaktype":"value","datavalue":{"type":"wikibase-entityid","value":{"id":id}}
            }}]);
        }
        assert!(clear_rights(&entity, "M42"));
        assert!(!clear_rights(&entity, "M43"));
        for (key, _) in PROPERTIES {
            let mut changed = entity.clone();
            let claims = &mut changed["statements"][key];
            claims[0]["rank"] = json!("deprecated");
            assert!(!clear_rights(&changed, "M42"));
            changed["statements"][key] = json!([entity["statements"][key][0], {}]);
            assert!(!clear_rights(&changed, "M42"));
            changed["statements"][key] = Value::Null;
            assert!(!clear_rights(&changed, "M42"));
        }
    }
}
