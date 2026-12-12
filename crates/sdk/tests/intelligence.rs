use mw_sdk::{
    intelligence::{self as ai, Find, Index, Options},
    library::{Asset, Edit, Library, Source},
};
use serde_json::json;
use std::{fs, path::Path};
fn art(lib: &Library, dir: &Path, title: &str, color: u8, private: bool) -> Asset {
    let path = dir.join(format!("{title}.png"));
    let mut img = image::RgbaImage::from_pixel(60, 30, image::Rgba([color, 204, 9, 255]));
    img.put_pixel(2, 1, image::Rgba([0, 0, 0, 0]));
    img.save(&path).unwrap();
    lib.import(
        &path,
        Source {
            title: title.into(),
            mature: private,
            ..Default::default()
        },
    )
    .unwrap()
}
#[test]
fn reviewed_subset_preserves_original_and_supports_undo() {
    let d = tempfile::tempdir().unwrap();
    let lib = Library::open(d.path().join("library")).unwrap();
    let a = art(&lib, d.path(), "Oak branch", 3, false);
    let before = lib
        .update(
            &a.id,
            Edit {
                notes: Some("personal notes".into()),
                tags: Some(vec!["favorite draft".into()]),
                ..Edit::default()
            },
        )
        .unwrap();
    let plan = ai::suggest(&lib, &a.id).unwrap();
    assert_eq!(plan, ai::suggest(&lib, &a.id).unwrap());
    assert_eq!(lib.get(&a.id).unwrap(), before);
    for k in ["green", "transparent", "horizontal", "woodland"] {
        assert!(plan.tags.iter().any(|t| t == k), "{k}")
    }
    assert!(plan.evidence.iter().any(|s| s.contains("pixel sample")));
    assert!(plan.description.contains("60 × 30"));
    assert!(
        !serde_json::to_string(&plan)
            .unwrap()
            .contains("personal notes")
    );
    assert!(ai::apply(&lib, &plan, &[]).is_err());
    assert!(ai::apply(&lib, &plan, &["arbitrary".into()]).is_err());
    assert!(ai::apply(&lib, &plan, &["green".into(), "green".into()]).is_err());
    let mut edited = plan.clone();
    edited.tags.push("zzz".into());
    assert!(ai::apply(&lib, &edited, &["zzz".into()]).is_err());
    let orig = fs::read(lib.path(&a).unwrap()).unwrap();
    let out = ai::apply_review(&lib, &plan, &["woodland".into()], true).unwrap();
    assert_eq!(out.source, a.source);
    assert_eq!(out.tags, vec!["favorite draft", "woodland"]);
    assert_eq!(out.fields["workshop.description"], plan.description);
    assert_eq!(out.notes, before.notes);
    assert_eq!(out.revision, before.revision + 1);
    assert_eq!(lib.verify(&a.id).unwrap().sha256, a.sha256);
    assert_eq!(fs::read(lib.path(&a).unwrap()).unwrap(), orig);
    assert!(ai::apply(&lib, &plan, &["green".into()]).is_err());
    let next = ai::suggest(&lib, &a.id).unwrap();
    assert!(ai::apply_review(&lib, &next, &[], true).is_err());
    let undone = lib.undo(&a.id).unwrap();
    assert_eq!(undone.tags, before.tags);
    assert_eq!(undone.fields, before.fields);
}
#[test]
fn changed_linked_master_is_never_approved() {
    let d = tempfile::tempdir().unwrap();
    let lib = Library::open(d.path().join("library")).unwrap();
    let path = d.path().join("sky.txt");
    fs::write(&path, "Cloud study").unwrap();
    let a = lib.link(&path, Source::default()).unwrap();
    let plan = ai::suggest(&lib, &a.id).unwrap();
    fs::write(&path, "Changed").unwrap();
    assert!(ai::apply(&lib, &plan, &[plan.tags[0].clone()]).is_err());
    assert_eq!(lib.get(&a.id).unwrap().revision, 1);
}
#[test]
fn real_search_and_paging_preserve_privacy_and_distinct_receipts() {
    let d = tempfile::tempdir().unwrap();
    let lib = Library::open(d.path().join("library"))
        .unwrap()
        .with_mature(true);
    let oak = art(&lib, d.path(), "Oak", 8, false);
    let pine = art(&lib, d.path(), "Pine", 15, false);
    let wood = art(&lib, d.path(), "Oak duplicate", 8, false);
    let car = art(&lib, d.path(), "Van", 18, false);
    let private = art(&lib, d.path(), "Reserved private pine", 20, true);
    let page = ai::find(
        &lib,
        Find::Query("forest"),
        Options {
            limit: 2,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(page.total, 3);
    assert_eq!(page.hits.len(), 2);
    assert_eq!(page.next_offset, Some(2));
    let rest = ai::find(
        &lib,
        Find::Query("forest"),
        Options {
            offset: 2,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(rest.hits.len(), 1);
    assert!(
        !page
            .hits
            .iter()
            .any(|r| r.asset.id == rest.hits[0].asset.id)
    );
    assert_eq!(rest.next_offset, None);
    let related = ai::similar(&lib, &oak.id, 50).unwrap();
    assert_eq!(related[0].asset.id, wood.id);
    assert_eq!(related[0].score, 1.);
    assert!(related.iter().any(|h| h.asset.id == pine.id));
    assert!(
        !related
            .iter()
            .any(|h| h.asset.id == oak.id || h.asset.id == private.id)
    );
    assert_eq!(
        ai::search(&lib, "vehicles", 10).unwrap()[0].asset.id,
        car.id
    );
    assert!(ai::search(&lib, "reserved", 10).unwrap().is_empty());
    assert!(ai::suggest(&lib, &private.id).is_err());
    assert!(ai::similar(&lib, &private.id, 10).is_err());
    assert!(ai::search(&lib, "", 10).is_err());
    assert!(ai::search(&lib, "forest", 0).is_err());
    let filtered = ai::find(
        &lib,
        Find::Query("forest"),
        Options {
            filter: "commercial:true",
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(filtered.total, 0);
    let (idx, report) = Index::build(&lib, None, None).unwrap();
    assert_eq!(report.entries, 4);
    assert!(!serde_json::to_string(&idx).unwrap().contains(&private.id));
}
#[test]
fn snapshots_reuse_only_current_rows_and_reject_damage() {
    let d = tempfile::tempdir().unwrap();
    let lib = Library::open(d.path().join("library")).unwrap();
    let a = art(&lib, d.path(), "Cedar", 12, false);
    art(&lib, d.path(), "Shrub", 16, false);
    let (first, r) = Index::build(&lib, None, None).unwrap();
    assert_eq!(r.reused, 0);
    let serialized = serde_json::to_vec(&first).unwrap();
    assert!(!String::from_utf8_lossy(&serialized).contains("Cedar"));
    let second: Index = serde_json::from_slice(&serialized).unwrap();
    let get = |index: &Index| index.find(&lib, Find::Query("tree"), Options::default());
    assert_eq!(
        json!(get(&second).unwrap()),
        json!(ai::find(&lib, Find::Query("tree"), Options::default()).unwrap())
    );
    assert!(
        second
            .find(
                &lib,
                Find::Query("tree"),
                Options {
                    model: Some("unused:local"),
                    ..Default::default()
                }
            )
            .is_err()
    );
    let mut bad = json!(first);
    bad["entries"][&a.id]["terms"][0][1] = json!(1000);
    assert!(
        serde_json::from_value::<Index>(bad)
            .unwrap()
            .validate()
            .is_err()
    );
    lib.update(
        &a.id,
        Edit {
            tags: Some(vec!["crimson".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(get(&second).is_err());
    let (next, revised) = Index::build(&lib, None, Some(&second)).unwrap();
    let (fresh, _) = Index::build(&lib, None, None).unwrap();
    assert_eq!(revised.reused, 1);
    assert_eq!(next.fingerprint, fresh.fingerprint);
    assert_eq!(
        next.find(&lib, Find::Query("red"), Options::default())
            .unwrap()
            .hits[0]
            .asset
            .id,
        a.id
    );
    art(&lib, d.path(), "Shrub copy", 22, false);
    assert!(get(&next).is_err());
}
#[test]
fn recurring_local_labels_can_connect_unseen_words() {
    let d = tempfile::tempdir().unwrap();
    let lib = Library::open(d.path().join("library")).unwrap();
    art(&lib, d.path(), "Juniperwave moonwake one", 3, false);
    art(&lib, d.path(), "Juniperwave moonwake two", 3, false);
    let c = art(&lib, d.path(), "Juniperwave violet", 13, false);
    assert!(
        !ai::search(&lib, "moonwake", 12)
            .unwrap()
            .iter()
            .any(|h| h.asset.id == c.id)
    );
    art(&lib, d.path(), "Juniperwave moonwake three", 14, false);
    let results = ai::search(&lib, "moonwake", 12).unwrap();
    let learned = results.iter().find(|h| h.asset.id == c.id).unwrap();
    assert!(learned.reasons.iter().any(|r| r.contains("learned")));
}
