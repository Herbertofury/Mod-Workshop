# Find related assets and review suggestions

Use `mw ai` with an existing library. Search and suggestion generation work offline in Rust without an account, a downloaded model or a running service. The selected library is the default. To use another existing library for one command, add `--root` after `ai`. These commands return JSON. Keep it local because hits include full permitted asset records, including your annotations.

## Find an existing copy first

```powershell
$page = mw ai search woodland --limit 24 | ConvertFrom-Json
$page.hits | ForEach-Object {
    [pscustomobject]@{ Name = $_.asset.name; ID = $_.asset.id; Score = $_.score; Why = $_.reasons -join ', ' }
}
mw ai search woodland --filter 'format:png commercial:true' --limit 12
```

Read `total`, then pass `next_offset` as `--offset` until it is null. The filter uses [library search fields](library-sdk.md). Unknown commercial permissions do not pass an affirmative filter. Relevance cannot establish ownership or reuse rights. For a chosen record, compare other holdings before downloading anything.

```powershell
$id = Read-Host 'Paste the chosen asset ID'
mw ai similar $id --limit 12
```

An identical recorded master SHA-256 gets score 1. Different receipts remain separate. Matching provider and source IDs raise the ranking but do not establish that files, variants, rights or dependencies match. Compare the actual source records and use the library verification operation before reusing a file.

The default search uses weighted labels, measured media properties, related concepts and normalized term frequencies. For example, `woodland` can find a pine or oak. For short queries the ranker can also connect recurring labels from at least two distinct master hashes. Each hit explains its strongest matches. Scores compare the strength of matches within a single query. The concept vocabulary is mostly English and can miss unfamiliar terms.

## Review before writing

From an existing project scratch directory, create a fresh proposal. All output examples use new filenames. Existing files, linked ancestors, Windows reparse points and paths under `.modworkshop` are refused.

```powershell
$p = mw ai suggest $id --out review-1.json | ConvertFrom-Json
$p | Format-List id,revision,sha256,tags,description,evidence,model,fingerprint
```

Inspect the tags, each reason and the proposed description. The command verifies the original and its dependencies. It can suggest orientation, dimensions, clip duration, rig or mesh labels from measured properties, plus source and title concepts. It can sample color and transparency from eligible PNG, JPEG, WebP, BMP and TGA images up to 12 MiB and 4,096 pixels on either side. A sampled color is an estimate. If no change is appropriate, stop here.

To accept one displayed tag, choose it exactly and use the fingerprint from the reviewed output. Repeat `--tag` for more. Add `--description` only if you want the proposed text saved in an empty `workshop.description` personal field. A description can also be accepted on its own.

```powershell
$tag = Read-Host 'Paste the exact tag you approve'
mw ai apply $id --proposal review-1.json --fingerprint $p.fingerprint --tag $tag
```

A changed revision, altered file, missing dependency, unreviewed tag, duplicate selection or conflicting description stops the edit. The SDK rechecks deterministic proposals. Local model drafts use the exact reviewed file and do not run inference again on apply. Fingerprints detect mismatches and are not signatures. Review only trusted proposals and keep the expected fingerprint separate from any subsequently supplied file. The library stores the chosen personal metadata in one revision. Original bytes, publisher metadata and licensing observations stay unchanged. The SDK's `Library::undo` or the scoped [broker](library-sdk.md) `undo` operation can reverse the latest personal metadata edit.

## Optional snapshots

```powershell
mw ai index --out search-1.json
mw ai search woodland --index search-1.json
mw ai index --reuse search-1.json --out search-2.json
```

A changed, added or removed record invalidates the old snapshot for searches. Rebuild to a new file and use `--reuse` to retain unchanged rows. Each entry binds the revision, master hash, searchable fields and technical observations. A separate SHA-256 covers the index. The file contains record IDs, word hashes, weights and optional vectors. These derived data may disclose information even without raw names, notes or asset bytes. Keep snapshots private. The CLI limits snapshots to 256 MiB and proposals to 128 KiB. It reports a failure instead of silently dropping rows. Direct search remains available without a snapshot. Both paths currently inspect the full visible catalog in memory on each invocation.

## Optional local inference

Use only a locally trusted Ollama service that you operate. The [local-only setting](https://docs.ollama.com/faq) must be active when that service starts. The production client uses only `http://127.0.0.1:11434`, bypasses proxy settings and refuses redirects. The service must report cloud disabled through [its status API](https://github.com/ollama/ollama/blob/main/api/client.go). Services missing this signal are rejected. Workshop does not start your service, pull or modify models, authenticate, fall back to a cloud backend or select a model automatically.

```powershell
mw ai models
```

The list uses [local model metadata](https://docs.ollama.com/api/tags). When you explicitly choose a name, the client checks the installation, digest and [declared capabilities](https://docs.ollama.com/api-reference/show-model-details). Confirm resource headroom and the exact model terms first. These operations can load model weights and occupy memory. If your installation has no suitable local model, the offline commands above still work.

```powershell
$embed = Read-Host 'Exact installed embedding model name with tag'
mw ai index --model $embed --out vectors-1.json
mw ai search woodland --index vectors-1.json --model $embed
mw ai similar $id --index vectors-1.json
$writer = Read-Host 'Exact installed completion model name with tag'
mw ai suggest $id --model $writer --out model-review-1.json
```

Indexing uses the [embedding endpoint](https://docs.ollama.com/api/embed) in batches of up to 16. It sends bounded source title and tag words, category, format and measured labels. An untitled file contributes known concepts from its name. User-edited display names, personal tags and fields, notes, raw descriptions, creator details, file paths and file bytes are excluded from the prompt. Only general records are eligible, even if an SDK caller opened a broader library view. Review source labels before enabling inference. Never put account or private information in public labels or queries.

An embedding query sends its normalized text only after the caller supplies the matching model. Results combine 65% nonnegative vector similarity and 35% local term similarity before identity signals. Similarity by ID reads stored vectors without contacting Ollama. A changed model digest requires a fresh index. The [generation endpoint](https://docs.ollama.com/api/generate) requests a [structured draft](https://docs.ollama.com/capabilities/structured-outputs). Treat the response as unverified wording. No code executes from a draft. Never use a generated claim as rights evidence.

## Agent access through the shared broker

`mw library schema` lists the same tools the stdio MCP server advertises. These calls use the Rust ranker and deterministic review path. They accept no model names, snapshot paths or proposal files. Neither a permission grant nor a request can turn on external inference through these methods.

| Tool | Arguments | Result |
| --- | --- | --- |
| `semantic_search` | `query`, optional `filter`, `offset`, `limit` | Ranked hits with asset records, score and reasons |
| `related_assets` | `id`, optional `filter`, `offset`, `limit` | Related holdings including equal-content receipts |
| `suggest_metadata` | `id` | Verified proposal with evidence, revision and fingerprint |
| `apply_metadata` | `id`, reviewed `fingerprint`, selected `tags` or `description: true` | A revision and accepted choices. Requires `--allow-edit`. |

The standard page size is 24. Request 1 to 200 per page and follow `next_offset` to the end. Check `scope` before an edit. A caller with edit scope can write annotations. Require the human's actual selection when preparing a request on their behalf.

```powershell
mw library call semantic_search '{"query":"woodland","limit":12}'
$asset = @{id = $id} | ConvertTo-Json -Compress
mw library call related_assets $asset
$review = mw library call suggest_metadata $asset | ConvertFrom-Json
$review | Format-List id,revision,tags,description,evidence,fingerprint
```

After review, approve only a listed tag.

```powershell
$approved = Read-Host 'Paste the reviewed tag to save'
$edit = @{id=$id; fingerprint=$review.fingerprint; tags=@($approved)} | ConvertTo-Json -Compress
mw library call apply_metadata $edit --allow-edit
```

Use the [separate agent bookmark grant](library-sdk.md#agent-bookmarks) for public listings. Model access, asset editing and bookmark visibility are independent decisions.

## SDK and evidence

Use `mw_sdk::intelligence::{search, similar, find, suggest, apply_review, Index}` with an existing `Library` on a worker thread. `Find::Query` and `Find::Similar` support `Options` for pagination and filtering. `Index::build` returns a snapshot and reuse counts. `Index::find` verifies that snapshot against the current library. Supplying a model to `propose` or `Index::build` is an explicit local-inference request.

The [SDK tests](../crates/sdk/tests/intelligence.rs), [CLI tests](../apps/cli/tests/intelligence.rs) and [stdio tests](../apps/cli/tests/agent_review.rs) use generated files. The CLI and stdio returned the same offline search, related-asset and proposal payloads. On Windows the tests covered exact copies under distinct IDs, repeatable matching, terms learned across distinct files, filters, private exclusions, changed linked masters, selective edits, undo, index reuse and rejection of altered reviews. A separate manual test started the installed Ollama executable with cloud disabled, a temporary home, empty model directory and an unused loopback port. It checked status, read an empty inventory, stopped its own child process and verified the port closed. No production model inference was performed. The installed model exceeded available GPU memory. The embedding and completion paths have structural tests and still need end-to-end qualification with compatible weights.

```powershell
cargo test --locked --offline -p mw-sdk --lib intelligence
cargo test --locked --offline -p mw-sdk -p mw --test intelligence --test agent_review
```

The optional isolated transport check requires explicit selection of an installed executable. Use a private, disposable temporary directory.

```powershell
$env:MW_TEST_OLLAMA_EXE = (Get-Command ollama.exe).Source
cargo test --locked --offline -p mw-sdk --lib isolated_ollama_inventory -- --ignored
```

### Windows search comparison, 12 December 2026

Two release CLI builds used the browser feature, the same 4,096 generated OBJ records and the same 1,648,296-byte local snapshot. The query was `mw ai search woodland --offset 24 --limit 20` with or without `--index`. Both builds returned 512 matches, 20 records and next offset 44 with identical page output. Hyperfine used direct process launches with two warmups and ten measured runs in each command order. Each median combines 20 starts per build and search mode.

| Search mode | Earlier build | Typed JSON snapshot reader |
| --- | ---: | ---: |
| Without snapshot | 67.580 ms | 64.773 ms |
| With snapshot | 88.675 ms | 66.862 ms |

The workspace also changed during the two builds. These figures describe observed wall time and cannot isolate one code change. Direct lookup remained slightly quicker for this one-shot workload. A second check walked every page of eight queries at 73 results per page with and without the snapshot. It found 512 distinct expected files per query and matched each filename and SHA-256 against the generated corpus. All 128 page requests preserved ranked identity and order. This is a finite generated workload. Large real catalogs and neural retrieval still require separate measurements.

The host retained the comparison under `target/perf/ai-replay-*.json` and traversal summary in `target/perf/ai-coverage.json`. The earlier executable had SHA-256 `98f21919adf272d6c66660dd3b82a8419db3d5a11dec4e9d9cb27ab2531aec55`. The comparison executable had SHA-256 `bc3cba78eccd9fb2c8063e49b126536f0fbe7093ae4a019dedab08d6ff634dc1`. These hashes identify benchmark builds. Later changes and the installed application have separate identities.

[FastEmbed](https://github.com/anush008/fastembed-rs/tree/7404ea3aa56e666cd4555726990c29b595a1ab55) and [Tantivy](https://github.com/quickwit-oss/tantivy/tree/ce201d5ed094d9fc220d872f3ee48f28a77839e3) remain indexed comparison candidates. These runs exercised neither project. Any replacement needs a matched corpus, quality checks, offline packaging and a measured improvement.
