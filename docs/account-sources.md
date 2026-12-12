# Find a provider account

In **Accounts → Websites**, each sign-in appears once. Expand **GitHub** to see its repositories or **itch.io** for its creator pages. Search for a creator, project or username to reveal the matching links. **Visit** opens a listed child in the provider’s Workshop profile. **Sign-ins only** hides sites without a verified login link.

The desktop includes one local Open3DLab Network shortcut for the three private providers. Searching for `smut`, `smutba.se` or `sfmlab` selects that particular site. **Sign in** enables the selected site. **Private sources** manages access and local files. The public CLI directory, search adapters and agent catalog exclude private sources.

Run `mw account sites --grouped` for the same 237 provider groups, `mw account sites --sign-ins-only` for 101 distinct sign-in destinations, or `mw account sites --grouped --query LimeZu` for a nested match. The original route identifiers remain valid.

Use `mw account sites` for the public directory. Add `--query github`, `--query fab` or another source name to narrow it. This command reads the bundled directory offline. It does not open a session, inspect browser state or start a transfer.

The 12 December 2026 review found 281 public rows after collapsing exact home and login aliases. Of these, 145 have account entry links. Projects on the same host often share a login. This leaves **101 distinct public account destinations** and **9 distinct library or purchase destinations**. These rows represent 283 public IDs. The pairs `polyhaven` and `poly-haven`, and `huggingface` and `hugging-face`, each share one row. The count measures links. A provider’s sign-in page may ask for a new account, consent, a supported browser or another verification step.

For the GitHub CLI bridge, see [accounts and public saves](account-sync.md). An existing OS keyring profile passed read-only GitHub checks. The [website pane](workshop-browser.md) restored one synthetic local profile and kept a second separate. Website logins, persistent provider sessions and client authorization require separate evidence.

## Use the links

1. Open `home` for the provider or project. Follow `login` only when you intend to use that account. If `login` is absent, follow the provider’s own controls and the row’s `note`. Public catalogs often need no account.
2. Use `library` for the provider’s purchases, downloads or orders. Missing links mean no direct account-specific library URL was verified. A listing or sign-in never establishes that you own a file.
3. Review `help` for provider instructions and `evidence` for the observed site or documentation. Verify creator terms, licensing and file edition before following [the supported acquisition steps](source-integrations.md). Keep private receipts, recovery links, authorization values and one-time codes out of project metadata.

| Provider | Account and library entry | Scope |
| --- | --- | --- |
| Blender | [Blender ID](https://id.blender.org/about) and [Extensions](https://extensions.blender.org/asset-libraries/) | Public libraries can be used without signing in. The Extensions site starts its own Blender ID redirect. |
| Blendkit | [Sign in](https://www.blendkit.com/accounts/login/) and [official add-on guide](https://www.blendkit.com/docs/) | Check the plan for the exact item. This account is separate from Blender ID. |
| Sketchfab | [Log in](https://sketchfab.com/login) and [help](https://help.sketchfab.com/en/) | Check whether the creator enabled downloads. |
| Fab | [My Library](https://www.fab.com/library) and [Epic’s guide](https://dev.epicgames.com/documentation/en-us/fab/purchasing-and-downloading-assets-in-fab) | Fab starts the Epic Games sign-in and may require accepting terms. |
| Unity | [Unity ID](https://id.unity.com/) and [My Assets](https://assetstore.unity.com/account/assets) | Check the correct organization and use [Unity’s documented workflow](https://docs.unity3d.com/6000.4/Documentation/Manual/AssetPackagesOrganize.html). |
| itch.io | [Log in](https://itch.io/login), [Purchases](https://itch.io/my-purchases) and [support](https://itch.io/support) | A creator page uses the host account. Keep individual order URLs private. |
| GitHub | [Web sign-in](https://github.com/login) and [account guide](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-authentication-to-github) | The optional GitHub CLI bridge uses its own existing profile. Its [qualification evidence](qualification.md) is separate from a web sign-in. |
| Godot Asset Library | [Sign in](https://godotengine.org/asset-library/login) and [official library guide](https://docs.godotengine.org/en/stable/community/asset_library/using_assetlib.html) | Public KayKit project pages are accessible without an account. Check each project's license and Godot version. |
| Kitpile | [Sign in](https://kitpile.com/en/login) and [FAQ](https://kitpile.com/en/faq) | Public downloads work without an account. Uploads require an email code on the official site. |
| Hugging Face | [Hub login](https://huggingface.co/login) and [security guide](https://huggingface.co/docs/hub/en/security) | Public data selections work independently. Follow dataset-specific access instructions for other files. |
| Nexus Mods | [Log in](https://users.nexusmods.com/auth/sign_in) and [download history instructions](https://help.nexusmods.com/article/50-where-can-i-find-my-download-history) | Choose Mods, then My Stuff and Download history. |
| mod.io | [Games directory](https://mod.io/g) and [account instructions](https://support.mod.io/hc/en-us/articles/9110718302607-How-do-I-create-a-mod-io-account) | Choose Log in on the games directory and use the provider linked to your game. |
| Mixamo | [Mixamo](https://www.mixamo.com/), [Adobe account](https://account.adobe.com/) and [export FAQ](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html) | Select the character or motion and export through Mixamo. |
| Freesound | [Original site](https://freesound.org/home/login/) and [help](https://freesound.org/help/faq/) | [The loop dataset](https://zenodo.org/records/3967852) has a separate [Zenodo account](https://zenodo.org/login/). Check recording rights individually. |

A `public` row describes a public resource. A `browser` row uses provider-controlled account access. An `official-client` row also points to a workflow in the publisher’s software. A `review` row gives a starting page or documentation where more verification is needed. The site can change its controls without notice. Use a supported browser for personal sign-in. Do not enter credentials into an unqualified preview renderer.

Four unresolved leads and the [closed FreePD service](https://freepd.com/) remain historical records. No account route is provided for them. The public view excludes individually controlled sites. Their review was limited to official account entry and network terms. Anonymous renderer checks showed the account form controls on all three sites. No private library, asset or profile was requested.

## Evidence record

The following JSON records public evidence for [the route directory](../spec/account-routes.json). Each ID under `observed_entry` represents one unique URL. Other IDs sharing it appear in `shared_login`. The original `login` and `library` fields remain authoritative for each ID. Null values mean no direct route was confirmed.

- `provider_page` records an official sign-in or account page identified by its title, controls or published account route.
- `provider_redirect` records an unsigned request that led to the provider’s own sign-in or designated identity service. Only the stable starting URL is retained.
- `provider_link` records an account control, documented launcher or account portal published by the provider. This also covers script-driven pages and sites that declined automated requests. For example, itch.io and The Sounds Resource expose their account link on the official site, while a separate unsigned request to the form was denied.
- `observed_library_entry` records the provider’s library link or its sign-in redirect. No purchases, orders or membership state were read.

```json
{
  "schema": 1,
  "checked_on": "2026-12-12",
  "public_rows": 281,
  "public_login_destinations": 101,
  "public_library_destinations": 9,
  "observed_entry": {
    "provider_page": ["3dtexel", "ambientcg", "audiojungle", "bigsoundbank", "blender-studio", "blenderkit", "blendswap", "booth", "builtbybit", "buymeacoffee", "ccmixter", "chunkfactory", "creative-market", "creativetim", "da-font", "daz", "drawkit", "elite-creatures", "envato", "figma", "fmod", "fontawesome", "framer", "free-music-archive", "free3d", "freesound", "freesound-loops", "gamedev-market", "github", "gitlab", "godot-library", "godot-shaders", "graphicriver", "gumroad", "hangar", "huggingface", "jinxxy", "kitpile", "kofi", "lemonsqueezy", "mcmodels", "mcpedl", "minecraft-maps", "minecraft-marketplace", "minecraft-schematics", "minemev", "moddb", "models-resource", "modrinth", "musopen", "myminifactory", "nexus", "openstreetmap", "patreon", "payhip", "pexels", "planet-minecraft", "poly-pizza", "polymart", "renderosity", "rive", "schematic-studio", "shapes", "sketchfab", "sonniss", "spigotmc", "steam-workshop", "subscribestar", "superhive", "svgator", "tailwindplus", "textures-com", "textures-resource", "themeforest", "thingiverse", "tsr", "unsplash", "untitled-ui", "usgs", "webflow", "zapsplat"],
    "provider_redirect": ["3dassets", "blender", "fab", "syntystore", "unity"],
    "provider_link": ["archive", "boom", "hypage", "itch", "material-maker", "mixamo", "modio", "myfonts", "opentopography", "penpot", "reallusion", "rokoko", "sounds-resource", "splice", "vrchat"]
  },
  "shared_login": {
    "github": ["awesome-gamedev", "duelyst-sprites", "fgda", "gdq-sprites", "github-icons", "hotpot", "jammyfu", "kelvin-pixels", "lpc-revised", "madjin", "magictools", "oga-kenney", "oga-quaternius", "openmoji", "pinball-common", "pinball-hdrp", "pinball-parts", "shooter-asset-library", "superpowers", "teamgravity", "tiddybub"],
    "huggingface": ["hugging-face"],
    "blender": ["blender-extensions"],
    "itch": ["0x72", "ansimuz", "brackeys", "disven-ui", "etahoshi-gui", "finalbossblues", "kaykit", "limezu", "ludicarts-platform", "luizmelo", "mayosplash", "penzilla", "piepzeru", "pixel-frog", "pvfx-foundry", "seliel", "szadiart"],
    "mixamo": ["adobe-fonts", "substance"],
    "gumroad": ["blackspire-nature"],
    "reallusion": ["actorcore", "reallusion-market"]
  },
  "observed_library_entry": ["creative-market", "daz", "elite-creatures", "fab", "gumroad", "itch", "lemonsqueezy", "patreon", "unity"],
  "successful_sign_ins": [],
  "signed_in_library_reads": [],
  "restored_website_sessions": []
}
```

To recheck the local contract, run `cargo test --locked --offline -p mw-sdk directory::tests`. The SDK validates the HTTPS routes, rejects credentials and query strings, checks the private boundary and requires all compiled discovery and manual IDs to resolve. Recheck each first-party destination before expanding a route’s claims. A later authenticated result needs separate proof for the exact account method, browser or official client and build.
