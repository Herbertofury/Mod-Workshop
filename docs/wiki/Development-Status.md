# Development status

The Windows development build supports a growing library workflow. Release one still requires the full R-0167 journey on an identified delivery build. Read the [qualification record](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/qualification.md) for test scope and limitations.

| Area | Observed progress | Remaining proof |
|---|---|---|
| Desktop | A native GPUI check exercised ten views, all fourteen provider icons and 22 map play ticks on Windows. Three GPUI releases completed the [component comparison](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/native-comparison.md). | Interactive control coverage, independent visual review, accessibility, multi-window restoration and sustained responsiveness. |
| Discovery | Public source adapters, a verified metadata release and a searchable provider catalog. | Each additional operation, including site-specific account, rights and purchase paths. See [Asset Discovery](Asset-Discovery). |
| Library and agents | Managed and linked files, versioned metadata, integrity checks, local search, export and shared command services. | Reproduce all release steps with a real consumer, cross-machine recovery and process cleanup. |
| Creative applications | CLI detection, registration, probes, editor handoff, selected conversions and the installed update manager. | Independently exercise the supported control surface and recover changed working copies for every claimed application. |
| Browser | The [Noxviola](Noxviola-Browser) host rendered two public GPUI panes, navigated again and closed. A previous interactive Poly Haven page failed while its API worked. | Verify broader site compatibility, undocking, sign-in isolation and session restoration. |
| Accounts | An existing [GitHub CLI keyring profile](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/account-sync.md) passed public reads and one-item previews. Local fixtures exercised account writes and showed that synthetic form state survived restart in one encrypted browser profile and stayed out of another. | Human sign-in, switch, local logout, real approved remote changes and provider-specific account isolation. |
| Game creation | Scene editing and finite simulation tests, with the current [Free Roam](https://github.com/Herbertofury/INTA/pull/131) client as a reference. | Native editor, reusable in-game creation, comparable PixiJS 3D, clean standalone exports and installed game behavior. |
| Minecraft | The [pack CLI](Block-Game-Studio) built and reviewed Java and Bedrock recipe archives with deterministic output. | Real client and server loads, additional versions, editing modes, loaders and Enderloom handoff. |
| TestGrid | Approved finite commands now support live log readiness before post-exit checks. The legacy Windows self-test passed. | Linux requalification, real client and server adapters, full lifecycle and reporting. |
| Migration | Alpha 11 Sims historical evidence, Skyrim source inventory and Minecraft source dispositions are retained. | Demonstrate native parity, independent installs, runtime behavior and authorized migration before any retirement. |

[Project Compass](Project-Compass) links the complete plan, origin records, missing evidence and historical checklists.
