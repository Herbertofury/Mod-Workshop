# Shared asset projects

Use a reference during development to give several projects the same verified originals. Each project stores only `assets.json` and `CREDITS.txt`. A package adds the selected files and their registered dependencies under `assets/<asset-id>/`. A recipient can check that package offline without opening a library.

## Review a selection

When a local model needs other files, select each companion relative to the model's directory. An existing complete receipt can skip this step.

```powershell
mw library --root "D:\Art Library" import "D:\Incoming\Pier\Pier.gltf" --dependency Pier.bin --dependency textures/wood.png
```

This creates one managed record with the selected companions. No folder scan occurs. `--link` supports single files only. Keep unknown redistribution terms private. If a partial import already exists, reimport with all the selected files and use the complete receipt's ID. The old receipt stays available.

These examples use PowerShell. Set `$library` to your authorized library, `$projects` to an existing project parent outside that library and `$ids` to the selected master IDs from `mw library search`. A project name identifies a fresh child directory.

```powershell
$library = "D:\Art Library"
$projects = "D:\Projects"
$ids = @("FIRST_ASSET_ID", "SECOND_ASSET_ID")
$review = mw project --root $library review Harbor @ids | ConvertFrom-Json
$review.items
mw project --root $library credits @ids
```

Review inspects local receipts and file hashes without recording project usage. Repeated IDs are combined. The report shows distinct content hashes, files, bytes, dependency counts, attribution flags and issue codes. The selected payload size estimates bytes for packaging. A reference carries zero payload files. A failed check for an unknown or unavailable ID reveals no private record.

* `reference_ready` means every selected input and projected credit passed the dependency and metadata checks. Unknown redistribution terms may still allow an internal reference.
* `package_ready` also requires the library's existing distribution policy. A manually entered license label alone grants no permission. Check the original license and required credits for your use.
* `reference_sha256` and `package_sha256` pin the exact UTF-8 `assets.json` for that mode, selection and project name. `credits_sha256` pins the exact generated credits. Save fingerprints outside the project when you need to compare an incoming copy with your reviewed version.

## Reuse the originals

```powershell
if (-not $review.reference_ready) { throw "Resolve the reported issues first" }
$dir = Join-Path $projects Harbor
mw library --root $library export $dir --project Harbor --reference --fingerprint $review.reference_sha256 @ids
mw project --root $library check $dir --fingerprint $review.reference_sha256
mw library --root $library resolve-project (Join-Path $dir assets.json)
mw project --root $library usage ($ids[0]) --projects-from $projects
```

Repeat the review and reference commands with a second project name and fresh directory. `resolve-project` verifies each live receipt and returns the current local paths. It never duplicates the source files. If a linked original moves, use the existing `mw library relink` with the byte-identical replacement before checking again.

Usage returns the count of distinct project labels recorded in the library. A label can be manually entered or stale. Supply `--projects-from` to check the corresponding child folders. Only a verified project with a matching name and asset ID appears in `verified`. This lookup uses stored names and never crawls unrelated projects. The older export command allows the folder name to differ from the project. Check those folders directly with `mw project check`.

## Package and verify

```powershell
$release = mw project --root $library review HarborRelease @ids | ConvertFrom-Json
if (-not $release.package_ready) { throw "Check dependency and license evidence" }
$out = Join-Path $projects HarborRelease
mw library --root $library export $out --project HarborRelease --fingerprint $release.package_sha256 @ids
mw project --root $library check $out --fingerprint $release.package_sha256
mw project check $out --portable --fingerprint $release.package_sha256
```

Workshop writes a fresh folder after validating the exact planned manifest. An existing destination or a changed fingerprint stops publication. The transaction records usage after publication. If usage tracking reports a failure, inspect the new folder before retrying. No upload, purchase, login or remote license lookup occurs.

The checker compares exact filenames, sizes, SHA-256 digests and regenerated credits. It rejects unknown manifest keys, duplicate or unsafe paths, links, extra files and missing dependency files. It follows declared references through glTF, text USD layers and simple Wavefront OBJ → MTL → texture chains inside the explicit selection. Material map commands with options or external paths require separate handling. FBX supports explicitly selected image companions. The geometry reader cannot establish whether an FBX has additional texture references. Binary USD references likewise need manual review. The checker covers standalone asset folders. Whole game builds and additional scene or app documents require their own validators.

`--portable` checks the bytes against the package and the optional trusted fingerprint. It reports `matched_library: false`. Without a separately trusted fingerprint, a coherent replacement package can pass internal consistency checks. Use a library-backed check to compare current source receipts and distribution decisions. No mode can establish rights from a hash or inspect every embedded comment, texture, script or metadata field in every authoring format. Inspect the actual files you choose to distribute.

## Recover missing project files

Keep the package fingerprint separately from the package. For the same library and a selected existing ID, review the proposed action before restoring anything.

```powershell
$id = $ids[0]
$pin = $release.package_sha256
mw project --root $library recover $out $id --fingerprint $pin
```

* `repair` restores only missing managed files and companions at their original library locations. Each existing file must match its recorded digest. The tool stops on a conflict.
* `relink` points a missing linked item at its byte-identical file inside this package. Keep that package in place. To use a different authorized copy, use `mw library relink` with the same asset ID and exact replacement file.
* `unchanged` confirms an already valid record. Repeating a successful recovery changes nothing.

If the proposed action and destination match your intent, apply it explicitly and verify the result.

```powershell
mw project --root $library recover $out $id --fingerprint $pin --apply
mw library --root $library verify $id
mw preview --root $library capture $id
mw preview --root $library latest $id
```

Recover each affected ID individually. The command checks the full package offline and compares the selected entry with its existing public receipt. It leaves unrelated missing library items alone. After all affected IDs are verified, run the library-backed project check again. A package excludes personal data, link bindings and the private library catalog. Retain your own backups of these. Recovery cannot reconstruct a missing catalog record. A reference alone has no asset bytes to restore. The Rust function `projects::recover(lib, folder, id, pin, apply)` supports these same checks. This operation is absent from the agent broker.

## CLI, JSON and stdio

Discover the live tools with `mw library schema` or `tools/list`. Run one-shot calls with `mw library --root LIBRARY call METHOD JSON` or keep a client-owned `mw library --root LIBRARY mcp` process open. Close stdin when finished.

| Method | Arguments | Grant |
| --- | --- | --- |
| `project_review` | `project` and `ids` | Library read |
| `project_credits` | `ids` | Library read |
| `project_usage` | `id` | Counts by default. Verified matches require `--projects-from FOLDER` |
| `collections` | Empty object | Counts by default. Personal names and saved queries require `--allow-collections` |
| `import` | `path` and optional array `dependencies` relative to its parent | `--import-from FOLDER` |
| `project_check` | `project` and optional `fingerprint` | `--projects-from FOLDER` |
| `reference` | `project`, `ids` and optional `fingerprint` | `--export-to FOLDER` |
| `export` | `project`, `ids` and optional `fingerprint` | `--export-to FOLDER` |

The folder grants are independent. Use a simple child name with letters, numbers, underscores or hyphens for agent project operations. Caller-provided absolute paths, extra arguments and traversal components are rejected. The scope report discloses grant flags only. The write receipt preserves the manifest path for local handoff.

```powershell
$argsJson = @{project="Harbor"; ids=$ids} | ConvertTo-Json -Compress
mw library --root $library call project_review $argsJson
mw library --root $library mcp --projects-from $projects
```

Selections accept up to 1,024 IDs, 16,384 files and 32 MiB per metadata document. Projects expose the public creator, source, version, license, approved listing and license links, explicit file identities, dependency receipts and attribution. Personal notes, custom fields, collections, raw transfer details, private annotations and unrelated assets are excluded. Unrecognized or private source links require review before publication. Existing broker file handoffs keep the authorized local path. A redacted result is a client view and should never replace a library receipt.

## Rust SDK

```rust
use mw_sdk::{library::Library, projects};
use std::path::Path;

fn link(
    lib: &Library,
    ids: &[String],
    parent: &Path,
) -> mw_sdk::Result<projects::Check> {
    let plan = projects::review(lib, "Harbor", ids)?;
    let pin = plan.reference_sha256.as_deref().ok_or("Review the selection")?;
    let dir = parent.join("Harbor");
    projects::publish(lib, ids, &dir, "Harbor", true, Some(pin))?;
    projects::check(Some(lib), &dir, Some(pin))
}
```

Use `projects::import_bundle(lib, main, source, &companion_names)` to register a model and its selected relative dependencies. Use `projects::credits(lib, ids)` for preview, `projects::usage(lib, id, Some(parent))` for verified consumers and `projects::check(None, folder, Some(pin))` on a recipient system. These calls perform blocking local I/O. Run them on a worker when integrating a desktop application.

## Verification

Run `cargo test --locked -p mw-sdk --test projects` and `cargo test --locked -p mw --test projects` with a temporary directory inside the workspace. Set `MW_TEST_PROJECT_CLI` to an installed executable to test that exact release. The tests create synthetic originals and two independent consumers, compare CLI, one-shot JSON and actual stdio calls, exercise separate folder grants, check exact credits and pins, and reject missing dependencies, changed payloads, extra files and unsafe metadata. They also move generated files out of reach, reject conflicts, recover missing managed files, reconnect a missing link to its packaged copy and verify matching preview pixels and hashes.

On the Windows test host, Hyperfine 2.0.0 ran `mw library verify` against a generated 512-triangle GLB before and after broker changes. Parsed responses were identical. With both executables addressed by absolute path, two warmups and ten runs each, medians were 9.96 and 9.61 ms and means were 9.90 and 10.00 ms. This is a startup-inclusive check on one fixture. A preliminary run using different path lookup methods gave 13.31 and 15.97 ms medians. Local timing data lives in `target/project-qa/verify-absolute.json` and `target/project-qa/verify.json`.
