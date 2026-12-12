# Public asset sources

Use **Discover** to search one or more sources. A blank query browses listings. Select an item, inspect its file choices and choose the exact variant. The table lists small transfers tested on Windows on 12 December 2026. The counts came from a blank query that day. They count listings, so two releases of the same artwork can appear twice.

| Source ID | Coverage tested | Example item ID | Variant | Bytes including dependencies |
| --- | --- | --- | --- | ---: |
| `polyhaven` | 2,400 models, textures and HDRIs | `dirty_football` | `gltf/1k/gltf` | 1,995,001 |
| `ambientcg` | 2,959 materials and related assets | `Wood099` | `1K-JPG` | 2,906,408 |
| `3dassets` | 22,849 models | `underwater-reef-worlds-kelp-forest-55b5b2d9` | `glb` | 469,984 |
| `free-sound-effects` | 100 Kenney interface sounds | `kenney-interface-click-001` | `ogg` | 4,876 |
| `kitbitz` | 2,043 hand-drawn illustrations and sprites | `halloween-kit:Mushroom medium` | `svg` | 6,164 |
| `kenney` | 36 sprites and sounds in three starter kits | `match3--sprites--tiles--tile-gem` | `png` | 2,718 |
| `github-icons` | 3,716 map and UI icons in three collections | `pinhead--heart` | `svg` | 413 |
| `huggingface` | 5,248 model conversions and one KinemIQ motion pack | `quaternius--animatedfish__Dolphin` | `engine` | 57,520 |
| `blender` | 3,176 Blender files in six asset libraries | `rileyb3d--quorum-soap-dispenser-4805450` | `blend` | 224,601 |
| `oga-kenney` | 3,559 distinct files in 154 OpenGameArt packs mirrored by Zuujis | `art--tiny-city--4cb2522d35f3add6` | `png` | 3,974 |
| `oga-quaternius` | 55 original Blender models in five OpenGameArt packs mirrored by Zuujis | `blend--animated-fish--4c5128571357785d` | `blend` | 539,900 |
| `freesound-loops` | 32 verified CC0 WAV clips from the Freesound Loop Dataset | `150088` | `wav` | 302,286 |
| `kitpile` | 86 GLB models and 11 PNGs from Kitpile’s CC0 collection | `mage-19` | `glb` | 981,252 |
| `godot-library` | 9 animated KayKit characters from two Godot Asset Library packs | `godot-2129--mage` | `glb` | 3,589,240 |
| `kaykit` | 203 self-contained Dungeon Remastered models | `dungeon--barrel-large` | `glb` | 44,292 |
| `superpowers` | 762 original PNGs and 77 short sound effects by Pixel-boy | `sparklin--ninja-adventure--sounds--menu-1` | `ogg` | 8,085 |
| `commons` | 12 short CC0 sound effects and field recordings | `34803865` | `ogg` | 30,423 |

The [source directory](wiki/Asset-Discovery.md) also contains research leads. Only the IDs returned by `mw_discovery::sources()` participate in native public discovery. These routes need no account. They do not check ownership, claim entitlements, purchase items, sign in or restore browser sessions.

## Source evidence

### Source labels and first-party icons

`site_icon(id, cache)` retrieves the provider’s published favicon for its source label. Use the original site link and preserve the publisher’s identity. [Poly Haven’s logo guidance](https://polyhaven.com/logo), [ambientCG’s brand guide](https://docs.ambientcg.com/brand/) and [Kenney’s support page](https://kenney.nl/support) describe separate rules for branding. An artwork license does not cover a provider’s logo. The application fetches static icons at runtime. The source tree contains no copied icon binaries.

| Provider ID | Official endpoint | Decoded size | Cached PNG |
| --- | --- | ---: | ---: |
| `polyhaven` | [Poly Haven](https://polyhaven.com/favicon.ico) | 48 × 48 | 48 × 48 |
| `ambientcg` | [ambientCG media](https://acg-media.struffelproductions.com/file/ambientCG-Web/media/icon/favicon-32x32.png) | 32 × 32 | 32 × 32 |
| `3dassets` | [3DAssets.dev](https://3dassets.dev/favicon.ico) | 48 × 48 | 48 × 48 |
| `free-sound-effects` | [GitHub Pages host](https://github.githubassets.com/favicons/favicon.png) | 32 × 32 | 32 × 32 |
| `kitbitz` | [Kitbitz](https://kitbitz.art/kitbitz-favicon.png) | 512 × 512 | 128 × 128 |
| `kitpile` | [Kitpile](https://kitpile.com/static/favicon.svg) | 24 × 24 SVG viewBox | 128 × 128 |
| `godot-library` | [Godot Engine](https://godotengine.org/favicon.ico) | 64 × 64 | 64 × 64 |
| `kaykit` | [KayKit on itch.io](https://kaylousberg.itch.io/favicon.ico) | 32 × 32 | 32 × 32 |
| `superpowers` | [GitHub repository host](https://github.githubassets.com/favicons/favicon.png) | 32 × 32 | 32 × 32 |
| `commons` | [Wikimedia Commons](https://commons.wikimedia.org/favicon.ico) | 48 × 48 | 48 × 48 |
| `kenney` | [Kenney](https://kenney.nl/favicon.ico) | 48 × 48 | 48 × 48 |
| `github-icons` | [GitHub](https://github.githubassets.com/favicons/favicon.png) | 32 × 32 | 32 × 32 |
| `huggingface` | [Hugging Face](https://huggingface.co/favicon.ico) | 256 × 256 | 128 × 128 |
| `blender` | [Blender Extensions](https://extensions.blender.org/static/icons/favicon-32x32.e0cfac52225b.png) | 32 × 32 | 32 × 32 |
| `oga-kenney` | [OpenGameArt](https://opengameart.org/sites/all/themes/oga/opengameart2_favicon.ico) | 16 × 16 | 16 × 16 |
| `oga-quaternius` | [Quaternius](https://quaternius.com/assets/images/site/favicon.ico) | 48 × 48 | 48 × 48 |
| `blenderkit` | [Blendkit](https://www.blendkit.com/static/img/blenderkit-logo-hexa_512x512.af0834c3e7f5.png) | 512 × 512 | 128 × 128 |
| `sketchfab` | [Sketchfab](https://sketchfab.com/favicon.ico) | 32 × 32 | 32 × 32 |
| `fab` | [Fab](https://static.fab.com/static/builds/web/dist/frontend/assets/images/common/favicon/fa542c422510c7748b38c2d0ae41b8d7-v1.png) | 32 × 32 | 32 × 32 |
| `quaternius` | [Quaternius](https://quaternius.com/assets/images/site/favicon.ico) | 48 × 48 | 48 × 48 |
| `itch` | [itch.io](https://itch.io/favicon.ico) | 32 × 32 | 32 × 32 |
| `mixamo` | [Mixamo](https://www.mixamo.com/favicon.ico) | 48 × 48 | 48 × 48 |
| `freesound` | [Freesound](https://freesound.org/favicon.ico) | 48 × 48 | 48 × 48 |
| `unity` | [Unity Asset Store](https://assetstore.unity.com/favicon.ico) | 48 × 48 | 48 × 48 |
| `nexus` | [Nexus Mods Help CDN](https://d33v4339jhl8k0.cloudfront.net/docs/assets/580770479033604df51668fd/images/6311d90ac713d51da3edb0a3/Nexus-Icon-1.png) | 32 × 32 | 32 × 32 |
| `models-resource` | [The Spriters Resource](https://cdn.discordapp.com/icons/93774835750014976/b242d8d638e268717eb0ab9ef514ebbe.png) | 128 × 128 | 128 × 128 |
| `sounds-resource` | [The Spriters Resource](https://cdn.discordapp.com/icons/93774835750014976/b242d8d638e268717eb0ab9ef514ebbe.png) | 128 × 128 | 128 × 128 |
| `textures-resource` | [The Spriters Resource](https://cdn.discordapp.com/icons/93774835750014976/b242d8d638e268717eb0ab9ef514ebbe.png) | 128 × 128 | 128 × 128 |

Free Sound Effects has no published project favicon, so it shares the GitHub host icon. The tested public requests use fixed HTTPS paths, no redirects, no cookies and no favicon proxies. Downloads are capped at 512 KiB and 1,024 pixels per side. The local cache accepts one normalized PNG of up to 96 KiB per icon and rechecks dimensions, visible pixels and a SHA-256 over the endpoint and image on every read. Unrecognized cache files are left untouched.

The public manual routes `github`, `oga`, `freesound` and `hugging-face` reuse the same official endpoints as their live counterparts. Unavailable icons enter a 15-minute cooldown. The three Resource websites declined their favicon requests. Their [official community page](https://discord.com/servers/93774835750014976) explicitly identifies the same publisher for all three sites, so they share its public discovery icon. The application retrieves only the fixed PNG. It never accesses an invitation, server or account.

For the general directory, use `cached_site_icon(id, cache)` to render an existing image without creating a directory or making a network request. `site_icon_url(id)` returns the primary checked endpoint for inspection. Call `fetch_account_icon(id, cache)` for a user-selected source or explicit batch. The default request is for `/favicon.ico` at the primary HTTPS origin in the checked-in directory. The [directory icon manifest](../crates/discovery/src/icons/directory.rs) records 70 host-specific endpoints, 14 reviewed publisher marks and one separately gated publisher fallback. Blender Materials links to [Blender](https://www.blender.org/about/logo/) and reuses its Extensions icon. [100STYLE](https://www.ianxmason.com/100style/) shares its GitHub Pages host mark. Matching endpoints share one cache. HTTP-only sites, private entries, arbitrary addresses and redirects are rejected.

The directory test checked 286 general account IDs against 254 distinct primary HTTPS paths offline. Opt-in tests retrieved, decoded, cached and reopened the 87 entries below. The Google Fonts icon also covers `material-symbols`. The decoder handles ICO, PNG, JPEG, WebP and reviewed static SVGs from fixed SVG paths. It stores only a rendered PNG. FMOD supplies a binary content type, which requires an ICO signature and a valid decoded image from its exact endpoint.

Eleven publisher marks come directly from the GitHub organization profiles of [Cocos](https://github.com/cocos), [Cults](https://github.com/cults), [Effekseer](https://github.com/effekseer), [Freepik Company](https://github.com/freepik-company), [Iconfinder](https://github.com/iconfinder), [Liberated Pixel Cup](https://github.com/LiberatedPixelCup), [The Met](https://github.com/metmuseum), [Mojang](https://github.com/Mojang), [Pixabay](https://github.com/pixabay), [Smithsonian](https://github.com/Smithsonian) and [Audiokinetic](https://github.com/Audiokinetic). [Planet Minecraft](https://discord.com/servers/planetminecraft-148918820801609728) and The Spriters Resource use their public community icons. [Bevouliin’s publisher page](https://graphicriver.net/user/bevouliin) links both the site and its [Dribbble artist illustration](https://dribbble.com/bevouliin). Each path requires a matching SHA-256. Flaticon and Storyset use the Freepik Company mark. Printables uses the [Prusa](https://www.prusa3d.com/) site icon. Luis Zuno and Little Room use their [store favicon](https://ansimuz.gumroad.com/) and [official header](https://www.littleroom.dev/), respectively. Three SVGs have exact digest pins for reviewed editor metadata and embedded PNGs. The renderer removes legacy document headers before parsing those files. External images, fonts, scripts and network resolution remain disabled.

The public account command `mw account artwork --all --fetch` filled the primary cache. After refreshing `ccmixter`, the offline check `mw account artwork --all` verified 281 of 283 configured public routes. `buildschematics` and `filmmusic` retain the globe. Availability depends on the publisher. After an endpoint change, the application can reopen a previously cached favicon for that same directory account by verifying its old HTTPS origin, content hash and PNG. It never downloads from the retired endpoint.

The [dig.ccMixter favicon](https://dig.ccmixter.org/favicon.ico) passed its first check at 16 × 16. It later timed out. On a timeout only, the application can fetch the [100 × 100 icon](https://images.squarespace-cdn.com/content/v1/5ac3c99f8ab7224b0beaa8be/1550618662923-MFUMP9KBLETTRMFVUXGV/favicon.ico) published by [ArtisTech Media](https://www.artistechmedia.com/), which identifies both ccMixter and dig.ccMixter as its properties. The publisher image requires its reviewed SHA-256. It has its own cache entry and the primary icon takes precedence whenever available.

<details>
<summary>Verified general directory icons and cached dimensions</summary>

| Cached pixels | Account IDs |
|---|---|
| 16 × 16 | `accad`, `bukkit`, `ccmixter`, `chunkfactory` |
| 32 × 32 | `blender-materials`, `curseforge`, `drawkit`, `freepbr`, `gitlab`, `graphicburger`, `illustration-humaaans`, `lemonsqueezy`, `openpeeps`, `opentopography`, `patreon`, `rokoko`, `shapes`, `sonniss`, `substance`, `superhive`, `untitled-ui` |
| 40 × 40 | `lpc-generator` |
| 48 × 48 | `asoundeffect`, `cmu-mocap`, `modio`, `radix`, `resourcepack-net`, `vrchat` |
| 54 × 64 | `gazebo-fuel` |
| 57 × 57 | `nasa`, `subscribestar` |
| 60 × 60 | `printables` |
| 64 × 64 | `fmod`, `framer`, `iconmonstr`, `loc`, `openpixel`, `tebex` |
| 96 × 96 | `00gamedevs`, `cgbookcase`, `grabcraft`, `polymart` |
| 100 × 100 | `mocap-online`, `myfonts` |
| 120 × 128 | `mythiccraft` |
| 128 × 27 | `natural-earth` |
| 128 × 44 | `little-room` |
| 128 × 73 | `elite-creatures` |
| 128 × 128 | `3dtextures`, `bigsoundbank`, `blackspire-nature`, `blockbench-plugins`, `boom`, `cesium`, `epidemic`, `flippednormals`, `fonts-google`, `free-music-archive`, `gamedev-market`, `godot-shaders`, `hangar`, `iconify`, `jinxxy`, `minemev`, `scan-world`, `simple-icons`, `splice`, `syntystore`, `tipeee` |
| 128 × 128 | `addon-devs-beer`, `bevouliin`, `buymeacoffee`, `cocos`, `cults3d`, `effekseer`, `fontshare`, `freepik`, `iconfinder`, `luis-zuno`, `met`, `minecraft-marketplace`, `models-resource`, `pixabay`, `planet-minecraft`, `smithsonian`, `velvetyne`, `wwise` |

</details>

Private sites use `private_site_icon(id, cache, opt_in)` and a separate cache. The disabled state prevents both HTTP and cache access. Public tests cover this boundary without contacting private domains. A separate opt-in test checked only the three official `/favicon.ico` endpoints identified in [the private icon manifest](../crates/discovery/src/icons.rs). All three decoded to 48 × 48 PNGs. No account, catalog or asset page was accessed.

### Publisher evidence

- **Poly Haven** supplies the [catalog and file API](https://polyhaven.com/our-api), [asset license](https://polyhaven.com/license) and [API terms](https://github.com/Poly-Haven/Public-API/blob/master/ToS.md). Keep the Poly Haven name visible wherever API results are displayed. The adapter sends a versioned Mod Workshop user agent. It preserves the author roles, file manifest, resolutions and relative paths of required files. The example above has four dependencies.
- **ambientCG** publishes a [v3 assets API](https://docs.ambientcg.com/api/v3/assets/) and [CC0 policy covering original files and material renders](https://docs.ambientcg.com/license/). The adapter keeps the public file address. A temporary delivery redirect stays in the HTTP operation. Where personal authorship is absent, the creator stays blank and publisher credit remains available.
- **3DAssets.dev** supplies [public REST metadata](https://3dassets.dev/docs/api) and [licensing guidance](https://3dassets.dev/license). Only published models with an explicit CC0 record are eligible. The selected GLB is the provider’s optimized representation. The adapter preserves contributor, AI disclosures and original listing size. For Kelp Forest the listing reported 469,988 bytes. The versioned CDN object reported 469,984 bytes. Details records both observations. Acquisition checks the delivery length, ETag, computed MD5 and binary header before accepting the file.
- **Free Sound Effects** provides a [JSON catalog](https://hipdiscovery.github.io/Free-Sound-Effects/catalog.json), [publisher documentation](https://github.com/hipdiscovery/Free-Sound-Effects) and [Kenney’s bundled license](https://hipdiscovery.github.io/Free-Sound-Effects/licenses/kenney-interface.txt). Only its verified Kenney Interface Sounds entries qualify. Records include original source, filename, SHA-256, duration, channels and sample rate.
- **Kitbitz** exposes an [official read-only MCP endpoint](https://kitbitz.art/docs/mcp). The adapter uses fixed search, asset detail and catalog resource reads. The catalog summary supplies the revision and license. The [illustration license](https://kitbitz.art/docs/license) covers original artwork. Preserve the exact case, spaces and punctuation in the returned stable asset ID. For example, the [Spotted Mushroom page](https://kitbitz.art/illustrations/halloween-kit/spotted-mushroom-28dbe5c2) resolves to the ID in the table. Static SVG and available PNG sizes are separate choices.
- **Kenney Starter Kits** includes sprites and sounds from [Match 3](https://github.com/KenneyNL/Starter-Kit-Match-3/blob/4ddb3d2a50cbf247c79cafe9e7884d7d8f99c012/README.md), [3D Platformer](https://github.com/KenneyNL/Starter-Kit-3D-Platformer/blob/3fa8a04b1c01ab23db43123d4ce814a34c3fc7f0/README.md) and [City Builder](https://github.com/KenneyNL/Starter-Kit-City-Builder/blob/4535092b740b378b700efd9df9e27a631815b84a/README.md). The READMEs distinguish CC0 graphics and sounds from MIT software. Project scripts, fonts, screenshots, models and the wider Kenney website are outside this adapter.
- **GitHub Map Icons** includes SVG files from [Pinhead](https://github.com/waysidemapping/pinhead/blob/413724164277403b9390a64ed5bcd307521eecc2/LICENSE), [Maki](https://github.com/mapbox/maki/blob/28e2a3602e4bde033a1dd388e86e9c117b425e34/LICENSE.txt) and [Temaki](https://github.com/rapideditor/temaki/blob/f2bb5387ae32d54aefc370959caf5e3ba783930c/LICENSE.md). Individual creators can be unknown. A repository owner is recorded separately from any known creator.

- **Hugging Face 3D** covers CodePawl’s public [Quaternius conversions](https://huggingface.co/datasets/codepawl/quaternius-glb/blob/9e12c244ad281d644b94e01f23c07bc0f4b46709/LICENSES.md) and [Kenney conversions](https://huggingface.co/datasets/codepawl/kenney-glb/blob/baae8d764f2e9ce3c7a2ac4849c5f3405026100f/LICENSES.md). The adapter verifies each catalog digest, model author, per-item license and original pack address. A listing retains the creator, conversion publisher, source page, animation clips, triangle count, rig status and reported GLB extensions. The `engine` file is the default. The smaller `web` choice may need meshopt and WebP support. The [Hub file resolver](https://huggingface.co/docs/huggingface_hub/package_reference/file_download) supplies the revision, length and content hash. Git files use SHA-1 over the complete Git blob including its length prefix. Large File Storage uses SHA-256 over the file itself. Temporary CDN addresses stay inside the HTTP operation. The public [Barn file page](https://huggingface.co/datasets/codepawl/quaternius-glb/blob/9e12c244ad281d644b94e01f23c07bc0f4b46709/engine/farmbuildings__Barn/farmbuildings__Barn.glb) resolves to the example above.

The two GitHub collections use the [jsDelivr public package API](https://github.com/jsdelivr/data.jsdelivr.com) for a compact file index. They check the reviewed license document hash and the digest of the allowed file list before offering any item. Each digest covers lines of `/relative/path decimal-size base64-sha256` followed by LF, sorted by path. Updating a commit requires checking its license and approved folders again. Individual files come from the exact GitHub commit and must match their advertised SHA-256. An accepted link is a GitHub file page at that commit, such as [the Kenney gem tile](https://github.com/KenneyNL/Starter-Kit-Match-3/blob/4ddb3d2a50cbf247c79cafe9e7884d7d8f99c012/sprites/tiles/tile-gem.png). The `github_packs()` accessor supplies the same reviewed keys, repositories and commits to the CLI broker.

### Animation and Blender files

- Search `swim rigged animation` on `huggingface` for Quaternius models containing a swimming motion. The verified dolphin GLB contains a skin with joints and animation channels named Swim.
- Search `KinemIQ` for [35 retargeted humanoid animations](https://huggingface.co/datasets/Kinemiq/free-game-animations/blob/6a6edb571a1be3441d777298aa0e6eb078228d94/README.md) from [Quaternius’s Universal Animation Library](https://quaternius.com/packs/universalanimationlibrary.html). The exact ID is `kinemiq--free-game-animations`. Select `fbx` for the 2,590,904-byte ZIP or `glb` for the 2,224,141-byte ZIP. Each archive also includes a mannequin and README. Both release hashes are pinned. The publisher provides no thumbnail for this package.
- Select `blend/1k/blend` in the Poly Haven `dirty_football` listing for a Blender project and three separate texture dependencies totalling 3,530,774 bytes.
- Use the `blender` source or filter for `.blend` to find ready-made Blender files in the [Remote Asset Libraries v1 catalog format](https://developer.blender.org/docs/features/asset_system/remote_asset_libraries/). A downloaded file can contain multiple named assets. The gallery groups them by file and indexes each name. For example, `cube-diorama--cube_diorama` contains 46 entries in a single 10,834,616-byte scene.

| Blender library | Distinct files | Named entries |
| --- | ---: | ---: |
| [rileyb3d Models](https://extensions.blender.org/asset-libraries/rileyb3d/) | 136 | 136 |
| [Poly Haven Lite](https://extensions.blender.org/asset-libraries/poly-haven/) | 304 | 304 |
| [ambientCG Lite](https://extensions.blender.org/asset-libraries/ambientcg/) | 2,677 | 4,879 |
| [Charge Open Movie Library](https://extensions.blender.org/asset-libraries/charge/) | 57 | 494 |
| [Cube Diorama](https://extensions.blender.org/asset-libraries/cube-diorama/) | 1 | 46 |
| [Cartesian Caramel’s Everyday Nodes](https://extensions.blender.org/asset-libraries/cartesian-caramel-everyday-nodes/) | 1 | 17 |

Each Blender entry preserves its source collection, minimum Blender version, project version, content hash, listed asset names, authors and license labels. Two ambientCG files appear on two index pages. Both references count toward the published index totals before grouping by path. The Everyday Nodes file has no provider thumbnail. Provider URLs lead to the library’s page. Paste the exact public hash-bearing file URL into `from_url` to resolve that file.

The reviewed [Blender extension manifests](https://docs.blender.org/manual/en/latest/advanced/extensions/asset_libraries.html) name the public CDN libraries and declare CC0. Before changing a pin, check the manifest archive against the Blender extensions index, verify the library address, review permissions and license, then compare the SHA-256 of the v1 index with the top-level `_asset-library-meta.json`. The adapter validates index, pages, preview and file hashes, declared counts, aggregate byte totals and every named asset’s license. Discovery never installs an extension, launches Blender or executes project scripts. The tested scope excludes extensions declaring a scripts permission.

### KayKit characters from the Godot Asset Library

The [Godot Asset Library API](https://github.com/godotengine/godot-asset-library/blob/master/API.md) verifies the publisher, license, edition and repository revision of two KayKit Game Assets releases. The adapter checks the SHA-256 of the creator’s license at each revision. It accepts nine standalone GLB files with embedded textures. Project scripts, separate accessories, archives and other editions are outside this route. Existing GitHub pack checks also recognize `godot-2129` and `godot-2566`.

| Godot listing | Kay Lousberg’s license | Reviewed GLBs | Example | Bytes |
|---|---|---:|---|---:|
| [Adventurers 1.0](https://godotengine.org/asset-library/asset/2129) | [CC0, 13 March 2023](https://github.com/KayKit-Game-Assets/KayKit-Character-Pack-Adventures-1.0/blob/672074b73ba276876a19e8816ecdc5241817ab47/addons/kaykit_character_pack_adventures/LICENSE.txt) | 5 including the hooded Rogue | `godot-2129--mage` | 3,589,240 |
| [Skeletons 1.0](https://godotengine.org/asset-library/asset/2566) | [CC0, 2 February 2024](https://github.com/KayKit-Game-Assets/KayKit-Character-Pack-Skeletons-1.0/blob/15b62b9bad122f72926c10fb14d622c73819fa54/addons/kaykit_character_pack_skeletons/LICENSE.txt) | 4 | `godot-2566--skeleton-mage` | 4,761,048 |

Choose `glb` for the original file. An exact GitHub file URL at the reviewed commit also identifies a character. Gallery images use KayKit’s pack artwork at the same commit. Each GLB carries 41 joints, a 1,024 × 1,024 PNG atlas and either 76 or 95 animation clips. The [reviewed file list](../crates/discovery/src/github/godot.rs) records measured counts and SHA-256 values. Its release digest covers sorted lines of `/path bytes hex-sha256` followed by LF. Dates distinguish creation in the original license from the later Godot listing update. The API supplies a zero placeholder with no vote evidence, so the rating remains unknown.

### KayKit Dungeon Remastered

[KayKit’s Dungeon Remastered 1.0 release](https://github.com/KayKit-Game-Assets/KayKit-Dungeon-Remastered-1.0/tree/b0ca9bd96a8072ab36a3a5464f00ed1e06a16d07) supplies 203 static low-poly dungeon pieces by Kay Lousberg. The [creator’s license](https://github.com/KayKit-Game-Assets/KayKit-Dungeon-Remastered-1.0/blob/b0ca9bd96a8072ab36a3a5464f00ed1e06a16d07/addons/kaykit_dungeon_remastered/Assets/LICENSE.txt) records the creation date of 13 March 2023. The repository revision is dated 29 September 2023. The adapter verifies that license and the selected paths, byte counts and SHA-256 values from the [public release manifest](https://data.jsdelivr.com/v1/package/gh/KayKit-Game-Assets/KayKit-Dungeon-Remastered-1.0@b0ca9bd96a8072ab36a3a5464f00ed1e06a16d07/flat). Scripts and project files remain outside the collection.

Each measured GLB is self-contained with one embedded 1,024 × 1,024 PNG, one material, one or two meshes, no skin and no animation. The [file table](../crates/discovery/src/github/kaykit.rs) records vertex, triangle and mesh counts from all 203 originals. The largest measured file is 231,608 bytes. The example `dungeon--barrel-large` has 745 vertices and 561 triangles. `dungeon--chest` has two meshes, 1,204 vertices and 728 triangles in 81,412 bytes.

`preview` offers the [publisher’s pack banner](https://img.itch.zone/aW1nLzExNjQzMTQ2LnBuZw==/original/VSmSPQ.png). For an individual visible tile, `glb_preview(&asset)` fetches just the selected original after checking its public page, revision and size limit of 256 KiB. It verifies the SHA-256 before returning bytes for local rendering. Browsing never fetches an entire pack.

### Superpowers sprites and effects

[Sparklin Labs’ release](https://github.com/sparklinlabs/superpowers-asset-packs/tree/e8674a03ab4456802f71f848c4df79eccca23f7a) credits Pixel-boy and contains the [CC0 dedication](https://github.com/sparklinlabs/superpowers-asset-packs/blob/e8674a03ab4456802f71f848c4df79eccca23f7a/LICENSE.txt). The five selected packs are Backgrounds, Medieval Fantasy, Ninja Adventure, Prehistoric Platformer and RPG Battle System. Removing eight exact duplicates leaves 762 original PNGs and 77 short Ogg Vorbis effects. Music, scripts and unrelated files are excluded. The date is the release commit on 21 September 2019. The original creation dates remain unknown.

The adapter checks the publisher’s README and license plus one complete [Git Trees response](https://docs.github.com/en/rest/git/trees). A digest covers the sorted selected paths, byte counts and Git blob IDs. The [measurement table](../crates/discovery/src/github/superpowers.tsv) stores each path and a base64 SHA-256 of the original bytes, followed by pixel width and height or audio channels, sample rate and frame count. Thumbnails and transfers use these checksums. `sparklin--medieval-fantasy--monsters--dragon` is a 38 × 29 PNG. The `sparklin--rpg-battle-system--monster--slime--sprite-sheet-141x107` PNG is a 705 × 535 sprite sheet. The menu effect above produces a 512 × 192 waveform.

The [unauthenticated GitHub REST budget](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) normally allows 60 requests per hour per IP address. Public discovery uses a cached release tree. When the server reports an exhausted request budget, the adapter honors its reset time and any longer retry delay.

### Wikimedia Commons recordings

The collection includes the [door knocker by Mx. Granger](https://commons.wikimedia.org/wiki/File:Door_knocker_audio.ogg), [door bell by Amada44](https://commons.wikimedia.org/wiki/File:Sound_Effect_-_Door_Bell.ogg), water, birdsong, rail sounds and other short cues. All 12 recordings have a separate author and file page. The [Commons adapter](../crates/discovery/src/commons.rs) checks [Imageinfo](https://www.mediawiki.org/wiki/API:Imageinfo) for the exact current original, uploader, credit and license. It independently verifies three [Wikibase statements](https://www.mediawiki.org/wiki/Wikibase/API) for [CC0](https://www.wikidata.org/wiki/Q6938433), [dedication by the rights holder](https://www.wikidata.org/wiki/Q88088423) and [original work by the uploader](https://www.wikidata.org/wiki/Q66458942). Missing or conflicting evidence prevents a fresh transfer. The date describes the current file upload.

Each catalog refresh uses two batched public requests with a versioned user agent, `maxlag=5` and server-directed retry delays under the [Wikimedia API guidelines](https://foundation.wikimedia.org/wiki/Policy:Wikimedia_Foundation_API_Usage_Guidelines). Local gallery waveforms use 120 peak measurements per track from decoded audio. Playing or downloading requests the selected original from its fixed Wikimedia path without query parameters. The adapter checks the publication’s SHA-1 and byte count in metadata and the independently measured SHA-256 of delivered bytes. Channels and sample rates come from the original Vorbis headers. Durations use final granule positions. The longest clip is under 48 seconds.

No per-file vote totals, download counts or user ratings were reported for these three collections. The app leaves those fields unset. Local relevance and measured file properties are independent of community ratings.

### Kitpile’s official game asset API

[Kitpile’s read-only API](https://kitpile.com/en/api) explicitly supports scripts, assistants and game engine plugins without a key. Discovery searches the CC0 catalog locally, then rechecks the individual listing for an acquisition. The adapter accepts offers published by Kitpile with an identified creator and [CC0 1.0 terms](https://kitpile.com/en/license). It records credit lines, AI declarations, publication dates, download counts, animation names and reported triangles. The test found 12 listings marked AI-generated and six animated models. The [Mage listing](https://kitpile.com/en/assets/mage-19) by Kay Lousberg had 25 animation tracks, confirmed in the GLB. Also tested were [Wooden Mugs](https://kitpile.com/en/assets/wooden-mugs-30) at 47,292 bytes and [Pixel Oak Tree](https://kitpile.com/en/assets/pixel-oak-tree-1) at 2,436 bytes.

Kitpile does not publish a full file checksum in its API. Its thumbnail and delivery paths carry the same twelve hexadecimal digits. In the tested PNG and both GLBs these matched the first 48 bits of each original file’s SHA-256. The client checks the asset ID, exact relative redirect, revision, filename, size, payload type and that prefix. A prefix match supplies limited evidence of consistency. The receipt records the full locally computed SHA-256 separately. The observed responses lack a strong validator, so a paused download restarts from byte zero.

### OpenGameArt releases preserved by Zuujis

[Zuujis’s OpenGameArt mirror](https://github.com/zuujis-cc0/opengameart-kenney-2d-art/tree/bd6afa5afcddfdf5b9ab147dec172a6dbe2ea265) distributes Kenney’s original art as individual files. The adapter verifies the release’s CC0 dedication, 157 original pack credits and complete SHA-256 file manifest. Its selected scope covers PNG sprite sheets, atlases and tile maps of up to 512 KiB. It uses the actual checked art as a thumbnail. Original OpenGameArt previews are outside this scope. The [OpenGameArt FAQ](https://opengameart.org/content/faq) explains that preview rights can differ from file rights.

Search `tiny city` to see [Kenney’s Tiny City](https://opengameart.org/content/tiny-city) or paste its [pinned tile map page](https://github.com/zuujis-cc0/opengameart-kenney-2d-art/blob/bd6afa5afcddfdf5b9ab147dec172a6dbe2ea265/tiny-city/kenney_tiny-city/Tilemap/tilemap.png). The release contributes 534 selected entries. The search results group equal SHA-256 values after ranking and retain each release’s credit and direct link in `same_content`. All files come from the pinned GitHub commit. OpenGameArt’s own catalog remains a manual route.

The same checks cover [Kenney’s sound releases](https://github.com/zuujis-cc0/opengameart-kenney-sound-effect/tree/675577412f226513294863c9a4ef8271f46cd7f2) and [3D releases](https://github.com/zuujis-cc0/opengameart-kenney-3d-art/tree/4e655b0fc74d981543fe3a8ab024ef546bc8f5e5). The current collection has 505 distinct sheets, 236 Ogg effects and jingles, and 2,818 model sets. Each model has GLB, FBX and OBJ choices. The OBJ includes its MTL. All three variants preserve `Textures/colormap.png` for the 2,816 textured models. Two transparent marbles have a glass material without a map. Every selected file, companion and individual preview has its own verified SHA-256 and must belong to the same original archive. Reuse preserves relative paths. Tested choices for `models--cube-pets--af2594bd1d5664d1` include GLB at 73,737 bytes, FBX at 157,753 bytes and OBJ at 36,678 bytes, each including dependencies. The jingle `cues--85-short-music-jingles--20243cf45c656b84` is 8,650 bytes and has a waveform derived from decoded audio.

[Quaternius’s Blender releases](https://github.com/zuujis-cc0/opengameart-quaternius-3d-art/tree/dda1b40070b1a3a40711713a373caf404405108d) have a separate source ID and original artist credit. All 55 selected nature, furniture, farm animal, animated animal and fish projects include Blender, FBX and static OBJ choices. A preview reads and checks the original Blender file, up to 1 MiB, then extracts its embedded thumbnail in memory. It never runs Blender or a project script. Live tests decoded 128 × 128 previews from Cat, Dolphin, Bed, Cow and Bush1. The [Animated Fish](https://opengameart.org/content/animated-fish) Dolphin project is 539,900 bytes. Its animated FBX is 130,796 bytes and its OBJ with MTL is 20,702 bytes. The SDK verified mesh data, FBX animation and separate reuse of each variant.

### Freesound ratings and WAV loops

The [Freesound Labs directory](https://labs.freesound.org/datasets/) identifies the [Freesound Loop Dataset 1.0](https://zenodo.org/records/3967852), published 30 July 2020. All 32 [reviewed WAVs](../crates/discovery/src/loops/members.rs) carry explicit CC0 dedications in the dataset’s `metadata.json`. A sound’s public page is its stable reference. Its original upload date is unknown here. The publish date, ratings, vote totals and download counts describe the dataset release. The [Freesound API](https://beta.freesound.org/docs/api/resources_apiv2.html) defines an average rating from 0 through 5. The release records 277 ratings and 27,339 downloads for the selected loops, including 53 ratings and 10,072 downloads for [Vicces1212’s Dubstep wobbles](https://freesound.org/people/Vicces1212/sounds/150088/). These numbers are historical. The release supplies BPM. The audio files contain mono 16-bit PCM at 44,100 Hz and 705,600 bit/s.

Metadata credit goes to Antonio Ramires, Frederic Font, Dmitry Bogdanov, Jordan B. L. Smith, Yi-Hsuan Yang, Joann Ching, Bo-Yu Chen, Yueh-Kao Wu, Hsu Wei-Han and Xavier Serra, [Freesound Loop Dataset, version 1.0](https://doi.org/10.5281/zenodo.3967852), 2020, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Mod Workshop selected individual records, normalized fields and computed waveform envelopes. The metadata license is recorded separately from each original sound’s CC0 license.

[Zenodo supports partial file access](https://blog.zenodo.org/2021/12/07/2021-12-07-hardening-our-service/). The adapter verifies the public record and retrieves only the 836,690 compressed bytes of the metadata member. Gallery previews use 120 measured peak heights per WAV. Playback or acquisition fetches the exact selected ZIP member, verifies its compressed SHA-256 and header, then checks the inflated byte count, CRC-32 and WAV SHA-256. The adapter refuses full-archive responses before reading their bodies. All 32 test ranges together total 4,603,907 bytes. The opt-in `historical_loop_metrics_and_selected_ranges` test checks the full metadata and eight WAVs at a time. Select groups 0 through 3 using `MW_LOOP_TEST_PAGE`, with a minute between runs to stay within the [guest request budget](https://developers.zenodo.org/#rate-limiting).

### Manual sources

Use a manual source when you obtained a file yourself and want its public listing attached to the library record. `manual_sources()` returns 16 general routes from the source directory with a supported operation and a short explanation. `manual_listing(url)` recognizes public item pages for 15 of them. It assigns a stable `manual-{provider}-{sha256}` identifier locally. Mixamo exports require manually recorded details. The listing parser rejects account routes, download keys, queries, fragments and encoded paths. It never sends a request or grants a license. Check the author, version, rights and any attribution requirements yourself.

The supported routes cover BlenderKit, Sketchfab, Fab, Kenney, OpenGameArt, Quaternius, itch.io, Mixamo, The Models Resource, The Sounds Resource, The Textures Resource, Freesound, GitHub, Hugging Face, Unity and Nexus Mods. A manually recorded URL does not add that site to live search. The separate private directory starts disabled. Explicit opt-in exposes only directory information with no automatic operation. Public lookup never reads that directory.

The `search_supported` flag and `manual_search_supported(id)` identify ten public browser searches. `manual_search(id, query)` builds an HTTPS destination locally. Only opening it sends the terms to the selected site. Enter up to 120 public keyword characters, including letters, numbers, spaces, hyphens, underscores, periods, commas, apostrophes, parentheses, ampersands or plus signs. Avoid private terms. Search addresses are excluded from saved listing provenance. Website results may include paid or restricted offers and follow the website’s filters.

| Account ID | Verified example | Scope |
|---|---|---|
| `blenderkit` | [Blendkit](https://www.blendkit.com/?query=forest) | Asset gallery |
| `sketchfab` | [Sketchfab](https://sketchfab.com/search?type=models&q=forest) | Model search, requires the site’s browser interface |
| `fab` | [Fab](https://www.fab.com/search?q=forest) | Marketplace |
| `kenney` | [Kenney](https://kenney.nl/assets?search=forest) | Asset packs |
| `oga` | [OpenGameArt](https://opengameart.org/art-search?keys=forest) | Art search |
| `itch` | [itch.io](https://itch.io/search?facets=c.2&q=forest) | Game assets facet |
| `freesound` | [Freesound](https://freesound.org/search/?q=forest) | Sounds |
| `github` | [GitHub](https://github.com/search?type=repositories&q=forest) | Repositories |
| `hugging-face` | [Hugging Face](https://huggingface.co/datasets?search=forest) | Datasets |
| `unity` | [Unity](https://assetstore.unity.com/search?q=forest) | Asset Store |

The checks verified public destinations and form parameters. Sketchfab returned a browser application shell. Its client-rendered results were outside the HTTP test. The [Sketchfab API Agreement](https://sketchfab.com/developers/terms) requires acceptance before using its API. For Quaternius, Mixamo, Nexus Mods and the three Resource archives, open the site and use its own controls. The private directory has no public query route.

Use the publisher’s normal account and delivery flow for [Sketchfab downloads](https://sketchfab.com/developers/download-api/guidelines), [Fab purchases](https://dev.epicgames.com/documentation/fab/purchasing-and-downloading-assets-in-fab), [Freesound originals](https://freesound.org/docs/api/authentication.html), [itch.io licenses](https://itch.io/docs/api/serverside) and [Mixamo exports](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html). Keep sign-in details and private links out of the library.

The [Blendkit service terms](https://www.blendkit.com/terms-and-conditions-2026/) describe supported integrations and subscription rights. Use [Blendkit’s official tools](https://www.blendkit.com/) for BlenderKit offers. This service is separate from Blender’s public asset libraries. Open [OpenGameArt](https://opengameart.org/) manually and review the individual asset terms. [Site staff caution about automated collection](https://opengameart.org/forumtopic/opengameart-api). For Quaternius, the [original animation pack page](https://quaternius.com/packs/universalanimationlibrary.html) distinguishes the free portion from paid files and source projects. Only import local files you are authorized to use.

These observations cover the provider’s published asset terms. Review any separate trademark, likeness, identity and third-party obligations for your intended use. [Creative Commons describes the limits of CC0](https://creativecommons.org/publicdomain/zero/1.0/). Provider metadata and software can have different terms.

## Rust integration

Use `mw_sdk::online` or the shared `mw_discovery` crate from a worker thread. The SDK’s normal acquisition path also checks the selected library for a matching item and imports the verified receipt into the [portable library](library-sdk.md).

```rust
use mw_discovery::{details, search_page, TransferControl};
use std::time::Duration;

fn inspect() -> Result<(), String> {
    let page = search_page("forest", &[], 36, 0);
    for source in &page.providers {
        println!("{} {} of {} next {:?}", source.source, source.returned, source.total, source.next_offset);
    }
    for warning in page.errors { eprintln!("{warning}"); }
    let item = details("ambientcg", "Wood099")?;
    let file = item.variants.iter().find(|v| v.id == "1K-JPG").ok_or("File unavailable")?;
    println!("{} {:?}", item.url, file.total_bytes());
    let _job = TransferControl::with_limits(8 << 20, Duration::from_secs(90));
    Ok(())
}
```

1. `search_page(query, sources, limit, offset)` returns up to 500 rows per source per call. Continue with each source’s `next_offset`. An empty source list selects all live adapters. Results are interleaved in provider order. Check both `errors` and `stale` for partial or last-known results. Only public search words belong in a query. A URL belongs in `from_url`.
2. `from_url` resolves an exact supported listing. `details` resolves current metadata and file choices. Use its output to review the original source, author, license, file size and included paths. Search metadata alone can lack final delivery information.
3. `preview` returns image bytes for the gallery. For a visible KayKit tile, `glb_preview` returns the individual verified model for local rendering. The audio adapters return a PNG waveform for verified Ogg or WAV clips. `audio_preview` returns the verified cue for explicit playback. `svg_preview` renders static vector art with external resource loading disabled. Large standalone release files can have no automatic preview.
4. After authorization, call `download_controlled(&item, variant_id, staging_dir, &control, progress)` or the restartable operation below. The staging directory must exist, be trusted and be free of parent traversal, symlinks and reparse points. The callback receives bytes and the total. Returning false cancels. Clone the control handle for `pause()`, `resume()` or terminal `cancel()`. Pauses are observed between reads. The optional byte limit covers the whole selection and deliberate pauses are excluded from its active time limit.
5. The receipt carries the main file, relative sibling files, observed metadata and SHA-256 digests. Preserve all dependencies when importing. The library owns ZIP inspection and extraction. Discovery never executes downloaded files. Its signature checks alone cannot establish that a file is safe.

Local catalog searches rank titles, keywords and descriptions in that order. Two-letter terms such as UI match whole words. Providers with their own search engines determine relevance and order within their pages.

`search_filtered_page(query, sources, limit, offset, &filter)` applies an `AssetFilter` to the requested page. Creator and kind use case-insensitive substring matching. Format matches exact extensions, variant IDs and named ZIP payloads. License matching recognizes CC0 aliases. Commercial use requires an explicit supported copyright license and evidence. Free access is a separate field. Only confirmed matches remain in `items`. Each provider’s `returned` count reflects those matches. `unchecked` counts records lacking required metadata. For example, Poly Haven lists its files on the detail route. `total` and `next_offset` still describe the original query. For a manual refresh call `apply_filter` on the refreshed result. Use `item.matches_filter(&filter)` to check a selected listing after retrieving details.

A paused stream releases its connection. Resuming requires consistent range boundaries, total length, a strong validator and a file checksum. The ambientCG delivery route can supply an immutable Backblaze file ID and [whole-object SHA-1 even on partial responses](https://www.backblaze.com/apidocs/b2-download-file-by-name). Where safe continuation is unavailable, the worker requests the file again from byte zero. The worker can recover up to two interruptions per file. Cancellation and ordinary failures discard the private staging directory. A completed receipt transfers responsibility for its files to the caller.

Public listing pages are cached in memory with 32 slots. Complete compact indexes stay fresh for 15 minutes, query pages for 90 seconds. `refresh_page` explicitly revalidates. Conditional GET uses ETags and modification dates where offered. A rate-limited provider honors `Retry-After`. No recurring refresh, browser profile or private data cache is created here.

### Resume after shutdown

The SDK uses a dedicated transfer folder at `.modworkshop/transfers` in each library. To host the same behavior directly, call `download_checkpointed(&item, variant_id, staging_dir, checkpoint_dir, &control, progress)`. Keep the checkpoint folder outside temporary staging. Each library reserves up to 4 GiB of file payload across 128 active or saved jobs, including dependencies. A full queue requires finishing or explicitly discarding a job. The SDK can transfer a single larger selection without persistence.

1. Call `suspend()` on shutdown and wait for each worker to finish. A suspended worker saves its last verified segment and exits. The terminal control handle cannot restart the job. Normal pause and resume use the current worker. Explicit cancellation discards the transfer’s own recognized cache files.
2. On reopening, `checkpoints(checkpoint_dir)` reports the saved source, listing, variant, byte count and total. `checkpoint_id(source, id, variant)` supplies the stable queue key. Resolve current details, confirm the selection and use a fresh control with the same checkpoint folder. Saved state cannot supply the network address or destination.
3. The worker checks the current selection, version, hashes and rights evidence, then rehashes the saved segments against the current file validator. It verifies complete files, relative dependencies and final content digests before delivery. If the offer changed, review it first. `discard_checkpoint(checkpoint_dir, key)` explicitly releases one inactive transfer. The worker refuses to use damaged data, shared file identities or linked paths.

Each completed 4 MiB segment is independently hashed and saved before advancing. An abrupt exit may lose the current in-memory tail. A provider that supplies insufficient evidence for recovery requires a fresh file transfer. The cache holds no authentication state or temporary delivery URL. Application restarts do not launch network requests through this crate.

## Verification and ownership

```powershell
cargo test -p mw-discovery
cargo test -p mw-discovery --lib public_site_icons_render_and_persist -- --ignored --nocapture
cargo test -p mw-discovery --test live -- --ignored --nocapture
cargo test -p mw-discovery --test restart -- --ignored --nocapture
cargo test -p mw-sdk --test restart -- --ignored --nocapture
cargo build -p mw
cargo test -p mw-discovery --test workshop_cli -- --ignored --nocapture
```

The restart checks use separate processes and isolated folders for an ambientCG ZIP, a Blender scene and a Poly Haven bundle. The SDK checks temporary library import, all three texture dependencies, SHA-256 verification, duplicate reuse and preservation of unrelated staging material. The CLI test verifies a native Blender file with 1,202 inspected data blocks and a KinemIQ ZIP with 37 hashed members. It also checks that extraction rejects both non-archives and existing destinations.

The live suite uses public HTTPS and a temporary directory under the workspace build root. It exercises search, filters, offset paging, previews, exact choices and SHA-256 verification. It checks Kitbitz, Kitpile, Godot, KayKit, Superpowers, Commons, Hugging Face and Blender link resolution, glTF and Blender dependencies, both discrepant and matching GLB sizes, animation and skin data, Git and LFS delivery, audio decoding and SVG rasterization. On Windows the discovery and SDK suites verified 48 distinct ordinary selections and all 32 selected ZIP ranges, including at least one file from every reviewed Blender library. One isolated SDK library retained twelve variants and verified their provenance, integrity and local reuse. The ambientCG ZIP resumed after 135,301 bytes and its SHA-256 matched the uninterrupted transfer. A blank query found 47,334 listings. A seventeen-source `forest` search returned 254 rows at 36 per provider and 1,386 matching listings. Counts can change as providers update their catalogs.

This is the asset-specific host binding for [R-0097](../spec/MASTER-SPEC.md#r-0097-canonical-shared-acquisition-engine--no-scraper-or-browser-fork). The reviewed Athena pin is `144c393a8c464115e8cfa30c5a336b1fe5e534ce`, including its [shared adapter standard](https://github.com/Herbertofury/Athena/blob/144c393a8c464115e8cfa30c5a336b1fe5e534ce/guidance/BROWSER_AND_SITE_ADAPTER_STANDARD.md) and [verified transfer experiment](https://github.com/Herbertofury/Athena/blob/144c393a8c464115e8cfa30c5a336b1fe5e534ce/engineering/experiments/provider-release-contract/verified-transfer.ts). The Rust binding enforces exact selections, source-specific routes and checksums in the host. The TypeScript experiment is not a runtime dependency. Upstream integration, cross-application contract verification, private sessions, marketplace checkout and full provider coverage remain separate acceptance work. Noxviola owns browser sessions. No browser compatibility is inferred from public API success.
