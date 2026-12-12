# Native command verification

## Scope and test plan

The production command is the Rust binary `mw`. One-shot commands return JSON and the persistent stdio session serves the same operations via MCP. The workstation's official application commands do the actual creative work. No separate Python application is required.

| Workflow | Checks |
| --- | --- |
| Paged library search | One library test compares stable ordering, filters, empty pages and boundaries with an exhaustive result. Two installed-binary replays compare full JSON results from the original and candidate using the same index. The agent review suite enumerates every sort field in both directions and compares full against split results during a single MCP session. |
| Preview bundle | CLI subprocess tests import a small real file, capture an artifact, check the actual PNG dimensions, identity and checksum, request latest without writing and reject a different asset. Test inspection with CLI-Hub on the installed producer. |
| Scoped transfer | Test an unscoped rejection, preflight size restrictions, update events and idempotent retrieval of an existing master. A live run chooses a single approved asset and verifies its local record. |
| Creative workflow | Installed-command tests inspect real assets, export a selected project, verify no unrelated files, compare source hashes and verify native workstation outputs. The hardware suite covers the actual DX12 and native host paths. |
| Round trip | Verify that a named library and restored views agree across desktop and CLI, and no application-owned processes survive close. |
| Local pack authoring | Plan six or more native tests in `workshop-core` for Java format selection, Bedrock module identity, resource paths, recipes, exact native JSON, archive review, invalid manifests and no-overwrite behavior. |
| GitHub account boundaries | Use `cargo test --offline --locked -p mw-sdk --lib -- account_sync:: accounts::tests github_saves::tests` to cover projected status, unknown results, concurrent approval, expired reviews and one-item write fixtures. These tests do not contact GitHub. |
| Agent permissions | Run `cargo test --offline --locked -p mw --test account_sync --test agent_review --test intelligence`. Check refusal of unattended approval, unauthorized readiness, access to personal records and changes without review. These tests use disposable libraries. |
| Pack CLI subprocesses | Plan three or more scenarios in `apps/cli/tests/pack.rs` using the real Rust CLI. Create a versioned source, add a recipe, validate, dry-run and build an archive. Check the Java ZIP and Bedrock MCPACK contents, reproduce the bytes and reject stale, unsafe or unrelated files. An independent ZIP reader will inspect locally generated output. Game execution requires separate runtime evidence. |

Use `cargo test --workspace --locked --features mw/noxviola-browser` for portable tests. See [qualification](../../../docs/qualification.md) for the device-specific invocations. Keep local outputs in the checkout's ignored target directory.

## Local pack evidence on Windows

On 12 December 2026, seven native tests in `workshop-core` and three CLI workflows passed with and without `serde_json/preserve_order`. Run `cargo test --offline --locked -p workshop-core --test packs` and `cargo test --offline --locked -p mw --test pack` for the local checks. Set `MW_TEST_PACK_CLI` to the full path to a verified installed binary to replay the three CLI workflows against that build. The tested installation matched its SHA-256 receipt `596a4114999dca8ebc3f0ff18a8d61d086bf6ab4b3e983e24acffe49d520514c`.

A separate run used Python’s standard ZIP, JSON, UUID and hashing libraries to read the resulting archives. It confirmed CRCs, exact source bytes, manifest values, recipe contents, Bedrock header and module UUIDs, and SHA-256 digests. Two exports per target were identical across both debug feature sets and the installed release. The sample used the `riverlab` namespace with a generated recipe and a native JSON document. Java 1.21.4 produced 710 bytes, Java 26.4 produced 722 bytes and Bedrock produced 946 bytes. These are archive checks. In-game loading and play remain unverified. See [pack authoring](../../../docs/pack-authoring.md).
