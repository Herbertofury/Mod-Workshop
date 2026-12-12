use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use workshop_core::pack::{self, Document, Project, Recipe, Target};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn example(target: Target) -> Project {
    let mut p = Project::new(target, "riverlab".into(), "River Lab".into());
    p.recipes.push(Recipe {
        name: "stationery".into(),
        ingredients: vec!["minecraft:stick".into(), "minecraft:string".into()],
        result: "minecraft:paper".into(),
        count: 2,
    });
    p
}
fn entry(path: &Path, name: &str) -> Vec<u8> {
    let mut zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut b = vec![];
    zip.by_name(name).unwrap().read_to_end(&mut b).unwrap();
    b
}
fn sample(path: &Path, files: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, bytes) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}
#[test]
fn modern_and_historical_java_are_distinct_and_reproducible() {
    let root = tempfile::tempdir().unwrap();
    for (target, wrong, expected) in [
        (
            Target::Java1214,
            Target::Java264,
            json!({"description":"River Lab","pack_format":61}),
        ),
        (
            Target::Java264,
            Target::Java1214,
            json!({"description":"River Lab","min_format":[129,0],"max_format":[129,0]}),
        ),
    ] {
        let p = example(target);
        let first = root.path().join(format!("{target:?}.zip"));
        let again = root.path().join(format!("{target:?}-again.zip"));
        p.build(&first, false).unwrap();
        p.build(&again, false).unwrap();
        assert_eq!(fs::read(&first).unwrap(), fs::read(again).unwrap());
        let meta: Value = serde_json::from_slice(&entry(&first, "pack.mcmeta")).unwrap();
        assert_eq!(meta["pack"], expected);
        let generated = String::from_utf8(entry(&first, "pack.mcmeta")).unwrap();
        assert!(generated.starts_with("{\n  \"pack\": {\n    \"description\":"));
        let r: Value =
            serde_json::from_slice(&entry(&first, "data/riverlab/recipe/stationery.json")).unwrap();
        assert_eq!(
            r,
            json!({"type":"minecraft:crafting_shapeless","ingredients":["minecraft:stick","minecraft:string"],"result":{"id":"minecraft:paper","count":2}})
        );
        let ok = pack::review(&first, Some(target), Some(&p)).unwrap();
        assert_eq!(ok["issues"], json!([]));
        assert_eq!(ok["entries"].as_array().unwrap().len(), 2);
        assert_eq!(
            pack::review(&first, Some(wrong), None).unwrap()["issues"],
            json!(["data-format-mismatch"])
        );
    }
}

#[test]
fn bedrock_keeps_pack_identity_and_rejects_ambiguous_modules() {
    let root = tempfile::tempdir().unwrap();
    let mut p = example(Target::Bedrock1210);
    let path = root.path().join("one.mcpack");
    p.build(&path, false).unwrap();
    let mut m: Value = serde_json::from_slice(&entry(&path, "manifest.json")).unwrap();
    assert_eq!(m["header"]["uuid"], "7ff739f7-8a79-5b41-8ab5-7f083e8c42ee");
    assert_eq!(
        m["modules"][0]["uuid"],
        "f081b55f-9ef3-592d-b9f9-b5511b84b576"
    );
    assert_eq!(m["modules"][0]["type"], "data");
    assert_eq!(m["header"]["min_engine_version"], json!([1, 21, 0]));
    let recipe: Value = serde_json::from_slice(&entry(&path, "recipes/stationery.json")).unwrap();
    let r = &recipe["minecraft:recipe_shapeless"];
    assert_eq!(r["description"]["identifier"], "riverlab:stationery");
    assert_eq!(r["ingredients"][1], json!({"item":"minecraft:string"}));
    assert_eq!(r["result"], json!({"item":"minecraft:paper","count":2}));
    p.title = "Updated display name".into();
    p.version = [1, 0, 1];
    assert_eq!(
        p.plan().unwrap()["manifest"]["header"]["uuid"],
        m["header"]["uuid"]
    );
    let changed = pack::review(&path, None, Some(&p)).unwrap();
    assert_eq!(changed["different_files"], json!(["manifest.json"]));
    m["modules"][0]["uuid"] = m["header"]["uuid"].clone();
    m["header"]["min_engine_version"] = json!([1, 22, 0]);
    m["dependencies"] = json!([{"uuid":"unknown"}]);
    let broken = root.path().join("two.mcpack");
    sample(
        &broken,
        &[("manifest.json", &serde_json::to_vec(&m).unwrap())],
    );
    let findings = pack::review(&broken, Some(Target::Bedrock1210), None).unwrap();
    assert_eq!(
        findings["issues"],
        json!([
            "engine-too-old",
            "invalid-or-reused-module-uuid",
            "dependencies-need-review"
        ])
    );
}

#[test]
fn original_json_round_trips_without_copying_paths() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("author.json");
    let input = b"{ \"replace\": false, \"values\": [\"minecraft:paper\"] }\r\n";
    fs::write(&path, input).unwrap();
    let mut p = example(Target::Java264);
    let member = "data/riverlab/tags/item/supplies.json";
    p.documents
        .push(Document::read(member.into(), &path).unwrap());
    let src = dir.path().join("project.json");
    p.save(&src, false).unwrap();
    assert!(!fs::read_to_string(&src).unwrap().contains("author.json"));
    let archive = dir.path().join("archive.zip");
    Project::read(&src).unwrap().build(&archive, false).unwrap();
    assert_eq!(entry(&archive, member), input);
    p.documents[0].text.push(' ');
    assert!(p.plan().is_err());
    assert_eq!(fs::read(path).unwrap(), input);
}
#[test]
fn unsafe_paths_and_duplicate_outputs_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.json");
    fs::write(&src, b"{}").unwrap();
    for path in [
        "../outside.json",
        "/root.json",
        "data/riverlab/../paper.json",
        "data/riverlab/con.json",
        "data/riverlab/tags\\block.json",
        "data/riverlab/run.mcfunction",
        "data/minecraft/test.json",
        "data/riverlab/recipe/stationery.json",
        "data/riverlab/a.json:metadata.json",
    ] {
        let mut p = example(Target::Java1214);
        p.documents.push(Document::read(path.into(), &src).unwrap());
        assert!(p.plan().is_err(), "{path}")
    }
    let mut p = example(Target::Bedrock1210);
    p.documents
        .push(Document::read("items/a.json".into(), &src).unwrap());
    p.documents
        .push(Document::read("items/a.json/b.json".into(), &src).unwrap());
    assert!(p.plan().is_err());
}
#[test]
fn recipe_rejects_bad_slots_ids_counts_and_order_independent_collisions() {
    let mut p = example(Target::Java264);
    let mut other = p.recipes[0].clone();
    other.ingredients.reverse();
    other.name = "equivalent".into();
    p.recipes.push(other);
    assert!(p.plan().is_err());
    for items in [
        vec![],
        vec!["minecraft:paper".into(); 10],
        vec!["air".into()],
        vec!["minecraft:air".into()],
        vec!["test:../item".into()],
    ] {
        let mut project = example(Target::Bedrock1210);
        project.recipes[0].ingredients = items;
        assert!(project.plan().is_err())
    }
    let mut q = example(Target::Java1214);
    q.recipes[0].count = 0;
    assert!(q.plan().is_err());
}
#[test]
fn unrelated_and_malformed_archives_are_observations_only() {
    let root = tempfile::tempdir().unwrap();
    for (n, member, data) in [
        ("nested", "inner/manifest.json", "{}"),
        ("typo", "pack.mcmeta", "{"),
        ("unsupported", "manifest.json", "{}"),
        (
            "range",
            "pack.mcmeta",
            r#"{"pack":{"description":"range","min_format":[129,1],"max_format":[129,0]}}"#,
        ),
    ] {
        let file = root.path().join(format!("{n}.zip"));
        sample(
            &file,
            &[
                (member, data.as_bytes()),
                ("../ignored.txt", b"no extraction"),
            ],
        );
        let before = fs::read(&file).unwrap();
        let report = pack::review(&file, None, None).unwrap();
        assert_eq!(report["structure"], "needs_review");
        assert!(report["issues"].as_array().unwrap().len() >= 2);
        assert_eq!(report["runtime_verified"], false);
        assert_eq!(before, fs::read(&file).unwrap());
    }
}
#[test]
fn no_overwrite_and_concurrent_destination() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("output.zip");
    let p = example(Target::Java1214);
    assert!(p.build(&root.path().join("bad.mcpack"), false).is_err());
    p.build(&file, true).unwrap();
    assert!(!file.exists());
    std::thread::scope(|s| {
        let a = s.spawn(|| p.build(&file, false));
        let b = s.spawn(|| p.build(&file, false));
        assert_ne!(a.join().unwrap().is_ok(), b.join().unwrap().is_ok());
    });
    assert_eq!(
        pack::review(&file, None, Some(&p)).unwrap()["structure"],
        "checked"
    );
}
