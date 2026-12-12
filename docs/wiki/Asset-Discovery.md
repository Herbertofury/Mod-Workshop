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

- **289 named providers** include 286 general records and three restricted metadata records. The general directory is the default. The CLI requires explicit `--audience mature` or `--audience all` to include restricted leads. The three account links require user-controlled access under the applicable site terms. No automated registration, harvesting, transfers or verified account sessions are implied. Receipt contents, local searches and user identities never belong in this directory.
- **285 dated sources** include identity-only records, documentation, creator pages and historical references. Four leads remain unresolved. General review gaps include Game Art Guppy, 3D Models CC0, Shadertoy and the earlier ModHold hostname. The [FreePD publisher](https://freepd.com/) reports closure. The directory preserves that historical identity.

## Public downloads

On 12 December 2026, **14 public adapters** returned **46,280 listings**. This includes packs, individual files and overlapping collections. An entry does not count as a unique work or establish rights. Use the source ID with `mw library search --online --providers ID` to inspect one source.

| Source ID | Listings | What the adapter covers |
|---|---:|---|
| `polyhaven` | 2,400 | [Poly Haven](https://polyhaven.com/assets) models, textures and HDR environments. |
| `ambientcg` | 2,959 | [ambientCG](https://ambientcg.com/list) materials and related assets. Check the resolution and file format. |
| `3dassets` | 22,849 | [3DAssets.dev](https://3dassets.dev/assets) models. Verify the creator and file terms on each item. |
| `free-sound-effects` | 100 | Kenney interface sounds in the [Free Sound Effects catalog](https://hipdiscovery.github.io/Free-Sound-Effects/). |
| `kitbitz` | 2,043 | [Kitbitz](https://kitbitz.art/) illustration and sprite releases. |
| `kenney` | 36 | [Kenney](https://kenney.nl/assets) sprites and sounds in three pinned starter kits. |
| `github-icons` | 3,716 | Pinned SVG releases of Pinhead, [Maki](https://github.com/mapbox/maki) and Temaki. |
| `huggingface` | 5,249 | Two CodePawl collections supply 5,248 GLB conversions. One [KinemIQ archive](https://huggingface.co/datasets/Kinemiq/free-game-animations) contains 35 motions in FBX or GLB. The archive lacks a publisher preview. |
| `blender` | 3,176 | Six [Blender Asset Libraries](https://extensions.blender.org/asset-libraries/) with individual CC0 checks. Everyday Nodes lacks a remote thumbnail. |
| `oga-kenney` | 3,559 | [Zuujis mirror](https://github.com/zuujis-cc0/opengameart-kenney-2d-art/tree/bd6afa5afcddfdf5b9ab147dec172a6dbe2ea265) of 505 PNG sheets, 236 Ogg cues and 2,818 Kenney models in GLB, FBX or OBJ. Of these, 2,816 models use color maps and two glass marbles use materials alone. |
| `oga-quaternius` | 55 | [Zuujis mirror](https://github.com/zuujis-cc0/opengameart-quaternius-3d-art/tree/dda1b40070b1a3a40711713a373caf404405108d) of Quaternius Blender files up to 1 MiB with embedded thumbnails. FBX and OBJ are also available. Preserve the MTL companion with the OBJ. |
| `freesound-loops` | 32 | [Zenodo release](https://zenodo.org/records/3967852) with reviewed CC0 WAVs. Cite the CC BY 4.0 metadata separately. Ratings and downloads describe July 2020. |
| `kitpile` | 97 | The [official Kitpile collection](https://kitpile.com/en/api) supplies 86 GLBs and 11 PNGs. Keep the artist, source, credit and [AI disclosure](https://kitpile.com/en/license). |
| `godot-library` | 9 | Kay Lousberg’s KayKit 1.0 character packs. [Adventurers](https://godotengine.org/asset-library/asset/2129) and [Skeletons](https://godotengine.org/asset-library/asset/2566) provide animated CC0 GLBs. |

Keep the original creator and source page when an archive or mirror supplies a file. Direct intake from OpenGameArt, Quaternius and Freesound remains manual. Account support, file rights, payment and browser compatibility each require separate evidence.

## Manual references

Use `mw library manual-sources` for the separate list of 16 public provenance references. Fifteen recognize public listing URLs offline. Mixamo has no supported item URL. Recording a source for a file you already have does not grant acquisition rights or activate a download operation.

## Publisher metadata

The [Free Game Dev Assets December release](https://github.com/TMHSDigital/Free-Game-Dev-Assets/releases/tag/v2026.12.01) supplies metadata for 463 historical catalog paths. The published checksum and schema were verified before import. The CLI matches path, category and slug and checks the pinned bytes. The publisher lists 399 active entries, 46 needing review, 15 with per-item conditions and three deprecated entries.

A source directory, a provider adapter and a file license answer different questions. [The publisher’s data terms](https://github.com/TMHSDigital/Free-Game-Dev-Assets/blob/main/docs/data.md) cover the metadata. Review the original asset and its current terms before using it. Keep exact creator and license evidence even when another marketplace offers identical bytes. The commercial-use filter distinguishes `true`, `false`, `varies` and `unknown`.

[Directory](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/asset-source-registry.json) · [Offline design concept](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/asset-discovery.html) · [Asset Library](Asset-Library) · [Minecraft and Hytale](Block-Game-Studio)
