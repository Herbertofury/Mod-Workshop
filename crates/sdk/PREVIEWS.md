# Native asset previews

Load assets on a worker thread. Reuse the loaded model or media across frames. The SDK returns ordinary RGBA pixels. A host using BGRA swaps red and blue once before display.

```rust
use mw_library::{Asset, Library};
use mw_sdk::{Result, mesh::{Model, View}, preview::Media};

fn frame(lib: &Library, model: &Asset, sky: &Asset, seconds: f32)
    -> Result<image::RgbaImage>
{
    let lighting = Media::load(lib, sky)?.lighting();
    let mesh = Model::load(lib, model)?;
    let clip = mesh.clips().first();
    mesh.render_view(&View {
        lighting,
        clip: clip.map(|_| 0),
        time: clip.map_or(0., |c| seconds.rem_euclid(c.duration.max(0.001))),
        pan: [0.03, 0.],
        ..View::default()
    })
}
```

## Models

`mesh::Model` produces a 640 × 640 transparent DX12 image. The active model, readback buffer and render targets persist across camera changes. Posing uses the original rest bounds so a moving subject stays in the same coordinate system. Yaw, pitch and light azimuth use radians. Pan is a fraction of the viewport, positive right and down. Exposure uses stops. Increment yaw to make a turntable.

- Select a source material by its zero-based index in `materials()`. The renderer reads PNG, JPEG or WebP layers, UV sets 0 and 1, per-map transforms, base color, metallic and roughness, tangent-space normal, occlusion and emissive inputs. It supports unlit materials and alpha masks. Blended materials use a visibility threshold. Clearcoat, transmission, sorted transparency, compressed mesh extensions and photorealistic reflections require an authoring renderer.
- GLB, glTF and compatible VRM files support indexed triangles, strips, fans and sparse attributes. The player handles stepped, linear and cubic transform and weight tracks, the first four joint influences, an in-front joint display and node levels from MSFT_lod. Level zero is the original model. Use `clips()`, `joint_count()`, `morph_count()`, `texture_count()` and `lod_count()` to populate controls. Clip time clamps at the source endpoints. A nonzero morph value overrides the selected target. Zero restores the source weight.
- OBJ, STL, PLY and supported FBX geometry use static previews. TextureCraft projects with a checked embedded mesh can expose static geometry or a self-contained GLB. Use the document engine to inspect authoring materials.
- The model file limit is 96 MiB. Companion files must match the registered bundle. The loader rejects external URLs and unlisted paths. It accepts bounded embedded base64 data. Limits include 3 million expanded vertices, 64 material images and 96 megapixels of combined source imagery.

The lighting controls use nine RGB coefficients computed from the selected HDR or EXR map. The projection includes all pixels, weighted by solid angle, and caches the result. A copy survives unloading the image. The shader approximates diffuse light and broad reflections. Clear `View.lighting` to restore the studio setup. The implementation follows the [glTF material and animation conventions](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html) and the [low-order irradiance method](https://graphics.stanford.edu/papers/envmap/envmap.pdf).

## Media

`preview::Media::supports` selects self-contained decoders. Call `Media::load` once and `render(&preview::Settings)` at frame time.

| Input | Controls and bounds |
| --- | --- |
| HDR and EXR | Equirectangular or perspective view, pan, zoom, yaw, pitch and exposure. Radiance RGBE environments over 16 megapixels use bounded scanline decoding with a 2048-pixel maximum preview edge. Large maps require modern scanline compression. |
| PNG, JPEG, TGA, GIF, BMP, WebP and APNG | Grid columns, rows and frames per second select a sprite. Animated inputs retain frame delays. The sequence limit is 480 frames and 96 MiB of retained pixels. |
| WAV, AIFF, Ogg Vorbis, MP3, FLAC, AAC and supported M4A tracks | Peak and RMS waveform with gain, zoom and playhead. The analysis limit is 72 million channel samples. Playback belongs to the host. |

Use explicit actions for the following two paths. Gallery reads never launch a workstation process. After the first successful request, `preview::local` can reuse a cached poster.

- `Media::load_video(lib, asset, workstation, start)` opens a verified local descriptor with the pinned FFmpeg program. The input permits [seekable descriptor access](https://ffmpeg.org/ffmpeg-protocols.html#fd) only. The output uses a pipe. MP4, MOV, M4V, MKV, WebM and AVI inputs up to 512 MiB can produce up to six seconds of silent 512 × 288 video at 15 fps. `start()` is absolute, `duration()` is the decoded window and `Settings.time` loops within that window. Load the next window at the sum of the first two values.
- `Media::load_document(lib, asset, workstation)` requests a TextureCraft or PhotoCraft preview. `load_document_view` adds yaw, pitch and a UV switch. The library verifies a short-lived snapshot and checks package contents before dispatch. PhotoCraft uses the saved composite when available. The local engine can flatten eligible self-contained layered projects. TextureCraft uses explicit Vulkan adapter selection, with a CPU path-tracing fallback for 3D and an OpenGL fallback for UV. The launcher isolates its configuration and scratch folders, ignores saved TextureCraft preferences and bounds each attempt. Oversized, linked or unfamiliar document structures can require manual inspection.

## Verification

The ordinary tests cover generated inputs and rejection cases. The ignored tests require the named local equipment or generated fixtures. All fixture files belong under the workspace target directory. No personal library is needed.

To reproduce the complete format and preview suite, register Blender, TextureCraft, PhotoCraft, FFmpeg and FFprobe in the workstation. Use a DX12-capable machine with Rust, Node and `mw` on PATH and the locked dependencies cached.

```powershell
$env:MW_PREVIEW_CLI = (Get-Command mw -CommandType Application).Source
cargo test --locked --offline -p mw-library --test preview_fixtures -- --ignored --nocapture
```

The runner generates original media and geometry in a temporary directory under this workspace’s `target`, runs the suites below and the library format tests, then removes the temporary files. Blender starts with factory settings and automatic script execution disabled.

| Test | Evidence |
| --- | --- |
| `mesh_preview` | Two-color texture, packed maps, UV transforms, sparse morphs, LOD, joint overlay, lighting reversal, camera and pose changes. The two-joint Blender export test compares five frames of a GLB against a separate glTF, buffer and PNG, then tests a changed companion in a disposable library. |
| `preview_media` | HDR and EXR, an 8192 × 4096 RGBE environment, PCM waveform, 2 × 2 atlas and real codec timing. |
| `preview_video` | Five video containers, seeks against an eight-second generated 30 fps clip, end-of-file and binary identity checks. |
| `preview_documents` | Embedded and reconstructed PhotoCraft images, TextureCraft cube, painted cube and embedded OBJ at two angles plus UV. |
| `preview_replay` | Fixed 36-frame and dense 96-frame DX12 orbits, including synthetic OBJ import and sampled image hashing. |

The final local lighting build averaged 721.0 ms versus 792.8 ms for the original 24,200-triangle orbit and 1.276 s versus 1.417 s for the 96,800-triangle orbit. These are process wall times across ten Hyperfine runs per command after two warmups, using the development profile on one workstation. Earlier smaller runs showed greater variation. The raw files are `target/preview-evidence/orbit-lighting.json` and `orbit-dense-lighting.json`. In a direct static comparison of 36 frames, 21 of 58,982,400 channel values changed by a single 8-bit step and alpha matched exactly.
