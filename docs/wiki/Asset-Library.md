# Asset Library — preserve the master

```mermaid
graph TD
  M[Immutable original bytes + provenance] --> S[Skyrim derivative]
  M --> F[Fallout derivative]
  M --> T[Sims 4 derivative]
  M --> G[Standalone game derivative]
  M --> R[Restore exact original]
```

Use one master across every project. Asset identity is content-addressed SHA-256; provenance and rights are separate record identities, so identical bytes from different sources do not silently merge ownership. Derivative manifests record source identity, target profile/build, recipe and explicit quality changes. The vault retains originals and verifies both source and derivative. No target-specific texture, topology, animation, material or audio transformation may mutate the master. The first implementation stores and verifies bytes, not game-native conversion.

## Planned studio library

- Beautiful searchable 3D, texture, animation, sound, document and material collections with direct preview, metadata, tags, source links and version history.
- Compare master and generated variants side by side, with geometry, texture, channel, rig, animation, compression and quality deltas. Warn on unsupported or lossy changes before applying them.
- Generate directly from the original master instead of transcoding an already degraded derivative. Preserve original editable source alongside lossless interchange representations; never claim an interchange export is lossless if it drops data.
- Drag into game-specific and original-game scenes, preview in live runtime, build per target, track dependency closure and verify outputs.
- Local-first, content-addressed deduplication, explicit export/share rights, backup/restore and reference-safe garbage collection. Unknown rights never imply permission to distribute.
