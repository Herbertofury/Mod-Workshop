# Native component comparison on Windows

**Decision, 12 December 2026.** Keep the current [Studio dependencies](../apps/studio/Cargo.toml) for this build. GPUI Fast took less time to construct gallery controls and more time to update a changing list. Both operations matter to the library. Only the existing pairing has [desktop qualification evidence](qualification.md) in this workspace. The next decision needs identical rendered interactions and retained behavior in the full application.

This is partial evidence for [R-0147](../spec/MASTER-SPEC.md#r-0147--native-gpui-host-and-implementation-selection). The [Tool Lab](../spec/tool-registry.json) retains the upstream revisions and the complete runtime proof requirements. None of these measurements qualifies an entire competing application.

## What ran

The same Rust executable used the same allocator, compiler settings and inputs for each alternative. It linked released crates with default features disabled. It opened no window and started no renderer. The release fixture contains [463 real catalog names](../spec/fixtures/fgda-v2026.12.01.json). Repeating the names creates a synthetic workload of 100,000 entries. The input hash is `98d2726eb2649596d289f1d62ed5091b9a3b4bb0a0f714f979512a8e83b0b5bf`.

| Work performed in one round | GPUI Pre 0.3.16 | GPUI 0.3.0 | GPUI Fast 0.1.22 |
|---|---:|---:|---:|
| Construct 100,000 shared labels | 4.677 / 7.672 | 4.676 / 6.759 | 4.669 / 7.299 |
| Request 8,192 scroll positions and construct 8,192 styled rows and 40,960 tiles | 8.075 / 13.720 | 8.152 / 13.126 | 6.294 / 10.549 |
| Initialize list state, replace 256 groups of 32 items and read back 4,096 scroll positions | 4.078 / 5.204 | 4.055 / 5.378 | 4.441 / 5.960 |

Cells show median / 95th percentile in milliseconds. Each of three processes ran six warmup rounds followed by 30 measured rounds in all six possible orders, equally often. This gives 90 observations per cell. The 95th percentile uses nearest rank. All candidates retained 100,000 items, matched every explicit list offset and returned the same sampled label-length and position checksum, `12648110379544857108`. Uniform scroll requests were issued without layout. The benchmark validates list offsets only in the final workload.

For the row workload, Fast took less time than Pre in 82 of 90 rounds. The median of the paired Fast / Pre ratios was 0.782. For list updates it took less time in 18 of 90 rounds, with a median ratio of 1.107. Repeated labels and synthetic changes do not predict actual image decoding, widget layout, disk access or event delivery.

### Command timings

Hyperfine 2.0.0 launched the same executable with one candidate per process. Each process parsed the fixture once, ran all three workloads six times and checked the result. The timer includes startup and destruction. Each of three runs used two warmups and ten timed launches per candidate and rotated the command order. All 90 timed launches exited successfully.

| Candidate | Mean ± sample SD in ms | Median / p95 in ms | Three group means in ms |
|---|---:|---:|---:|
| GPUI Pre | 124.58 ± 8.71 | 120.41 / 139.07 | 135.54, 118.19, 119.99 |
| GPUI | 128.83 ± 10.58 | 127.64 / 149.18 | 128.91, 137.39, 120.18 |
| GPUI Fast | 118.82 ± 10.69 | 115.81 / 143.26 | 130.43, 116.03, 109.98 |

The host ran Windows 11 Pro build 22631, x86-64 MSVC, Intel Core i9-13900K and Rust 1.100.1. Normal concurrent work continued. The group means show substantial variation. The RTX 4090 was outside the measured path. The results establish neither a startup guarantee for Studio nor a frame-rate advantage.

## Compatibility and selection

| Candidate or design reference | Finding at the reviewed revision | Remaining decision |
|---|---|---|
| [GPUI Kit 0.13.0](https://docs.rs/crate/gpui-kit/0.13.0/features) and [GPUI Pre 0.3.16](https://docs.rs/crate/gpui-pre/0.3.16) | Released Kit uses the exact Pre dependency by default. The existing [lockfile](../Cargo.lock) selects this pairing. | Retain it for the first release qualification. Keep a measured fallback when changing dependencies. |
| [Official GPUI 0.3.0](https://docs.rs/crate/gpui/0.3.0) and [Zed](https://github.com/zed-industries/zed/blob/7d0c075aec33f8adcf0dd800eaf02e3ab7d1a586/Cargo.toml) | The released list and uniform-list modules have identical bytes to Pre. The released GPUI revision is `531fd5d`. Zed references `66c3bc7`. The [Kit development manifest](https://github.com/longbridge/gpui-kit/blob/c21e755cb4af6e97a74315eea2a9c40884eb2abc/Cargo.toml) selects official 0.3.0. | Qualify the complete released Kit, component and platform combination together before adopting an upgrade. |
| [GPUI Fast 0.1.22](https://docs.rs/crate/gpui-fast/0.1.22) | Kit has a separate feature that selects the Fast implementation and companion crates. The direct Studio dependency must also match. | Compare real layout, redraw, idle load and input latency under both correct feature sets. |
| [Fusion](https://github.com/cradiy/gpui-fusion/tree/343388927459765a6b91b33f4e01b792150aaf18), [Community Edition](https://github.com/gpui-ce/gpui-ce/tree/87d41b9010ec7967382caec58d039a533c9e4d82), [WGPUI](https://github.com/ks-kelleher/wgpui/tree/f7247d31a675be5faf0a988c19ee04dbf006cf75), [wgpu](https://github.com/gfx-rs/wgpu/tree/f872ef51a4c01cdb0a2de7e9240d917ee9d5d2cb) | Each has a separate dependency graph. CE selects its own 0.4.0 crate. WGPUI 0.4.1 declares composite terms. wgpu supplies graphics APIs. | Validate the compatible widget and windowing layers separately. Compare equivalent visual output, accessibility, media, driver support and recovery. |
| [Skwir](https://github.com/skwir-org/skwir/tree/308e310c8b59db7cd32a2831b3032b3694910b82), [Spacedrive](https://github.com/spacedriveapp/spacedrive/tree/8d732054e89a7db61c9bbb2e56bf37273eaa88d3), [Curio](https://github.com/Erehr/curio/tree/9e0c84ee5c00f66fd80105cb07c78b93e30f0cdc), [Atlas](https://github.com/neondeex/atlas-filemanager/tree/439578cde692a2c1075c933dcf113bcbbd03a9a8) | Skwir uses local GPUI paths. Spacedrive pins a distinct 0.2.2 fork. Curio uses Tauri 2. Atlas excludes vendored GPUI CE paths from its workspace. | Compare directory traversal, sorting, watched updates, offline search and previews against the same file tree. Curio and Atlas declare GPL-3.0-only and AGPL-3.0-or-later respectively. Review behavior independently. |
| [OpenDAL](https://github.com/apache/opendal/blob/fde05fb1c3d2321b93720a6b0783d130bcfc88d0/core/Cargo.toml), [Tantivy](https://github.com/quickwit-oss/tantivy/tree/ce201d5ed094d9fc220d872f3ee48f28a77839e3), [FastEmbed](https://github.com/anush008/fastembed-rs/tree/7404ea3aa56e666cd4555726990c29b595a1ab55) | The source manifests identify 0.60.0, 0.27.0 and 7.8.2 respectively. Their roles differ. | Check range transfers and recovery, index commit and reload behavior, then optional model inference. Require explicit model provenance, local execution controls and measured search quality. |
| [OxideEngine](https://github.com/oxide-engine/engine/tree/86a63fc29da970ea3a5b516bc26726df24cfab5d) and [Renzora](https://github.com/renzora/engine/tree/d6dd7a9bc3ba45305cb056d713872208aeec59fb) | OxideEngine selects Bevy 0.20.1 and Pre 0.3.15. Renzora points at a local Bevy tree. | Compare scene round trips, editor play, undo and asset identity without moving ownership of the Workshop world. |

The three measured crate manifests and released Kit declare Apache-2.0. Package notices, assets, transitive dependencies and application licenses warrant separate review. No comparator application was installed or benchmarked. A complete test must include identical full-library scenes, cold and warm start, time to first useful image, scroll latency and frame distributions, memory and GPU use, multiple DPI settings, focus, keyboard support, cancellation and state recovery. The application and graphics comparisons remain open.

## Reproduction

The test used the modified development tree based on [0d8e5bb](https://github.com/Herbertofury/Mod-Workshop/commit/0d8e5bb7ba56c309c31542cfd3e3393798575e06). Its only product input is the fixture above. The source and isolated benchmark manifest follow. The original local measurements remain in `target/gpui-evidence` as `final1.csv` through `final3.csv` and Hyperfine's `hyperfine1.json` through `hyperfine3.json`. Keep these files independent of the production build.

| Input | SHA-256 |
|---|---|
| Benchmark source | `0903de48483e6ae6f9f8b03c6cd212537d2c0c6bb340193b278c727e3fa24914` |
| Benchmark manifest | `533ac6be2b77021bd4caea46818adb0d5228052e0e2c8f1664dff2290392e35c` |
| Isolated lockfile | `bf7754bf508de0a43978c5de59488f196b3acae27af10206fb8ffdee9abded3f` |
| GPUI Pre package | `1187be100b89c72fde97a3cff45523ea097e8bce74e798d9395f96fdda0ff01c` |
| GPUI package | `92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c` |
| GPUI Fast package | `0000afd34f9b52f967d3a77ccc6d9c6316b7c8478c3630e4ed6afe4df2633ad3` |

For a clean replay, save the two blocks below with UTF-8 encoding and LF endings under `target/gpui-evidence`. Run from the workspace root with the pinned Rust toolchain and required dependencies already cached. Use the retained isolated lockfile or run `cargo generate-lockfile --offline --manifest-path target/gpui-evidence/Cargo.toml` and check its hash. Record a new environment if dependency resolution differs. Keep new measurements separate from earlier data.

```powershell
$dir = "target/gpui-evidence"
$env:TEMP = $env:TMP = (Resolve-Path -LiteralPath $dir).Path
$env:CARGO_TARGET_DIR = Join-Path $env:TMP "build"
$cargoArgs = @("bench", "--manifest-path", "$dir/Cargo.toml", "--bench", "directory",
               "--offline", "--locked", "-j", "4", "--no-run", "--message-format=json")
$bin = cargo @cargoArgs | ForEach-Object { ($_ | ConvertFrom-Json).executable } |
    Where-Object { $_ } | ForEach-Object { (Resolve-Path -LiteralPath $_ -Relative).Replace('\','/') }
if ($LASTEXITCODE -or !$bin) { throw "Benchmark build failed" }
$names = "gpui-pre", "gpui", "gpui-fast"
$out = Join-Path $dir ("replay-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $out
foreach ($i in 0..2) {
    & $bin > "$out/final$($i+1).csv"
    if ($LASTEXITCODE) { throw "Correctness check failed" }
    $jobs = 0..2 | ForEach-Object { '"{0}" {1}' -f $bin,$names[($i+$_)%3] }
    hyperfine --shell=none --warmup 2 --runs 10 --style basic --export-json "$out/hyperfine$($i+1).json" @jobs
    if ($LASTEXITCODE) { throw "Process benchmark failed" }
}
```

<details>
<summary>Isolated Cargo.toml</summary>

```toml
[workspace]
resolver = "3"

[package]
name = "workshop-gpui-evidence"
edition = "2024"
version = "0.0.0"
publish = false

[[bench]]
name = "directory"
path = "directory.rs"
harness = false

[dev-dependencies]
pre = { package = "gpui-pre", version = "=0.3.16", default-features = false }
fast = { package = "gpui-fast", version = "=0.1.22", default-features = false }
official = { package = "gpui", version = "=0.3.0", default-features = false }
serde_json = "=1.0.157"

[profile.bench]
opt-level = 2
debug = 0
codegen-units = 16
incremental = false
```

</details>

<details>
<summary>directory.rs</summary>

```rust
use std::{hint::black_box, time::Instant};
const FEED: &[u8] = include_bytes!("../../spec/fixtures/fgda-v2026.12.01.json");
const ROWS: usize = 100_000;
const RUNS: usize = 30;
const WARM: usize = 6;

// Never construct an application, window or renderer. The three calls use the same Rust body.
macro_rules! candidate {
    ($name:ident, $ui:ident) => {
        fn $name(names: &[String]) -> ([u128; 3], u64) {
            use $ui::{
                ListAlignment, ListOffset, ListState, ScrollStrategy, SharedString, Styled,
                UniformListScrollHandle, div, px,
            };
            let mut checksum = 0u64;
            let begin = Instant::now();
            let mut labels = Vec::with_capacity(ROWS);
            for title in names.iter().cycle().take(ROWS) {
                labels.push(SharedString::from(title.clone()));
            }
            assert_eq!(labels.len(), ROWS);
            let label_ns = begin.elapsed().as_nanos();

            let begin = Instant::now();
            let scroll = UniformListScrollHandle::new();
            for i in 0..8_192usize {
                let position = i * 7_919 % (ROWS - 5);
                scroll.scroll_to_item(position, ScrollStrategy::Nearest);
                black_box(&scroll);
                let start = position;
                let row = div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .h(px(208.))
                    .pb(px(10.))
                    .gap(px(10.))
                    .px(px(14.));
                black_box(row);
                for label in &labels[start..start + 5] {
                    let tile = div().flex().flex_col().w(px(192.)).h(px(198.));
                    checksum = checksum.wrapping_mul(131).wrapping_add(label.len() as u64);
                    black_box((tile, label.clone()));
                }
            }
            let row_ns = begin.elapsed().as_nanos();

            let begin = Instant::now();
            let list = ListState::new(0, ListAlignment::Top, px(180.));
            list.reset_with_uniform_height(ROWS, px(68.));
            for i in 0..4_096usize {
                let index = (i * 7_919) % (ROWS - 32);
                if i % 16 == 0 {
                    list.splice(index..index + 32, 32);
                }
                list.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(4.),
                });
                let current = list.logical_scroll_top();
                assert_eq!(current.item_ix, index);
                assert_eq!(current.offset_in_item, px(4.));
                checksum = checksum
                    .wrapping_mul(131)
                    .wrapping_add(current.item_ix as u64);
            }
            assert_eq!(list.item_count(), ROWS);
            let list_ns = begin.elapsed().as_nanos();
            black_box((labels, list));
            ([label_ns, row_ns, list_ns], checksum)
        }
    };
}
candidate!(baseline, pre);
candidate!(release, official);
candidate!(alternate, fast);

fn main() {
    let data: serde_json::Value = serde_json::from_slice(FEED).unwrap();
    let names: Vec<_> = data["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names.len(), 463);
    let variants = ["gpui-pre", "gpui", "gpui-fast"];
    if let Some(which) = std::env::args().nth(1).filter(|a| a != "--bench") {
        if which == "--help" {
            println!("directory [gpui-pre|gpui|gpui-fast]");
            return;
        }
        let id = variants
            .iter()
            .position(|v| *v == which)
            .expect("unknown candidate");
        let selected = [baseline, release, alternate][id];
        for _ in 0..6 {
            let (elapsed, checksum) = selected(black_box(&names));
            black_box(elapsed);
            assert_eq!(checksum, 12648110379544857108);
        }
        println!("{which} 6 12648110379544857108");
        return;
    }
    let order = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [1, 0, 2],
        [0, 2, 1],
    ];
    let mut expected = None;
    println!("round,order,crate,labels_ns,rows_ns,list_ns,checksum");
    for round in 0..WARM + RUNS {
        for (pos, which) in order[round % order.len()].into_iter().enumerate() {
            let ([a, b, c], hash) = [baseline, release, alternate][which](black_box(&names));
            assert_eq!(*expected.get_or_insert(hash), hash);
            if round >= WARM {
                println!(
                    "{},{},{},{a},{b},{c},{hash}",
                    round - WARM + 1,
                    pos + 1,
                    variants[which]
                );
            }
        }
    }
}
```

</details>
