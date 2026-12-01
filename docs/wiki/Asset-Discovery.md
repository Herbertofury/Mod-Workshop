# Asset Discovery

**Flagship workspace: discover, compare, acquire and use assets across free, paid and creator marketplaces.**

This is an early implementation checkpoint. The offline public research directory is not a live federated asset search, a verified source adapter or a purchase service.

[Interactive offline design prototype](https://github.com/Herbertofury/Mod-Workshop/blob/main/docs/asset-discovery.html) · [Machine-readable source directory](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/asset-source-registry.json) · [Full specification](https://github.com/Herbertofury/Mod-Workshop/blob/main/spec/MASTER-SPEC.md)

## Coverage

- 232 named public source seeds (46 with first-party source or documentation evidence, 186 leads).
- 463 pinned upstream catalog record identities; 325 asset-source leads and 138 tool leads, overlapping the seed directory. Full upstream metadata and license audit remain open.
- Zero qualified live adapters at this checkpoint. Provider cost hints are not item prices. Verify the exact asset license and entitlement, not just the marketplace.

## Native CLI

```sh
cargo run -p mw -- catalog status
cargo run -p mw -- catalog sources --query "Poly Haven"
cargo run -p mw -- catalog sources --category "UI & design"
cargo run -p mw -- catalog leads --query kenney
```

Every result is available in JSON without a fixed result cap. Agent tools will consume the same canonical source and acquisition services rather than maintain another scraper.

## Shared implementation

Noxviola owns browser technology; Athena coordinates shared site/provider acquisition and transfer; Modding-Knowledge owns mod-domain metadata. Workshop owns its asset-specific offer, rights, immutable masters, target derivatives, GUI and authoring workflows. Compare the existing shared acquisition implementations and upstream reusable fixes. Use permitted APIs, supported OAuth and normal user-browser flows; no unsupported automation or access-control bypass. Downloads require exact asset rights and entitlement. Paid checkout requires approval of the exact offer; no automatic charges.

## Studio expansion

Game and app design share the same assets, including UI/HUDs, fonts, icons, motion, sound, 2D/3D and templates. The application-authoring target includes native Rust app building and supported app modification with backups and verified standalone exports. The current prototype simulates artwork, prices, rights and transactions. Live acquisition, native docking, project placement and app export are implementation goals, not verified features.

The complete r005 private IIS retains original design inputs, research, acceptance and QA. Public source excludes private bookmarks and screenshots.
