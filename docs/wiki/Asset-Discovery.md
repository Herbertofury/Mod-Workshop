# Asset Discovery

Use `mw library --help` for real asset operations and `mw catalog` for offline provider and publisher research. Check [the live source matrix](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/source-integrations.md) for the supported formats, limits and evidence of each adapter.

```sh
mw catalog status
mw library manual-sources
mw library manual-listing https://huggingface.co/datasets/codepawl/quaternius-glb
mw catalog sources --operation download
mw catalog sources --query "Poly Haven"
mw catalog sources --game minecraft-java --kind "Models & animation"
mw catalog sources --game hytale
mw catalog leads --query kenney
mw catalog leads --format PNG --commercial true --status active
mw catalog leads --license CC0-1.0 --publisher 0x72
```

## Read the counts

- **287 named providers** include 284 general records and three restricted metadata records. The general directory is the default. The CLI requires explicit `--audience mature` or `--audience all` to include restricted leads. The three account links require user-controlled access under the applicable site terms. No automated registration, harvesting, transfers or verified account sessions are implied. Receipt contents, local searches and user identities never belong in this directory.
- **283 dated sources** include identity-only records, documentation, creator pages and historical references. Four leads remain unresolved. General review gaps include Game Art Guppy, 3D Models CC0, Shadertoy and the earlier ModHold hostname. The [FreePD publisher](https://freepd.com/) reports closure. The directory preserves that historical identity.
- **Eleven native provider adapters** cover defined public subsets. Kenney starter kits and the GitHub map icons adapter use reviewed repository revisions. [OpenGameArt via Zuujis](https://github.com/zuujis-cc0/opengameart-kenney-2d-art/tree/bd6afa5afcddfdf5b9ab147dec172a6dbe2ea265) covers 505 PNG sheets from one GitHub mirror, with original Kenney credit. Direct OpenGameArt intake remains manual. [Freesound Loops via Zenodo](https://zenodo.org/records/3967852) covers eight CC0 WAV files. Cite the CC BY 4.0 metadata separately. Direct Freesound access remains manual. Hugging Face 3D includes two CodePawl GLB collections and a KinemIQ archive with 35 motions in either FBX or GLB. The publisher supplies no preview for the archive. Blender Asset Libraries checks each `.blend` file and its per-item CC0 labels across six reviewed libraries. The Everyday Nodes listing has no remote thumbnail. These scopes exclude general account or marketplace access. Source identity, file rights, payment, download and embedded browser support must each be tested independently.

The reviewed public catalogs contained 43,041 listings on 12 December 2026. The count includes packs, individual files and overlapping source collections. It measures available listings. It cannot establish the number of unique works or the scope of individual licenses.

Use `mw library manual-sources` for the separate list of 16 public provenance references. Fifteen recognize public listing URLs offline. Mixamo has no supported item URL. Recording a source for a file you already have does not grant acquisition rights or activate a download operation.

## Publisher metadata

The [Free Game Dev Assets December release](https://github.com/TMHSDigital/Free-Game-Dev-Assets/releases/tag/v2026.12.01) supplies metadata for 463 historical catalog paths. The published checksum and schema were verified before import. The CLI matches path, category and slug and checks the pinned bytes. The publisher lists 399 active entries, 46 needing review, 15 with per-item conditions and three deprecated entries.

A source directory, a provider adapter and a file license answer different questions. [The publisher’s data terms](https://github.com/TMHSDigital/Free-Game-Dev-Assets/blob/main/docs/data.md) cover the metadata. Review the original asset and its current terms before using it. Keep exact creator and license evidence even when another marketplace offers identical bytes. The commercial-use filter distinguishes `true`, `false`, `varies` and `unknown`.

[Directory](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/asset-source-registry.json) · [Offline design concept](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/asset-discovery.html) · [Asset Library](Asset-Library) · [Minecraft and Hytale](Block-Game-Studio)
