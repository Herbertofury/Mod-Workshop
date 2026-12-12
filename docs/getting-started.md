# Mod Workshop for Windows

## Start with the library

Open **Mod Workshop** from Start or the desktop. The toolbar switches between Discover, Library, Browser, Downloads, Map, Tools and Accounts. Preferences is the sliders button. Choose **Open or create library** to select a dedicated folder with enough room. The CLI and desktop share the selection. Pick a previously opened root to switch back.

1. Try `forest` in **Discover**. Pick a source at the left or leave **All sources** selected. **Free assets only** starts on. Positive rights filters exclude unknown permissions. Inspect the publisher, terms and file size for the variant you want.
2. Download that selection. In Downloads, pause, resume, retry or prioritize waiting jobs. A matching, verified receipt reuses the stored original. Automatic intake currently requires verified free CC0 offers from a supported adapter.
3. Select **Library** to work offline. Try `format:glb`, `author:"Rob Tuytel"`, `rating:>=4` or `tag:forest -format:zip`. Select a result to inspect its provenance and technical data, preview it, add notes and organize it into virtual collections. Save a query with its bookmark. Pin two items to compare.
4. Import files you are authorized to use. Dropping files into the window makes managed copies. Linking a directory indexes files in place. If a folder contains mixed material, start with individual files. Keep delivery links and purchase details private.
5. Keep the **entire library**, including `.modworkshop`, together on a move. Reopen and verify the destination before retiring anything. **Rebuild index from manifests** recreates search records. Linked files still require external originals. Use `mw library relink ID PATH` after moving one. Use `mw library repair ID PATH` for a missing managed original with the same hash.

| Shortcut | Action |
| --- | --- |
| Ctrl+F | Focus search |
| Ctrl+1 / Ctrl+2 | Discover / Library |
| Ctrl+B / Ctrl+I | Toggle sidebar / inspector |
| Arrows | Select when the gallery has focus |
| Enter or Space / Esc | Open a preview / return to gallery |
| Space in preview | Play or pause a clip, or turn a static model |
| Left / Right in preview | Previous / next asset |
| F11 in preview | Toggle the expanded viewport |
| R / W in preview | Reset camera / toggle wireframe |

## Inspect a model, image or recording

Double-click a tile, click the inspector image or press Enter. Drag a model to orbit, hold Shift and drag to pan, and scroll to zoom. Choose a motion or the rest pose from the lower menu. The playhead seeks through clips. The material, skeleton, shape and detail controls depend on what the asset contains. Turntable motion can run alongside a clip. A preview uses a bounded local render and leaves the source unchanged.

Choose a sprite grid and frame rate on a still image. On an HDR or EXR, choose **Perspective** to look around and **Use for model lighting** to light subsequent model previews in this workspace. Open a local video explicitly to generate its poster. Audio and video use verified FFmpeg tools for playback. A checked video can play across six-second buffers. If playback stalls, the timeline pauses while the next segment loads. Selecting another asset stops the previous stream.

See [Creative recipes](creative-recipes.md) to make static meshes, collision shapes and sprite atlases.

## Sort, save and sync

Use the **Relevance** dropdown above the results to choose a field. The arrow reverses its direction. Source rank follows the order supplied by each source within the results loaded so far. User rating comes from the community, while My rating uses your one to five stars. Select the same star again to clear it. Quality uses declared pixels or a labeled edition. Downloads, likes and publication dates have their own options. Missing data falls to the end in either direction. The inspector identifies historical snapshot dates when supplied.

In Discover, select a listing and click **Save** or **Save creator**. Enter a collection name before saving to group links. Open Accounts → Saved to find the links again. This list is separate from the star on a downloaded local file. Accounts → Websites searches the account directory. **Get site icons** contacts the displayed public sites for missing artwork and caches small verified PNGs. A globe marks sites with unavailable artwork.

**Accounts → Websites** shows one sign-in per shared login page. Expand itch.io to see individual creators, or GitHub for repositories. Search also finds those nested pages. Choose **Sign-ins only** to hide sites without a login. Use **Sign in** and complete the official form. Return with **Visit** and the same profile. The [integrated browser](workshop-browser.md) and your external browser keep separate sessions. The site controls session lifetime and any second factor. Search Websites for `smut`, `sfmlab` or `open3dlab` to select a domain in the shared Open3DLab Network row. **Sign in** enables that site. Use the case-sensitive username, check **Remember Me** and choose **Visit** when returning. Accounts → Private sources manages each site's access and can link a project permalink to a file acquired with permission. Private material stays outside default public results and exports.

**Sync from GitHub** imports public stars and followed creators using an active GitHub CLI keyring profile. **Sync from Hugging Face** reads public likes, collections and follows. Supply a public handle, or leave it blank for the official hf client's current account. Browser sign-in and CLI sign-in are independent. Records are separated by library, provider and profile. Review conflicts before accepting a remote removal. These sync actions never modify the website.

```powershell
mw account sites --grouped --query "LimeZu"
mw account sites --sign-ins-only
mw account sites --query "Blender"
mw account artwork polyhaven --fetch
mw account hf-status
mw saved pull-github
mw saved list --provider github --kind creator
mw saved pull-hf --profile HANDLE
mw saved list --provider hugging-face --account HANDLE --kind collection
mw saved review --provider github
mw library sorts
mw library search forest --online --sort downloads --order desc
```

## Work through the CLI

With `mw.exe` on PATH, run these in PowerShell 7. Replace uppercase placeholders with the values in the preceding output.

```powershell
mw --help
mw library sources
mw library search forest --online --providers polyhaven,ambientcg --free --limit 5
mw library details SOURCE ITEM
mw library plan SOURCE ITEM VARIANT
mw library download SOURCE ITEM VARIANT --max-bytes 16777216
mw library inspect ID
mw library verify ID
mw preview capture ID
mw library similar ID
```

Review the terms, filenames, dependencies and size in the plan. A plan from an unscoped client reports its read-only authorization. The explicit download command grants one selection. A byte limit covers that file and its dependencies.

For an authorized original obtained elsewhere, try `mw library manual-sources`, then `mw library manual-listing PUBLIC_ITEM_URL`. Import with `mw library import FILE --listing PUBLIC_ITEM_URL --creator NAME`. The URL is recognized offline. User-entered licenses remain unverified. Add `--link` to leave the file in place. For multi-file originals, preserve the original archive or provide the authorized dependencies explicitly through the SDK.

## Connect an existing creative workstation

```powershell
mw app scan "D:\Creative Tools"
mw app list
mw app probe blender
mw app run blender -- --version
mw app recipes ID
mw app convert ID glb-lod50
mw app open blender --asset ID
mw app collect blender ID OUTPUT_FILE --recipe "Mesh edit" --quality "Hand-retouched normals"
```

The scan recognizes known workstation layouts. For independent programs, use `mw app register ID FULL_PATH_TO_EXE --editor FULL_PATH_TO_GUI`. Registration records executable hashes. Review new versions before replacing a binding. Direct runs forward the arguments after the double dash to the vendor program, inherit its streams, wait for completion and return its exit code. Use trusted commands only.

A GUI handoff prepares an editable copy. The editor remains under your control. Collect the intended output explicitly. Fixed conversion recipes import their own outputs as derivatives.

## Connect an agent

Read the [agent instructions](../skills/cli-anything-mod-workshop/SKILL.md). Use `mw library schema` for tool definitions. The local API command `mw library call` accepts a method and JSON object. An MCP client can launch this configuration.

```json
{
  "mcpServers": {
    "mod-workshop": {
      "command": "mw",
      "args": ["library", "mcp"]
    }
  }
}
```

Run `scope` to check permissions. Only add flags needed for the current job. Use `--allow-download polyhaven --max-bytes 16777216` for bounded acquisition, `--allow-edit` for annotations, `--allow-convert` for fixed recipes, `--import-from FOLDER` for intake, or `--export-to FOLDER` for new projects. Supply a [progress token](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/progress) to receive download events. Close stdin when done.

Use `semantic_search` and `related_assets` for [offline discovery](intelligence.md). Review `suggest_metadata` before calling `apply_metadata` with edit scope. For the [separate agent bookmark list](library-sdk.md#agent-bookmarks), `saved_list` requires `--allow-saved`. Its `save` and `unsave` methods require both `--allow-saved` and `--allow-edit`. These methods have no access to personal saved items, provider profiles or synced follows.

To check [GitHub readiness](account-sync.md) without returning a profile name or email, grant `--allow-account-status` and call `account_status` with `{}`. The check uses the bound GitHub CLI and can contact GitHub. The agent cannot switch accounts, start sign-in or change stars and follows through this check.

## Reuse selected assets

```powershell
mw library export MyProject --project Harbor --reference ID
mw library resolve-project MyProject/assets.json
mw scene new Harbor.json --harbor --name Harbor
mw scene place Harbor.json ID --at 2 0 4
mw scene validate Harbor.json --assets --play
mw scene plan Harbor.json
mw scene web Harbor.json HarborGame
node HarborGame/preview.mjs
```

References resolve against the existing library. Web export makes a self-contained package for the selected scene. Run the last command only for a trusted export. Open its printed loopback URL. Use WASD and Space to collect the bells. The embedded editor can change the map and export JSON. Ctrl+C closes the preview. [Scene SDK](scene-sdk.md) covers runtime installation, prefabs and troubleshooting.

## Arrange a workspace

Choose **Layout** for gallery, live preview, browser and combined views. **Split** in the browser adds a second independent reference pane. Drag a divider to resize the panels. Short panes use a list to keep the selected file visible. Use **Layout** to store up to three panel arrangements, duplicate or pin a catalog tab, change its group color, or open it in another window. Detached windows share library files and leave the primary workspace settings alone.

Use Ctrl+T for a library tab, Ctrl+Tab and Ctrl+Shift+Tab to cycle, Ctrl+W to close an unpinned tab and Ctrl+N for another window. Drag a tab to reorder it. Ctrl+B toggles the sidebar and Ctrl+I the inspector. On small screens these controls open a panel over the gallery. Escape dismisses it. With a browser page focused, browser shortcuts take precedence.

In Discover, the source menu lists the native catalogs first. Under **Search on the website**, select a publisher to open its public search for your current keywords. The site receives those words only when you choose it. The site decides how to display results and what can be downloaded.

## Accounts and the optional browser

Public catalogs work without an account. For approved GitHub pack checks, bind a trusted GitHub CLI using `mw account github bind` with the absolute executable path. Use `mw account github status`, `mw account github packs` and `mw account github check PACK`. Use the official interactive terminal workflow for account changes. This profile is shared with other GitHub CLI clients. The broker cannot retrieve authentication secrets. Use the separate account pane for sign-in and keep private URLs out of public browser tabs.

## Install or update a source build

Use the pinned Rust toolchain through rustup, MSVC, Windows SDK, Git and PowerShell 7. From the repository root run `./scripts/install-local.ps1 -StartMenu -DesktopShortcut`. The default location is `%LOCALAPPDATA%\Programs\Mod Workshop`. Use `-InstallDirectory` for a dedicated directory. `-CliLinkDirectory` creates a link in an existing user bin directory that supports symlinks. `-Library` and `-Workstation` are optional.

Build web support first with `./crates/scene/web/build.ps1` and add `-WithWeb` to the installer. For the optional native host, build `cargo build --locked -p mw --features noxviola-browser`, then run `./scripts/build-browser.ps1` and install with `-WithBrowser`. Review [third-party conditions](third-party.md) before distributing any build.

Close the app and repeat the installer with the same options for updates. It checks existing files against the installation receipt, protects local changes and verifies the new hashes. The library lives outside the deployment. See [qualification](qualification.md) for tested workflows and open limitations.
