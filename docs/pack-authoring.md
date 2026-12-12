# Author an original crafting pack

Use `mw pack` to create a local Minecraft Java data pack or Bedrock behavior pack. The native Rust commands read only the files you name, keep each project revision separate and never open a game, install a pack, contact a marketplace or extract an archive. Run in an empty project directory. All paths below are relative to that directory.

## Build a Java data pack

```sh
mw pack targets
mw pack init --target java-26.4 --namespace riverlab --title "River Lab" --out start.json
mw pack recipe start.json stationery --ingredient minecraft:stick --ingredient minecraft:string --result minecraft:paper --count 2 --out paper.json
mw pack check paper.json
mw pack build paper.json river.zip --dry-run
mw pack build paper.json river.zip
mw pack review river.zip --project paper.json --strict
```

This example defines an original shapeless recipe that consumes one stick and one string and returns two sheets of paper. Repeat `--ingredient` once per occupied slot. The generated recipe is `data/riverlab/recipe/stationery.json`. Only the native recipe and root `pack.mcmeta` enter this archive. The source JSON and Workshop executable stay outside the release.

## Build the Bedrock version

```sh
mw pack init --target bedrock-1.21.0 --namespace riverlab --title "River Lab" --out bedrock.json
mw pack recipe bedrock.json stationery --ingredient minecraft:stick --ingredient minecraft:string --result minecraft:paper --count 2 --out behavior.json
mw pack build behavior.json river.mcpack
mw pack review river.mcpack --target bedrock-1.21.0 --project behavior.json --strict
```

The behavior pack contains `manifest.json` and `recipes/stationery.json`. Use a distinct, stable namespace for each independent project. The namespace determines the header and module UUIDs using two different UUIDv5 names. Reusing the same namespace retains the same pack identity across machines, versions and title changes. Edit the source's three-integer `version` and save a new revision when updating a released behavior pack. Defaults are `[1,0,0]`. Review all identifiers and item limits against your actual target registry.

## Add author-written files

Keep the prior revision and supply a new `--out` path for every edit. Both examples below operate on Java projects. Create `supplies.json` as a UTF-8 JSON object.

```json
{
  "replace": false,
  "values": ["minecraft:paper", "minecraft:string"]
}
```

```sh
mw pack document paper.json data/riverlab/tags/item/supplies.json supplies.json --out tagged.json
mw pack build tagged.json tagged.zip
mw pack review tagged.zip --project tagged.json --strict
mw pack review tagged.zip --project paper.json
```

The last command reports the added member. A document stores its exact original UTF-8 bytes as text with a SHA-256 checksum. Editing the outside file later will not change the project. To update a captured document, use the prior source revision and import the new bytes into a fresh project. Keep the original source, rights and credits in your own project history. Only include documents you are authorized to distribute.

- Java files must be under `data/<project namespace>/`. Bedrock allows JSON under `items`, `recipes`, `entities`, `blocks`, `features`, `feature_rules`, `spawn_rules`, `loot_tables`, `trading` and `biomes`.
- Use lowercase resource names and forward slashes. The `minecraft` namespace is reserved for referenced game identifiers. The command refuses duplicate output paths, conflicting generated shapeless recipes, invalid item references, empty packs, changed document digests, linked input paths and existing output names.
- The source reader accepts up to 16 MiB per JSON source, including the complete saved project. This scope supports UTF-8 JSON data. Binary resources, executable scripts, mod loaders, in-game testing and marketplace installation require separate workflows.

## What the checks establish

`mw pack check` describes a project without writing it. `--dry-run` on an edit or build reports the proposed files. A build reopens every member and compares the bytes before publishing the new output. It returns the shared artifact fingerprint. A review checks archive path findings, root manifest identity and supported format fields. Supplying `--project` also compares the expected bytes, missing members and additional files. Supplying `--strict` produces a nonzero exit code for reported concerns. Inspect the JSON `issues`, `different_files` and `structure` fields. A structurally checked file still has `runtime_verified: false`. Native document checks cover JSON shape and byte identity. They do not establish game semantics, content rights or compatibility of arbitrary custom behavior.

| Target | Format source |
|---|---|
| `java-1.21.4` | [Java 1.21.4 data pack 61](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-4), [singular recipe directory](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21), [ingredient syntax](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-2) |
| `java-26.4` | [Java 26.4 data pack 129.0](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4), [explicit minimum and maximum formats](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-9) |
| `bedrock-1.21.0` | [Bedrock v2 behavior pack manifest](https://learn.microsoft.com/en-us/minecraft/creator/documents/comprehensivepackcontents?view=minecraft-bedrock-stable), [shapeless recipe with format 1.12](https://learn.microsoft.com/en-us/minecraft/creator/reference/content/recipereference/examples/recipedefinitions/recipe_shapeless?view=minecraft-bedrock-stable). The manifest declares a minimum engine version of 1.21.0. |

The [core tests](../crates/workshop-core/tests/packs.rs) and [CLI workflows](../apps/cli/tests/pack.rs) ran on Windows. Run `cargo test --locked -p workshop-core --test packs -p mw --test pack`. Set `MW_TEST_PACK_CLI` to an absolute installed executable path to repeat the subprocess tests there. The independent ZIP check covered the three target archives, identical subsequent builds, integrity checks, expected recipe JSON and Bedrock UUIDs. No actual client or server ran during these pack checks. Enderloom retains responsibility for managed instances, launches and conversion. [R-0115 and R-0126](../spec/EXECUTION-PLAN.json) remain in progress.
