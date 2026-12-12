use mw_library::follows::{Decision, Delta, Entry, Kind, Store};
use std::{
    fs,
    path::Path,
    sync::{Arc, Barrier},
};

fn sandbox() -> tempfile::TempDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/mw-library-tests");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}
fn item(id: &str) -> Entry {
    Entry {
        kind: Kind::Favorite,
        id: id.into(),
        title: format!("{id} · Fall Assets"),
        url: format!("https://github.com/{id}"),
        collections: vec!["Warm tones".into()],
    }
}
fn creator() -> Entry {
    Entry {
        id: "SampleAuthor".into(),
        kind: Kind::Creator,
        title: "Sample Author".into(),
        url: "https://github.com/SampleAuthor".into(),
        ..Default::default()
    }
}
fn remove(e: &Entry) -> Delta {
    Delta::Remove {
        kind: e.kind,
        id: e.id.clone(),
    }
}

#[test]
fn local_edits_acknowledge_idempotently_and_remote_removals_require_review() {
    let root = sandbox();
    let a = Store::open(root.path(), "github", "team A").unwrap();
    let bookmark = item("Workshop/Crates");
    let saved = a.save(bookmark.clone()).unwrap();
    assert!(saved.saved && saved.pending && !saved.conflict);
    assert_eq!(a.save(bookmark.clone()).unwrap(), saved);
    let synced = a
        .delta(vec![Delta::Save(bookmark.clone()), Delta::Save(creator())])
        .unwrap();
    assert_eq!(
        (synced.added, synced.updated, synced.pending, synced.total),
        (1, 1, 0, 2)
    );
    let no_events = a.delta(vec![]).unwrap();
    assert_eq!(no_events.conflicts, 0);
    let repeated = a.snapshot(vec![bookmark.clone(), creator()]).unwrap();
    assert_eq!((repeated.updated, repeated.unchanged), (0, 2));
    let old = a.list().unwrap();
    assert_eq!(old[0].entry.title, "Workshop/Crates · Fall Assets");
    assert_eq!(old[0].remote, Some(true));
    let partial = a.snapshot_kind(Kind::Favorite, vec![]).unwrap();
    assert_eq!(partial.conflicts, 1);
    assert_eq!(a.list().unwrap()[1], old[1]);
    assert!(a.snapshot_kind(Kind::Favorite, vec![creator()]).is_err());
    let review = a.review().unwrap().pop().unwrap();
    assert!(review.local.saved && !review.incoming_saved && !review.from_import);
    assert!(
        a.resolve_if(
            Kind::Favorite,
            &bookmark.id,
            Decision::AcceptRemote,
            Some(saved.revision)
        )
        .is_err()
    );
    let kept = a
        .resolve(Kind::Favorite, "WORKSHOP/crates", Decision::KeepLocal)
        .unwrap();
    assert!(kept.saved && kept.pending && !kept.conflict);
    assert_eq!(a.delta(vec![remove(&bookmark)]).unwrap().conflicts, 0);
    assert_eq!(a.list().unwrap()[0], kept);
    assert_eq!(
        a.delta(vec![Delta::Save(bookmark.clone())])
            .unwrap()
            .pending,
        0
    );
    let full = a.snapshot(vec![]).unwrap();
    assert_eq!(full.conflicts, 2);
    assert!(a.list().unwrap().iter().all(|r| r.saved));
    let gone = a
        .resolve(bookmark.kind, &bookmark.id, Decision::AcceptRemote)
        .unwrap();
    assert!(!gone.saved && !gone.pending && !gone.conflict);
    let kept = a
        .resolve(creator().kind, &creator().id, Decision::PreserveBoth)
        .unwrap();
    assert!(kept.saved && !kept.pending && !kept.conflict);
    assert!(a.review().unwrap().is_empty());
    assert_eq!(a.snapshot(vec![]).unwrap().conflicts, 0);
    let again = Store::open(root.path(), "github.com", "team A").unwrap();
    assert_eq!(again.list().unwrap(), vec![gone, kept]);
}

#[test]
fn explicit_unsave_survives_old_pages_and_then_accepts_confirmation() {
    let root = sandbox();
    let store = Store::open(root.path(), "github", "offline").unwrap();
    let e = item("MixedCase/GamePack");
    store.snapshot(vec![e.clone()]).unwrap();
    let removed = store.unsave(e.kind, &e.id).unwrap();
    assert!(!removed.saved && removed.pending);
    assert_eq!(store.snapshot(vec![e.clone()]).unwrap().pending, 1);
    assert_eq!(store.list().unwrap(), [removed]);
    assert_eq!(store.delta(vec![remove(&e)]).unwrap().pending, 0);
    let events = store.delta(vec![Delta::Save(e)]).unwrap();
    assert_eq!(events.conflicts, 1);
    let pending = store.review().unwrap().pop().unwrap();
    assert!(!pending.local.saved && pending.incoming_saved);
}

#[test]
fn partitions_cannot_leak_labels_or_overwrite_one_another() {
    let root = sandbox();
    let label = "offline-profile-123";
    let store = Store::open(root.path(), "github", label).unwrap();
    let other = Store::open(root.path(), "github", "unrelated").unwrap();
    let hf = Store::open(root.path(), "huggingface.co", label).unwrap();
    let mut first = item("Demo/Trees");
    first
        .collections
        .extend(["Warm Tones".into(), "环境".into()]);
    let clean = store.save(first).unwrap();
    assert_eq!(clean.entry.collections, ["Warm tones", "环境"]);
    assert!(other.list().unwrap().is_empty());
    assert!(hf.list().unwrap().is_empty());
    let mut second = item("Studio/Rocks");
    second.url = "https://huggingface.co/datasets/Studio/Rocks?utm_source=ignored#preview".into();
    let hf_entry = hf.save(second).unwrap();
    assert_eq!(
        hf_entry.entry.url,
        "https://huggingface.co/datasets/Studio/Rocks"
    );
    assert_eq!(
        Store::open(root.path(), "hf", label)
            .unwrap()
            .list()
            .unwrap(),
        [hf_entry]
    );
    let export = root.path().join("transfer.json");
    store.export(&export).unwrap();
    assert!(store.export(&export).is_err());
    let document = fs::read_to_string(&export).unwrap();
    assert!(!document.contains(label));
    assert!(!document.contains("unrelated"));
    assert!(hf.import(&export).is_err());
    assert!(other.import(&export).is_err());
    let moved = Store::open(&root.path().join("other-computer"), "github", label).unwrap();
    assert_eq!(moved.import(&export).unwrap().added, 1);
    assert_eq!(moved.import(&export).unwrap().unchanged, 1);
    assert_eq!(moved.list().unwrap(), [clean]);
    fs::write(&export, document.replace("Demo/Trees", "Unexpected/Trees")).unwrap();
    assert!(moved.import(&export).is_err());
    assert_eq!(moved.list().unwrap(), store.list().unwrap());
    for file in fs::read_dir(root.path().join(".modworkshop/follows")).unwrap() {
        let file = file.unwrap();
        assert!(!file.file_name().to_string_lossy().contains(label));
        assert!(!fs::read_to_string(file.path()).unwrap().contains(label));
    }
}

#[test]
fn import_conflict_preserves_alternatives_and_collections() {
    let root = sandbox();
    let source = Store::open(root.path(), "local", "default").unwrap();
    let target = Store::open(&root.path().join("dest"), "local", "default").unwrap();
    let mut e = item("Gallery/Fern");
    e.kind = Kind::Collection;
    assert!(!source.save(e.clone()).unwrap().pending);
    let portable = root.path().join("saves.json");
    source.export(&portable).unwrap();
    e.title = "Edited on another device".into();
    e.collections = vec!["Forest".into()];
    target.save(e.clone()).unwrap();
    target.save(creator()).unwrap();
    let merged = target.import(&portable).unwrap();
    assert_eq!((merged.total, merged.updated, merged.conflicts), (2, 1, 1));
    assert_eq!(target.import(&portable).unwrap().unchanged, 1);
    let review = target.review().unwrap().pop().unwrap();
    assert!(review.from_import);
    assert_eq!(review.local.entry, e);
    assert_eq!(review.incoming.title, "Gallery/Fern · Fall Assets");
    let result = target
        .resolve(e.kind, &e.id, Decision::PreserveBoth)
        .unwrap();
    assert!(result.saved && !result.conflict && !result.pending);
    assert_eq!(result.entry.collections, ["Forest", "Warm tones"]);
    assert_eq!(
        target.alternatives(e.kind, &e.id).unwrap(),
        [review.incoming]
    );
}

#[test]
fn invalid_batches_and_nonpublic_locations_have_no_partial_effects() {
    let root = sandbox();
    let store = Store::open(root.path(), "github", "local-user").unwrap();
    let e = item("Author/Foliage");
    store.save(e.clone()).unwrap();
    let original = store.list().unwrap();
    for raw in [
        "file:///C:/data",
        "https://localhost/item",
        "https://person@example.com/bookmark",
        "https://127.0.0.1/model",
        "https://github.com.evil.example/Studio/Test",
        "https://github.com/login",
        "https://github.com/Studio/ghp_example",
    ] {
        let mut invalid = item("Author/Wood");
        invalid.url = raw.to_string();
        assert!(store.delta(vec![remove(&e), Delta::Save(invalid)]).is_err());
    }
    assert!(
        store
            .delta(vec![Delta::Save(e.clone()), remove(&e)])
            .is_err()
    );
    assert_eq!(store.list().unwrap(), original);
    let registry: serde_json::Value =
        serde_json::from_str(include_str!("../../../spec/asset-source-registry.json")).unwrap();
    let general = Store::open(root.path(), "local", "default").unwrap();
    for row in registry["providers"].as_array().unwrap() {
        if row["audience"] != "mature" {
            continue;
        }
        assert!(Store::open(root.path(), row["id"].as_str().unwrap(), "default").is_err());
        let mut invalid = e.clone();
        invalid.url = row["url"].as_str().unwrap().into();
        assert!(general.save(invalid).is_err());
    }
    let mut from_url = e.clone();
    from_url.url =
        "https://ambientcg.com/view?utm_campaign=tracking&id=Clay042&token=omit#tracking".into();
    from_url.id = from_url.url.clone();
    let clean = general.save(from_url).unwrap();
    assert_eq!(clean.entry.id, "https://ambientcg.com/view?id=Clay042");
    assert_eq!(clean.entry.url, clean.entry.id);
}

#[test]
fn concurrent_writers_and_corruption_preserve_originals() {
    let root = sandbox();
    let barrier = Arc::new(Barrier::new(5));
    let handles = (0..5)
        .map(|n| {
            let store = Store::open(root.path(), "github", "shared").unwrap();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                for i in 0..4 {
                    store.save(item(&format!("Example/Asset-{n}-{i}"))).unwrap();
                }
            })
        })
        .collect::<Vec<_>>();
    for handle in handles {
        handle.join().unwrap();
    }
    let reopened = Store::open(root.path(), "github", "shared").unwrap();
    assert_eq!(reopened.list().unwrap().len(), 20);
    let path = fs::read_dir(root.path().join(".modworkshop/follows"))
        .unwrap()
        .map(|r| r.unwrap().path())
        .find(|p| p.extension().is_some_and(|s| s == "json"))
        .unwrap();
    fs::write(&path, "incomplete").unwrap();
    assert!(reopened.list().is_err());
    assert!(reopened.save(item("Other/Account")).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "incomplete");
}

#[test]
fn every_general_directory_site_has_a_public_canonical_link() {
    let dir = sandbox();
    let registry: serde_json::Value =
        serde_json::from_str(include_str!("../../../spec/asset-source-registry.json")).unwrap();
    let mut entries = Vec::new();
    for row in registry["providers"].as_array().unwrap() {
        if !matches!(row["audience"].as_str(), None | Some("general" | "")) {
            continue;
        }
        let id = row["id"].as_str().unwrap();
        let website = row["url"].as_str().unwrap();
        let entry = Entry {
            kind: Kind::Collection,
            id: id.into(),
            title: row["name"].as_str().unwrap().into(),
            url: website.into(),
            collections: vec![],
        };
        let canonical = entry
            .canonical(id)
            .unwrap_or_else(|e| panic!("public directory entry {id}: {e}"));
        assert!(canonical.url.starts_with("http://") || canonical.url.starts_with("https://"));
        entries.push(canonical);
    }
    let count = entries.len();
    assert!(count > 100);
    let local = Store::open(dir.path(), "local", "default").unwrap();
    assert_eq!(local.snapshot(entries.clone()).unwrap().added, count);
    assert_eq!(local.snapshot(entries).unwrap().unchanged, count);
    assert_eq!(local.list().unwrap().len(), count);
    eprintln!("Public directory rows verified: {count}");
}
