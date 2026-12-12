# Windows preview qualification

Observed on 12 December 2026. This is a development preview. The [execution plan](../spec/EXECUTION-PLAN.json) tracks the larger product. Evidence here describes individual results on one workstation. An entry in the research directory alone says nothing about live compatibility.

## Release 1 workflow

| Step | Evidence and remaining work |
| --- | --- |
| 1. Parallel discovery | A filtered forest search returned local matches and positive results from Poly Haven, ambientCG, 3DAssets and Kitbitz in one CLI request. A later run also included Hugging Face. Each provider has independent paging, diagnostics and counts. |
| 2. Find free material | Poly Haven's Forest Ground 01 identified Rob Tuytel, a public source page and CC0. Price and license are checked independently. |
| 3. Account access | The current download examples were public. The optional GitHub CLI bridge checked an existing signed-in OS keyring profile and queried Maki's public revision and account star state. A fresh sign-in and other authenticated marketplaces remain open. |
| 4. Persistence | Independent CLI processes recognized the same active GitHub account. The CLI owns the credentials. Multi-site sign-in, account expiration, SSO and interactive 2FA have not been qualified for the browser. |
| 5. Acquire into selected storage | An agent acquired the 1K JPEG via an explicitly scoped MCP session. The CLI acquired a 469,984-byte Kelp forest GLB from 3DAssets after checking delivery identity. Checksums verified again in the configured library. |
| 6. Provenance | Portable records retained source title, creator, item and variant, public URLs, CC0 evidence, observed dates, digest, technical observations and relative paths. Unknown claims remain unspecified. |
| 7. Organization and previews | Original files appeared in category folders. A Direct3D 12 preview rendered 21,900 triangles including repeated nodes and covered 42,610 pixels at 640 square. Changing orbit and wireframe changed the image. A 1,024 square texture and sound waveform were also tested. |
| 8. Locate by ID | Native CLI and stdio MCP inspected the same portable records and resolved a preview. Searches return IDs and resolved local paths. |
| 9. Second agent acquisition | A separate scoped MCP session searched for click sounds, selected an Ogg, acquired it and verified the result. A default session rejected mutations and arbitrary execution. |
| 10. Reuse in another project | Reference manifests resolve selected originals without copying them. A separate runtime export included only the two explicitly selected files with required metadata and credits. A reference-mode harbor map resolved its placed model. |
| 11. Restore workspace | Desktop settings and the public Noxviola profile are persisted separately. The host accepted multiple requests in a single process. Full mixed browser/editor workspace and multi-account restoration remain open. |
| 12. Recovery | Local library tests cover relocation, rebuilding from manifests, digest verification, linked files, recovery, edits and selective export. These are disposable fixtures. Keep the whole library, including its hidden metadata, on moves. |
| 13. Close | The installed desktop's finite run rendered nine workspaces and exited with status zero. A separate two-navigation browser lifecycle test closed the host on EOF. Stdio sessions also exit on EOF. External editors launched for human work keep their own documents open. |

## Directory, account and ordering checks

The account directory returns 279 public rows after combining shared entry points, including 143 rows with sign-in links. A directory link is a route to a first-party page. It does not grant automatic listing, authentication or download capabilities. [Account source coverage](account-sources.md) records the differences. Private providers are separate.

GitHub public stars and follows survived a second process and repeat pull without duplication or changes to the account. A separate anonymous Hugging Face test on the documented example profile checked paginated public likes, collections and creators, then read each kind from a fresh CLI process. A different local partition remained empty. Private accounts and remote edits are outside these tests.

All 27 sort choices ran in ascending and descending CLI tests. Pagination preserved the order of the inspected local results. Online checks included known and missing download counts, date ordering and eight historical Freesound ratings. The native gallery uses the same field definitions and comparison keys. The desktop check loaded artwork for all eleven active adapters.

## Reproduce

Run `cargo test --workspace --features mw/noxviola-browser --locked` and `cargo clippy --workspace --all-targets --features mw/noxviola-browser --locked -- -D warnings`. Use the pinned Rust toolchain. Device and network tests are opt-in.

* From the repository, run `target/release/mod-workshop.exe --check-ui` on an interactive Windows desktop with a configured library. The finite application test opens a real GPUI window, exercises its internal view state and exits. Inspect `target/ui-check.json`. It never synthesizes desktop input. The first installed run reached search completion and a populated preview at 2,234 ms after the in-app timer started. This includes live discovery and warm local caches. It is not a cold-start benchmark or a complete visual inspection.
* For hardware checks set `MW_TEST_ROOT` to an authorized library and `MW_TEST_MODEL` to a self-contained, static GLB asset ID. Run `cargo test -p mw-sdk --release --test acceptance model_orbit -- --ignored --nocapture`. For browser lifecycle verification bind the optional native host and use the same command with `shared_host` in place of `model_orbit`.
* For local tool tests set `MW_TEST_STAGE` to an absolute scratch folder, `MW_TEST_IMAGE` to a JPEG master ID and `MW_TEST_AUDIO` to an Ogg master ID. Keep the model variables. Run `cargo test -p mw-sdk --release --test workstation -- --ignored --nocapture`. This creates a temporary library and checks each reimported derivative and original.
* The [source test guide](source-integrations.md) covers online qualifications. A real ambientCG ZIP resumed after a 135,301-byte prefix. Final SHA-256 matched the uninterrupted 2,906,408-byte file. Resume requires adequate server identity and range support.
* The workstation reported 32 successful help, specification or version checks. This proves those commands ran. It does not establish every editor's document or export fidelity. Blender 5.3.1 imported 232 meshes. A fixed static LOD recipe reduced the instanced scene from 21,900 rendered triangles to 10,950 and 5,672 in two separate outputs. PhotoCraft inspected the JPEG. FFmpeg converted it to a separately recorded WebP.
* The original harbor scene ran through the same Rust simulation on desktop and WebAssembly. The interactive web build was exercised with WebGPU and WebGL. Baseline INTA Free Roam was also run from its verified local static files without modifying the live game.

## Open release gates

The public preview host is a separate native Noxviola window. Example Domain rendered. Poly Haven's interactive site produced an application error on this Servo build, while its API adapter worked independently. Keep this host away from credentials and private material. Browser isolation, broad site compatibility, signed distribution and third-party license review are still required. Do not infer completed production game editors, all asset sources, deployment parity or permission to retire any old project from this evidence.
