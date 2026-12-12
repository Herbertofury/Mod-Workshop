use image::{Rgba, RgbaImage};
use mw_sdk::{
    library::{Library, Source},
    recipes::atlas::{self, Options},
    tools::{Workstation, app_command},
};
use sha2::{Digest, Sha256};
use std::{fs, sync::Barrier};

#[test]
fn concurrent_publish_has_one_owner_and_rejects_unexpected_files() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(tmp.path().join("library")).unwrap();
    let path = tmp.path().join("tile.png");
    RgbaImage::from_pixel(111, 111, Rgba([7, 13, 19, 0]))
        .save(&path)
        .unwrap();
    let id = lib.import(&path, Source::default()).unwrap().id;
    let publish = || atlas::build(&lib, std::slice::from_ref(&id), Options::default(), false);
    let start = Barrier::new(4);
    let reports = std::thread::scope(|scope| {
        let workers = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    publish().unwrap()
                })
            })
            .collect::<Vec<_>>();
        workers
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(reports.iter().filter(|r| !r.reused).count(), 1);
    let item = &reports[0];
    for r in &reports {
        assert_eq!(item.key, r.key);
    }
    atlas::verify(&lib, &item.key).unwrap();
    let parent = item.image.parent().unwrap();
    assert_eq!(fs::read_dir(parent).unwrap().count(), 2);
    assert_eq!(fs::read_dir(lib.root().join("Atlases")).unwrap().count(), 1);
    let note = parent.join("notes.txt");
    fs::write(&note, "manual edit").unwrap();
    assert!(publish().is_err());
    assert!(atlas::verify(&lib, &item.key).is_err());
    assert_eq!(fs::read_to_string(&note).unwrap(), "manual edit");
    lib.verify(&id).unwrap();
}

#[test]
fn schema_one_verifies_legacy_field_order_and_rejects_other_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(tmp.path().join("library")).unwrap();
    let path = tmp.path().join("tile.png");
    RgbaImage::from_pixel(17, 21, Rgba([23, 41, 74, 129]))
        .save(&path)
        .unwrap();
    let id = lib.import(&path, Source::default()).unwrap().id;
    let result = atlas::build(&lib, &[id], Options::default(), false).unwrap();
    let text = fs::read_to_string(&result.manifest).unwrap();
    let canonical = "\"h\": 21,\n        \"w\": 17,\n        \"x\": 2,\n        \"y\": 2";
    let old_order = "\"x\": 2,\n        \"y\": 2,\n        \"w\": 17,\n        \"h\": 21";
    assert!(text.contains(canonical));
    let early = text.replace(canonical, old_order);
    let write = |json: &str| {
        let key = format!("{:x}", Sha256::digest(json.as_bytes()));
        let dir = lib.root().join("Atlases").join(&key);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("atlas.json"), json).unwrap();
        fs::copy(&result.image, dir.join("atlas.png")).unwrap();
        key
    };
    let prior = write(&early);
    let check = atlas::verify(&lib, &prior).unwrap();
    assert_eq!(check.key, prior);
    assert_eq!(
        check.image,
        lib.root().join("Atlases").join(prior).join("atlas.png")
    );
    let stale = write(&early.replacen("\"x\": 2", "\"x\": 3", 1));
    assert!(atlas::verify(&lib, &stale).is_err());
}

#[test]
fn visibility_cannot_authorize_an_atlas_of_restricted_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(tmp.path().join("library"))
        .unwrap()
        .with_mature(true);
    let path = tmp.path().join("synthetic.png");
    RgbaImage::new(8, 8).save(&path).unwrap();
    let source = Source {
        mature: true,
        ..Source::default()
    };
    let item = lib.import(&path, source).unwrap();
    assert!(atlas::build(&lib, &[item.id], Options::default(), true).is_err());
    assert!(!lib.root().join("Atlases").exists());
}

#[test]
#[ignore = "requires the configured FFmpeg binary"]
fn animated_png_requires_a_frame_choice() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = Library::open(tmp.path().join("library")).unwrap();
    let ws = Workstation::load().unwrap();
    let cli = ws.tool("ffmpeg").unwrap().checked(false).unwrap();
    let status = app_command(&cli)
        .current_dir(tmp.path())
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-n",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x64:rate=2:duration=1",
            "-f",
            "apng",
            "-plays",
            "0",
            "motion.png",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let item = lib
        .link(&tmp.path().join("motion.png"), Source::default())
        .unwrap();
    assert_eq!(item.technical["frames"], 2);
    assert!(
        atlas::build(&lib, &[item.id], Options::default(), false)
            .unwrap_err()
            .contains("Animated")
    );
    assert!(!lib.root().join("Atlases").exists());
}
