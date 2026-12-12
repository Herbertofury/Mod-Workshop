# Portable library SDK

`mw-library` is the synchronous local service shared by Workshop clients. Run reads, inspection and transfers on a worker thread. Opening a handle starts no worker or network service. Use a separate handle for each configured library.

```rust
use mw_library::{Edit, Library, Source};
use std::path::Path;

fn catalog(root: &Path, original: &Path) -> std::io::Result<()> {
    let library = Library::open(root)?;
    let asset = library.import(original, Source::default())?;
    let edit = Edit {
        expected_revision: Some(asset.revision),
        collections: Some(vec!["Harbor".into()]),
        favorite: Some(true),
        ..Edit::default()
    };
    library.update(&asset.id, edit)?;
    let matches = library.search("collection:harbor favorite:true")?;
    assert!(matches.iter().any(|a| a.id == asset.id));
    library.verify(&asset.id)?;
    Ok(())
}
```

## What to keep

A managed item uses one ordinary file under `Category/Stem [hash]/Original.ext`. For a compound asset, pass an explicit list of authorized sibling paths to `import_bundle`. The files retain their paths relative to the main file's parent. For a model with external buffers or images, a lone model file may be incomplete. The library does not open arbitrary paths mentioned by an untrusted model. Reimport with the required files or use a self-contained original. Catalog references, versions, rights and editable annotations are independent of payload identity. Two receipts for the same complete managed object share the same file. Different dependency sets require distinct folders.

Keep **the entire library including `.modworkshop`** when relocating. Managed files need no drive-letter changes. The `records/*.json` files preserve versioned, checksummed records including source identity, application annotations, edit history and technical observations. The checksums detect accidental corruption. They do not attest the author of an untrusted library. The `index.jsonl` and `index.head` files are disposable. `Library::rebuild` reconstructs search and deduplication from the records. It fails explicitly on corrupt manifests. Keep any pending transaction with the library so it can recover on the next open. A portable catalog is not a backup of lost payloads.

`link` and `index` read existing files in place. Local bindings live in `.modworkshop/links`, separate from project manifests. Linked sources remain externally editable. After moving them, `relink(id, replacement)` requires the previous hash. Use `repair(id, source)` for missing managed files. It never overwrites a different file. `restore(id, path)` writes the exact main file to a fresh path. `link_vault` verifies and links an existing `workshop-core` vault original in place. `Asset::original_receipt` returns the core record projection. `attach_derivative` records a finished output against a checked original and explicit target, version, recipe and quality notes. It does not itself perform a conversion.

## Search and annotations

Combine terms with spaces. Use double quotes for phrases and a minus sign for exclusions. Examples include `"rough stone" -format:jpg`, `tag:"warm light" width:>=1024`, and `site:ambientcg license:cc0 favorite:true`. Other fields include `name`, `author`, `game`, `franchise`, `category`, `rating`, `project`, `collection`, `commercial`, `redistributable`, `free`, `linked`, `id`, `sha256`, `size` in bytes, `height`, `channels`, `meshes`, `triangles`, `vertices`, `bones` and `animations`. Unknown permissions do not match affirmative filters. Use `save_search` and `smart_collections` for reusable queries. `similar` ranks byte identity, shared listings and common tags. No embedding model runs. `undo` and `redo` cover personal annotations. Project usage history remains independent. Use `expected_revision` to detect stale edits.

For related-term ranking, identical file matches, offline evidence and per-tag review, use the [intelligence commands](intelligence.md). The local API and MCP expose `semantic_search`, `related_assets`, `suggest_metadata` and `apply_metadata`. Only the last of these changes a record and requires edit scope.

## Acquisition and containment

Provide public listing fields in `Source`. Leave unavailable values empty, keep `Rights` fields unknown until verified, and label evidence explicitly. Never pass secret data to this API. It strips recognized signed query fields and sensitive extra-field keys as an additional precaution. Use `with_mature(true)` only in an explicitly authorized private view. New handles hide such records, and packaging excludes them.

A checked ZIP is scanned and streamed through CRC and SHA-256 checks. The inventory preserves member names and digests. `preview_path` can supply a bounded image derivative. Use `extract` only for an explicit request into a new folder. Multi-disk, ZIP64, encrypted, nested, active, ambiguous or over-budget archives require separate review. Limits are 16,384 entries, 32 MiB central directory, 2 GiB per file, 8 GiB expanded, and 500-fold expansion for members over 1 MiB. These are intake budgets. They do not limit catalog search. No downloaded program or script is invoked. No file-type checks constitute a sandbox. Use trusted library roots and do not let an unrelated writer modify them during operations.

Technical inspection includes common image headers, DDS, WAV, TrueType/OpenType, OBJ and glTF 2.0 JSON or binary metadata. glTF counts and bounds are accessor observations, not scene-space measurements or runtime proof. Unreadable local metadata is labeled rather than guessed. Unsupported formats have identity only.

## Technical observations and previews

Read `Asset.technical` for file-derived observations. A missing value means unknown. Incomplete scans are marked explicitly. An inspection error on a local original keeps the bytes restorable and prevents project packaging. Embedded author, license and usage declarations never grant distribution permissions automatically.

| Source | Observations and limits |
| --- | --- |
| OBJ, STL, PLY, FBX | Local bounds, counts, face topology and available vertex attributes. `preview_vertices` returns triangle positions, flat normals and RGB in source coordinates for inputs up to 96 MiB and 3 million output vertices. Fan triangulation can approximate concave polygons. Rig deformation, material shading and FBX node transforms are outside this preview. |
| glTF, GLB, VRM, BVH | Declared mesh, skin, joint, expression, clip and timing data. A clip's sampled key count sums sampler inputs. BVH times reflect the header. VRM 0.x and 1.0 declarations remain separate from source rights. |
| Blender | Plain, gzip and Zstandard block counts, available frame range and embedded thumbnail. `preview_path` returns a vertically corrected PNG when present. Scans stop at 256 MiB decoded or one million blocks. No Blender executable, linked file or text block is executed. |
| USD | Text declarations and simple asset references, or a range-checked USDC section table. Binary counts describe crate records. The reader does not resolve binary references or compose layers. |
| TextureCraft and PhotoCraft | Checked native ZIP inventory and recognized document manifests. Use `embedded_mesh` for a verified self-contained TextureCraft mesh and `preview_path` for an embedded PhotoCraft preview. No arbitrary extraction is required. |
| Audio and video | Declared tracks and available timing, dimensions, channels, rates and codec tags across WAV, FLAC, AIFF, Vorbis, Opus, MP3, AAC, MP4, MOV, AVI and Matroska. An Opus duration excludes pre-skip. ISO media track declarations can differ from the decoded audio layout. |
| Sprites and layered images | GIF, animated WebP, APNG and Aseprite timing. Up to 512 individual delays are retained alongside totals. PSD and PSB inspection covers header dimensions and channel depth. |

Format references include the [Blender block layout](https://github.com/blender/blender/blob/main/source/blender/blenloader_core/BLO_core_bhead.hh), [OpenUSD crate reader](https://github.com/PixarAnimationStudios/OpenUSD/blob/dev/pxr/usd/sdf/crateFile.cpp), [VRM specification](https://github.com/vrm-c/vrm-specification), [Opus encapsulation](https://www.rfc-editor.org/rfc/rfc7845), [Matroska elements](https://www.matroska.org/technical/elements.html), [Aseprite specification](https://github.com/aseprite/aseprite/blob/main/docs/ase-file-specs.md) and [PNG animation controls](https://www.w3.org/TR/png-3/).

## Project use

For an application or agent, start with the [project SDK](project-sdk.md). `mw_sdk::projects` adds explicit companion import, selection review, dependency and public metadata checks, manifest hashes, attribution preview, scoped usage and standalone package checks. Use independent grants for imports (`--import-from`), project reads (`--projects-from`) and creation (`--export-to`). The [local recovery command](project-sdk.md#recover-missing-project-files) can restore missing bytes for an existing receipt from a separately verified package.

Use `plan_reference(ids, project)` for a private reference and `plan_export(ids, project)` for a deployable package. Both resolve the selected receipts and verify their files. Neither writes a project or changes usage records. The returned `ProjectManifest::credits()` produces the exact text used for `CREDITS.txt`.

For a scoped export, pass a policy function to `export_checked(ids, destination, project, reference, check)`. The library applies its existing rules, passes the immutable manifest to the function once and publishes that same manifest only on success. Reject with an I/O error to leave the destination and usage records untouched. Each copied file is verified against its reviewed digest. A later edit to a linked source can invalidate an existing private reference, so resolve again when opening it.

To inspect an already packaged file independently, call `mw_library::inspect_asset_file(path)`. This applies the technical parser and active content checks without opening a catalog. Validate that the path belongs to the package and compare the recorded byte length and digest separately. Check `inspection_error`, `unresolved_references` and the declared `dependencies` array before accepting a model. A missing observation means the parser could not establish that fact.

`reference(ids, destination, project)` writes a private `assets.json` and credits without copying bytes. `resolve` checks it against the local library, including dependencies. `export` writes a new project folder. Both publication paths record project usage. Distribution requires recorded CC0 or explicit redistribution with supporting evidence and no outstanding restrictions. Unknown rights, missing declared dependencies and malformed inspected files block packaging. The application cannot certify legal rights, runtime behavior or terms of every package member. Review source licenses and archive contents before distributing. Only explicit selection and listed dependencies ship. No private notes, filesystem bindings, browser data, download requests or personal collections enter project records.

## Saved items, collections and creators

The library broker's `collections` method returns `collection_count` and `smart_count` with empty lists by default. Start `mw library mcp --allow-collections` or run `mw library call collections --allow-collections` to read personal collection names and saved queries from the selected local library. Records with embedded links or unsafe text stay hidden even with this grant, so counts can exceed returned rows. This read grant is independent of edits, local agent bookmarks and synced accounts. It does not open any account partition.

`mw_library::follows::Store` is a local account partition. Choose a public provider ID and a stable opaque label. Use `local` and `default` for general offline bookmarks. Each saved item has a stable provider ID, its original display title, a cleaned public page URL when available and optional collection labels. Links do not download assets or grant reuse rights.

```rust
use mw_library::follows::{Entry, Kind, Store};
use std::path::Path;

fn remember(root: &Path) -> std::io::Result<()> {
    let store = Store::open(root, "local", "default")?;
    let record = store.save_merged(Entry {
        kind: Kind::Creator,
        id: "kenney".into(),
        title: "Kenney".into(),
        url: "https://kenney.nl/".into(),
        collections: vec!["Game art".into()],
    })?;
    assert!(record.saved);
    let edited = store.set_collection(
        Kind::Creator, "kenney", record.revision, "Reference", true,
    )?;
    assert!(edited.entry.collections.iter().any(|name| name == "Reference"));
    Ok(())
}
```

Use `save_merged` when a new save may race another editor. It keeps existing labels, title and URL and fills missing metadata. Use `save` to replace the entry. To remove a single label, pass `false` to `set_collection` with the latest revision. The record remains saved. The operation preserves unrelated labels, provider state and any pending review. A stale revision fails without committing. Reload the item and show the updated list before retrying. Repeating a membership choice leaves the revision unchanged. Each item supports up to 256 labels.

Pass complete remote results to `snapshot` or a single complete category to `snapshot_kind`. Use `delta` for partial pages. Missing entries in a full refresh create a review when they were previously present remotely. They stay saved until the user accepts their removal. `list` includes retained unsaved entries. Filter on `saved` for the normal view and `pending` for outstanding local choices. `review` returns conflicting versions. Use `resolve_if` with the displayed revision and one of `KeepLocal`, `AcceptRemote` or `PreserveBoth`. `alternatives` exposes retained metadata variants. These operations do not change website accounts.

The service uses file locks, checksummed JSON and atomic replacement in `.modworkshop/follows`. A hash of the provider and label selects the partition. File contents remain readable to anyone with filesystem access. Keep these private files and any `export` private. Import requires the same provider and label. A damaged partition fails closed and retains the existing bytes. Recover a verified export into a fresh library to inspect it before replacing anything. The account budget is 100,000 records and 32 MiB of serialized metadata.

`mw_sdk::hf::status` asks the installed official Hugging Face client for its current sign-in state. `mw_sdk::hf::sync` can also read a specified public name without a login. It uses anonymous read-only endpoints for [public likes](https://huggingface.co/docs/huggingface_hub/en/package_reference/hf_api#huggingface_hub.HfApi.list_liked_repos), [owned public collections](https://huggingface.co/docs/huggingface_hub/en/package_reference/hf_api#huggingface_hub.HfApi.list_collections) and [followed users](https://huggingface.co/docs/huggingface_hub/en/package_reference/hf_api#huggingface_hub.HfApi.list_user_following). A collection membership is attached to a liked repository only when both appear in the public response. Partial results use additions only. Check `complete` and `notes` before treating a pull as comprehensive.

## Account readiness

Use `mw library call account_status --allow-account-status` for the coarse [GitHub connection state](account-sync.md). In an MCP session grant `--allow-account-status` at launch, then call `account_status` with `{}`. A response contains only `provider`, `ready`, `state` and `next_step`. The check can contact GitHub. An agent cannot supply a profile, view the login, change a shared account, pull personal subscriptions or submit social actions. No other grant implies this opt-in.

## Agent bookmarks

Agent bookmarks use a separate local list. The broker cannot select a provider account or account label for these operations. It does not read the normal local saves, personal collections, synced public likes or follows, or browser history. A listing is a reference only. No operation here contacts the site or establishes ownership, availability or rights.

The default session cannot read or change this list. Grant `--allow-saved` for reading. Changes also need `--allow-edit`, which independently enables personal asset metadata edits. Use both only when that broader scope is appropriate. In an MCP client set these flags on `mw library mcp` when launching the session. Check `scope` and read `mw library schema` to see the available operations.

| Method | Input | Behavior |
| --- | --- | --- |
| `saved_list` | Optional `query`, `offset`, `limit` | Returns active entries, total and next offset. Request 1 to 200 at a time, default 24. |
| `save` | `url` | Adds or reactivates the exact supported public reference. Repeated saves return the same ID. |
| `unsave` | `id` from the list | Removes the active bookmark from view and preserves its local removal history. |

Use official, publicly shareable HTTPS listing pages. Supported shapes include the [manual public references](source-integrations.md) plus Poly Haven, ambientCG, 3DAssets.dev, Kitbitz and Kitpile item pages. Use the path form such as `https://ambientcg.com/a/Rock001`. The validator excludes query strings, fragments, percent escapes, sign-in and direct delivery routes, unsupported hosts, recognized sensitive labels and private providers. It checks the address offline. The caller must still ensure the linked page is public. Only the provider and last path component determine the display title. The stable ID is the SHA-256 of the validated URL without its trailing slash. Custom account, title or collection fields are rejected.

```powershell
mw library call scope --allow-saved
mw library call saved_list --allow-saved
mw library call save '{"url":"https://polyhaven.com/a/forest_ground_01"}' --allow-saved --allow-edit
mw library call saved_list '{"query":"forest"}' --allow-saved
```

To remove one after inspection, enter its returned ID.

```powershell
$bookmark = Read-Host 'Paste the agent bookmark ID to remove'
$arg = @{id=$bookmark} | ConvertTo-Json -Compress
mw library call unsave $arg --allow-saved --allow-edit
```

The local `agent-public-links-v1` partition is reserved for this list. Use `mw_sdk::broker::bookmarks::list` for a human review view and `broker::execute` with an explicit `Scope` for agent calls. The list fails closed if a record contains synced state, an unexpected identity, a custom title or an extra collection. `Scope` limits broker methods only. An application running with direct filesystem or shell access still needs an appropriate operating-system boundary.

## Verification

Run `cargo test -p mw-library` for concurrent handles, deduplication, relocation, journal recovery, corruption handling, archive refusal and extraction, linked repair, technical observations, edits, project rights and reference/packaging tests. `cargo test -p mw-library --test throughput -- --ignored --nocapture` runs a repeatable synthetic timing diagnostic. It compares all result IDs and the rebuilt catalog. It does not establish large-library or competitor parity.

[Library and vault requirements](../spec/MASTER-SPEC.md#r-0084-universal-non-destructive-asset-vault-first-class-product) · [Asset Library](wiki/Asset-Library.md) · [Asset Discovery](wiki/Asset-Discovery.md)
