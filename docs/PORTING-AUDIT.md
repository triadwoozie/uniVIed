# Porting audit: unified memory and RDNA 2

Status: complete for the sources listed below.
Date: 2026-12-13.
Base: `skuza-oss/vodka` `v0.7.0`, commit `ad61e45734ef790fe2de3f16e425eb566e48fc2d`.
Fork HEAD at audit time: `ff0ef27e` (`0x1681` classification plus docs and agent rules).

This document audits three downstream sources against the current `crates/larp-*`
tree and sorts every candidate change into three tiers:

- Tier 1: safe, high impact, and implementable in this tree now.
- Tier 2: conditional on measurements after a baseline run.
- Tier 3: do not port, because the change is superseded, is Windows-specific, or
  already caused a regression in its own source tree.

The audit is deliberately conservative. The archive is a different memory
architecture from `larp`: the archive's runtime owns Vulkan, while `uniVIed`
reaches the GPU through D3D12 and `vkd3d-proton`. An idea that worked in the
archive is not automatically portable.

## 1. Sources audited

| Source | What it is | How it was read |
| --- | --- | --- |
| `/home/triadwoozie/Pictures/gtavi-benchmarks/research` | Notes, benchmark summaries and experiment logs for the pre-vodka VIctory stack | Every note and every `round-*/bench-summary.json` |
| `uniVIed-pre-vodka-backup.bundle` | Pre-vodka `victory-gpu` / `victory-hle` / `victory-shader` history | Fetched into temporary `refs/audit/*`, read with `git log` and `git show`, refs and fetched tags removed afterwards |
| `arnoudstorm/VIctory-cycle-vi`, branch `fix/laptop-low-memory` | Low-memory changes for a 16 GB laptop with a Radeon 780M | Commit messages, diffs and the branch's own switch documentation |

Code audited in this tree: `crates/larp-gpu` (`shadow.rs`, `shadow/objdirect.rs`,
`heapfeed.rs`, `heapfeed/direct.rs`, `host.rs`, `hostmem.rs`, `cardmem.rs`,
`texheap.rs`, `heaps.rs`, `ownedslab.rs`, `residency.rs`, `pager.rs`, `watch.rs`,
`pipeline.rs`, `pipeline/make.rs`, `pipeline/manifest.rs`, `bufobj.rs`),
`crates/larp-hle/src/modules/xmem.rs`, `crates/larp-shader/src/emit/mod.rs`, and
`apps/larp/src/main.rs`.

## 2. Baseline evidence from the research archive

The archive's numbers come from the pre-vodka VIctory stack, not from `larp`, so
they are not a benchmark of this fork. They are useful because the pressure shape
is the same: one 16 GiB pool shared by the CPU and an RDNA 2 iGPU, a title sized
for a console, and a host layer that keeps extra copies.

Valid rounds with a clean exit:

| Round | Profile | FPS median | Frame ms median | Peak GTT MB | Min avail MB | Drawn draws max | Waiting textures max | Full upload rechecks avg | Preparing ms avg |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 101 | performance | 13.65 | 73.24 | 9660 | 123 | 2914.7 | 13458 | 6128.1 | 173.68 |
| 153 | performance | 13.38 | 74.76 | 9494 | 297 | 3423.8 | 13382 | 9260.2 | 185.98 |
| 157 | power-saver | 3.24 | 308.68 | 9643 | 220 | 3560.7 | 16559 | 10085.1 | 167.31 |
| 158 | power-saver, tight texture placement | 3.59 | 278.17 | 9183 | 502 | 3239.3 | 16002 | 9593.6 | 203.98 |

What the archive consistently reports:

- GTT peaks at 9.2 to 9.7 GB of the 16 GiB pool, and free memory falls below
  150 MB at the worst point. Swap use of 3 to 4.3 GB appears in the same runs.
  The title is not short of one resource; it is at the edge of the whole pool.
- The CPU side is the limiter under pressure, not shader throughput. Up to
  16.5k textures are waiting, 6.1k to 10.1k full-upload rechecks run per frame,
  and preparing takes 130 to 235 ms per frame.
- The 680M reports `gfx1035` and about 1.6 GHz average sclk. The archive's RDNA 2
  shader work (the classifier forms and the fixed-function path) is relevant,
  but every memory finding transfers better than any micro-optimisation.
- The archive's own RADV measurements warn that a 1.5 GiB `userptr` import added
  15 to 45 ms per submit. Stable, long-lived imports are cheap; many small
  imports and re-imports are not. This is a warning against a naive zero-copy
  port, not an argument for one.
- vkd3d-proton's per-compile working set is the reason the archive capped live
  compiles. The archive used 3, then 4, live APU compiles.

The archive's `KEEP_FREE=4608` is a scope `MemoryMax`, not a live reserve, and it
was later identified as premature eviction pressure. It is not a model for this
tree.

## 3. What the tree already contains

Several archive changes are already present in `larp`, sometimes in a better
form. These should be verified, not re-ported:

| Archive change | `larp` equivalent | State |
| --- | --- | --- |
| `0x1681` RDNA 2 classification | `larp_shader::emit::rdna2_device` (`emit/mod.rs:689`) and `glass_safe_device` (`pipeline/make.rs:2087`) | Landed in `ff0ef27e` |
| Idle DXIL release (`f32415e0`) | `LARP_SHED_DXIL`, `pipeline::shed_dxil` (`pipeline.rs:138`), `Translated::dxil` (`pipeline.rs:214`), reload from the disk cache | Landed, default on |
| Live-compile cap (`8f6b8020`) | `memory_cap` returns 4 at 16 GiB, AMD capped at 8, `fit_to_free_ram` allows one worker per 1.5 GiB free (`pipeline/make.rs:2128`, `2165`, `2171`) | Landed, stricter than the archive |
| Lasting wait / single-strike recovery (`e2fd7638`) | `Pending::lasting`, `wait_lasting`, `bump`, `claim` (`pipeline/make.rs:852`, `1149`, `1169`, `1196`) | Landed, more developed than `dropped_once` |
| `null_page`/`zeros` guard | `shadow::in_null_page` (`shadow.rs:4837`), `shadow::zeros` (`shadow.rs:4844`), `draw::root_view` (`draw.rs:2650`) | Landed |
| Worker stack headroom | `pipeline::worker_builder` (`pipeline.rs:1285`): 8 MiB native, 64 MiB when `on_wine()` | Already above the archive's 16 MiB |
| GPU upload heap probe | `Host::card_mapped_supported` (`host.rs:16265`) reads `D3D12_OPTIONS16::GPUUploadHeapSupported` | Present |
| Direct fed heap | `LARP_HEAP_DIRECT`, `heapfeed/direct.rs`, `heapfeed::direct_wanted` (`heapfeed.rs:68`) | Present, default off |
| Direct buffer objects | `LARP_OBJECT_DIRECT`, `bufobj::direct_wanted` (`bufobj.rs:72`), `shadow/objdirect.rs` | Present, default off |
| Card-visible accounting of GPU upload heaps | `hostmem::place_of` (`hostmem.rs:156`) maps `D3D12_HEAP_TYPE_GPU_UPLOAD` to `Place::Card` | Present, so direct paths do not double-count |

The archive's `f32415e0` had two halves. The DXIL half is ported. The container
half (dropping `Shader::container`) is intentionally not ported: `larp` keeps
containers because `pipeline::reload_dxil` needs the container bytes to reload a
shed DXIL blob without re-pinning the shader. Dropping containers would break
that reload path and would not free much on a run where most containers are
small. Do not port it.

## 4. Tier 1: safe, high impact

### T1.1 UMA single-backing for write-only data (the real zero-copy win)

This is the core of the unified-memory request, and it is already implemented;
what is missing is a default-on policy for UMA hosts.

The archive's `fix/laptop-low-memory` branch reports no `45%` figure. Its own
numbers are: card use at the start screen 2,051 -> 1,524 MB and private bytes
6,785 -> 6,046 MB with lazy command lists, and title-filled textures 1.55 ->
0.2 GB with eviction. The 45% claim must therefore be evaluated structurally,
not cited as a measurement.

The structural duplicate in `larp` is larger than 45% for the largest buffers.
For every title buffer at or above `CARD_LEAST` (1 MiB), `shadow::mirrored`
(`shadow.rs:5467`) makes:

1. a PC-side staging buffer in write-back system memory (`ownedslab::shadow_buffer`
   or `Host::shared_buffer`), which `Shadow::data` maps and which the CPU fills;
2. a card-side buffer (`shadow::card_for`, `shadow.rs:323`) that shaders read;
3. for a buffer whose writes are declared, a second full card-side buffer
   (`Card::before`, `shadow.rs:200`) holding the bytes as of the previous
   submission.

A written 1 GiB title buffer can therefore cost close to 3 GiB of the shared
16 GiB pool. That is the pressure the research saw.

How much of it can be removed through D3D12:

- The archive could alias the same physical pages into a cached CPU mapping and a
  GPU-visible allocation because it owned a patched RADV and used `userptr` plus
  the `MEMORY_ALIAS_INFO_RADV` extension. `uniVIed` reaches the GPU only through
  `vkd3d-proton`, which exposes no such alias. Full page-level deduplication is
  not reachable from the D3D12 surface, and pretending otherwise would be a
  large, fragile patch.
- `D3D12_HEAP_TYPE_GPU_UPLOAD` does give one allocation that is both
  CPU-mapped and card-resident, and `larp` already uses it in
  `Host::card_mapped_buffer_as` (`host.rs:16283`) and
  `Host::uav_buffer_in_mapped_heap` (`host.rs:16507`). It is write-combined,
  which is fine for data the CPU only writes and wrong for the staging copy that
  `Shadow::data` reads. The existing `shadow::window_mapped_for`
  (`shadow.rs:433`) already uses this path for windows.

The portable Tier 1 change is to stop keeping a redundant host shadow on the
paths that are write-only:

- `LARP_HEAP_DIRECT=1`: the fed graphics heap is a GPU upload buffer, and
  announcements are written in place (`heapfeed/direct.rs`). No queued copy, no
  copy-queue wait.
- `LARP_OBJECT_DIRECT=1`: a buffer object's copy is GPU upload memory written in
  place at write-lock close (`shadow/objdirect.rs`). No upload staging copy.

Both are correct by construction under the existing stripe and epoch protocol,
and both already account as `Place::Card`.

Landed: both default on when the host reports UMA and
`card_mapped_supported()` is true, with `=0` as the explicit off switch. The
UMA bit is stored on `Host` (`host.rs`, next to `shadow_od`) from the
`D3D12_FEATURE_ARCHITECTURE1.UMA` query; `host::direct_switch` parses the
environment and `host::uma_direct_allowed` answers the default. `host_for` logs
the resolved state once as `host device: unified memory copy policy`.

On Wine the UMA bit is unreliable: `vkd3d-proton` derives it from Vulkan's
heap layout and reports false on RADV APUs, where device-local memory and GTT
are separate heaps. There `create` replaces it with
`D3D12_OPTIONS16::GPUUploadHeapSupported`, a memory type that is both
device-local and host-visible, which is the property the direct paths use.
Native Windows keeps the `ARCHITECTURE1::UMA` answer.

Verification before enabling by default:

- Confirm `card_mapped_supported()` is true under the Proton build in use. If
  `vkd3d-proton` reports `GPUUploadHeapSupported = false`, the switches fall back
  to the copy queue and nothing regresses; the log line in
  `heapfeed/direct.rs` will say which path ran.
- Run one foreground pass with `LARP_HEAP_DIRECT=1 LARP_OBJECT_DIRECT=1` and the
  buffer-note diagnostics. Acceptance is no visual corruption, no new device
  removal, `min_avail` not worse, and `preparing_ms` not worse.
- Only then flip the default for UMA.

What is explicitly not Tier 1: dropping the PC staging side or the `Card::before`
twin by aliasing pages. See Tier 2 for the only safe reduction of `before`.

### T1.2 RDNA 2 `0x1681` classification

Already landed and verified by tests:

- `rdna2_device` (`crates/larp-shader/src/emit/mod.rs:689`) matches
  `0x73A0..=0x73FF`, `0x7420..=0x743F` and `0x1681`.
- `glass_safe_device` (`crates/larp-gpu/src/pipeline/make.rs:2087`) includes
  `0x1681`, so the car-glass prepass is on by default on the 680M.
- `kills_go_on_default_for` consequently defaults off for this device, matching
  the RX 6000 behaviour.

No further device-id work is required. Do not broaden the range to other APUs
(`0x164E` Raphael, Van Gogh, Mendocino) without a separate device test; the
archive has no evidence for those.

### T1.3 RADV pipeline worker stack

No change is required under Proton. `pipeline::worker_builder`
(`pipeline.rs:1285`) reserves 64 MiB when `on_wine()` is true, and every
pipeline compile worker is spawned through it (`pipeline/make.rs:2516`). The
archive's `16 * 1024 * 1024` is below the current Wine default, so hard-coding
it would be a downgrade.

The remaining default-stack threads in `pipeline/blobs.rs` are disk writers and
blob scanners; they do not call `vkCreate*Pipelines`. If a future stack fault is
observed on one of them, route it through `worker_builder()` rather than adding
a second constant. `LARP_WORKER_STACK_MB` is already in `RUNTIME_ONLY`
(`pipeline/manifest.rs:97`), so changing it cannot invalidate the PSO cache.

### T1.4 mimalloc arena purge

The archive's `f4dbda3a` adds `port_heap::collect(force)` around
`mi_collect(force)` and calls it from the host sweep under pressure. `larp` uses
mimalloc v3 as the process allocator (`apps/larp/src/main.rs:33`), already tunes
`mi_option_purge_delay` to 200 ms and `mi_option_page_commit_on_demand` to 1
(`main.rs:40-76`), and has no explicit collection call. Purge delay alone leaves
freed pages in the arena until the timer fires, which is exactly when a 16 GiB
APU needs them back.

Port shape:

- Bind `mi_collect` beside the existing `mi_option_set_default` declaration
  (`apps/larp/src/main.rs`, the `unsafe extern "C"` block), or add a small
  `port_heap` module in `larp-gpu`.
- Call it from `host::sweep` (`host.rs:770`), next to `shadow::let_go_idle` and
  `heaps::trim_idle_card_spare`, only when a pressure predicate is true. The
  concrete signals already in the tree are
  `cardmem::figures().is_some_and(|f| f.used > f.target())` and
  `cardmem::tight_budget()` (`cardmem.rs:584`); use one of them, or the host RAM
  floor (`host::shadow_ram_ok`, `host.rs:690`), rather than adding a timer.
  `collect(true)` is a synchronous purge; calling it every second
  unconditionally would add churn for no benefit.
- `mi_collect` operates on the calling thread's heap in mimalloc v3. The sweep
  runs on the submission thread, which is the thread that allocates the
  per-frame buffers, so this is the right thread. Do not expect it to collect
  translation workers' arenas; they keep their own heaps and return pages on the
  purge timer.

Risk: low. It changes no allocation semantics, no shader, and no PSO key.

Landed: `crates/larp-gpu/src/port_heap.rs` binds `mi_collect` beside a
`collect(force)`, and `host::sweep` calls it when
`cardmem::figures().is_some_and(|f| f.used > f.target())` or
`cardmem::tight_budget()` holds, forcing only while over the target. The
`larp-gpu` crate depends on `mimalloc` so the symbol is on the link line for
every binary.

### T1.5 Release of temporary shader-translation allocations

The DXIL half is already done and on by default (`LARP_SHED_DXIL`,
`pipeline::shed_dxil`). Translations allocate their IR, bitcode writer and
temporary vectors on the translation worker and drop them when the translation
returns; there is no long-lived translation scratch pool in
`larp-shader` (the `thread_local` entries in `emit/` are small rule/flag cells,
not byte buffers). The remaining retained bytes are the mimalloc arenas
addressed by T1.4.

Therefore: no new shader-allocation release path is needed. Verify that
`LARP_SHED_DXIL` is not disabled in the launch environment, and let T1.4 handle
the arena pages.

### T1.6 PSO cache safety of Tier 1

This was checked explicitly, because a memory change that invalidates
`blobs-*` or `warm-manifest-v1.bin` would cost more than it saves.

- `pipeline/make::key_of` (`pipeline/make.rs:627`) hashes only the stage, the
  shader container hash and `GraphicsState::describe`. No memory switch feeds it.
- `pipeline/manifest::identity_now` (`pipeline/manifest.rs:518`) hashes the exe,
  translation settings, post-processing settings, diagnostics, replacements,
  samplers, module bytes and every `LARP_*`/`VKD3D_*` environment variable that
  is not listed in `RUNTIME_ONLY` (`pipeline/manifest.rs:58-149`).
- `LARP_HEAP_DIRECT`, `LARP_OBJECT_DIRECT`, `LARP_SHED_DXIL`,
  `LARP_WORKER_STACK_MB`, `LARP_ASYNC_RESIDENT`, `LARP_HOST_RAM_FLOOR_MB` and the
  other runtime knobs are already in `RUNTIME_ONLY`. Enabling them cannot rename
  a blob or change the warm manifest identity.
- `LARP_TEX_BLOCK_MB` is not in `RUNTIME_ONLY`. Setting it changes the warm
  manifest identity, so it must not be used as an ad-hoc tuning knob in a run
  whose cache is meant to stay warm. This is a pre-existing trap, not something
  introduced by this audit.

Acceptance check for any Tier 1 change: the `blobs-*` names in the cache and the
32-byte manifest identity must be byte-identical before and after the change on
the same build.

## 5. Tier 2: conditional, post-baseline

Adopt these only if a baseline foreground run shows host RSS plus RADV GTT above
about 14.5 GiB, or if the specific symptom named below appears.

### T2.1 Card budget and texture-heap tuning

`cardmem` (`cards` budget, target, reserve) and `texheap` already adapt to the
reported budget: target is `budget - max(budget / 32, 160 MiB)`, reserve is
`budget / 16` clamped to 256 MiB..1 GiB (`cardmem.rs:125-145`), and
`texheap::select_block_size` (`texheap.rs:104`) uses 32 MiB blocks under 10 GiB
or under 4 GiB of target use and 128 MiB blocks above 12 GiB. The archive's
`400/464 MiB` and `448/512 MiB` governors are not directly portable: they are
absolute constants for a different allocator and a different card budget.

If, and only if, the baseline shows the card at its target while free host memory
is still healthy, consider a lower reserve floor or a smaller `BLOCK_STREAMING`.
Do not transplant the archive's absolute numbers. `heaps::SPARE_IDLE_MS`
(`heaps.rs:67`) already releases an empty card spare after 5 seconds.

### T2.2 `Card::before` twin reduction

For buffers whose declared write ranges cover only a small part of the buffer,
the `before` twin is still allocated at full size. A safe reduction is to keep
the twin only for the 64 KiB pieces a declaration actually touched, keyed by
piece index, instead of for the whole buffer. This preserves the compare
semantics and avoids the page-aliasing problem. It is a design change with real
risk in the copy-back path; do it only if `Card::before` bytes are a measured
share of the 14.5 GiB. Do not attempt a hash-only `before` in the first pass;
the card compare would have to change with it.

### T2.3 `xmem::Section::take` allocation under the mapping lock

`Section::take` (`crates/larp-hle/src/modules/xmem.rs:508`) lazily allocates the
`Places.taken` bitmap inside the section lock. This is the same pattern the
archive's `16216345` fixes by grouping remaps. The bitmap is small relative to a
section, but it is an allocation inside a lock that the title's mapping path
holds. Allocate the bitmap when the section is created, or reserve it before
taking the lock. Low risk, small win; do it only if xmem stalls appear.

### T2.4 Pipeline drop recovery

`dropped_once` from `e2fd7638` is superseded by `Pending::lasting`,
`wait_lasting` and `bump`. Do not port the archive's version. Revisit only if a
run's "made after drops" line shows the same pipeline dropped repeatedly despite
the lasting wait.

### T2.5 Null-page widening

`shadow::in_null_page` and `shadow::zeros` cover the first 64 KiB. The archive's
diagnostics found asks at 0, 2 and 7 only. If a run's `NULL_ASKS` grows, the
correct fix is to find the root view that names the low address, not to widen
the zero buffer.

## 6. Tier 3: do not port

| Candidate | Source | Why not |
| --- | --- | --- |
| Lazy command lists, prelude pool, broken-list skip | `fix/laptop-low-memory` (`VICTORY_LAZY_LISTS`, `VICTORY_PRELUDE_POOL`, `VICTORY_SKIP_BROKEN_LISTS`) | Windows WDDM workarounds for list creation and `E_OUTOFMEMORY`. `larp` already thins lists and pools preludes (`list/thin.rs`), and the 780M device-removal trigger has no counterpart under `vkd3d-proton`. |
| `VICTORY_EVICT_SHOWN` and aggressive texture eviction | `fix/laptop-low-memory`, research rounds that dropped ground and indoor geometry | Evicting host slots for shown textures caused missing ground, missing indoor windows and flicker. The research explicitly rejected aggressive eviction. |
| `KEEP_FREE=4608`/`1536`, 12 GiB GTT, 4 GiB carve-out constants | research notes | Absolute constants for other machines and other allocators. `larp` reads the adapter budget and its own `--stream-budget`/`--card-budget`. |
| `VICTORY_PARTS_ONE_CALL` (#330) | research, round 138/139 | Aborted at 500 s in its own tree. |
| `VICTORY_KEEP_HOST_BUFFERS` (#332) | research, round 140 | FPS fell from 5.30 to 3.91; reverted. |
| DirectStorage 16-worker scaling (#334) | research, round 103 | Aborted at 270 s, 6.19 FPS, 100 C on the USB drive path. Only the `watch.rs` chunking part was kept, and that part is unrelated to UMA. |
| Descriptor spans (#304), shader clustering (#305), exact-name pipeline gate (#335) | research, rounds 105/106 | Regressions: 9,825 MB GTT with 110 MB free and 6.58 FPS; abort with 361.7% CPU; load stalls. |
| Typed null-UAV classifier / R32_UINT lowering (#819) | `e2fd7638`, `0c2c5f00`, reverted by `e4839623` | Reverted upstream because it broke ambient lighting. `LARP_CLASSIFIER_UINT` is opt-in and off; leave it off. |
| `RADV_PERFTEST=nogttspill` | research notes | High OOM risk on a small carve-out; a diagnostic, not a default. |
| `VKD3D_CONFIG` feature-disabling flags | research notes | `AGENTS.md` forbids them; they disable features rather than fixing memory. |
| Compile-time pause loops polling `MemAvailable` or swap | archive and research | Explicitly banned by `AGENTS.md`; fix the concurrency cap instead. |
| Ambient `cs_5_0` / serialized root-signature changes | `upstream-diff-audit.md` | Black-sky risk. |
| Patched-RADV `userptr` / `MEMORY_ALIAS_INFO_RADV` aliasing | `fix/laptop-low-memory` and research | Not reachable through `vkd3d-proton`. A Vulkan-native port would replace the host layer, not improve it. |
| VIctory residency cooldowns and pool gating (`37576e82`, `6bdf8980`, `0af9e4b5`, `76ff4aff`) | archive bundle | They tune a page-migration engine between PC and card. `larp`'s `pager.rs` is not that engine: streamed memory lives in the title's arena with no per-page PC/card migration, and the GPU side is fed by shadows and pieces. The mechanism the commits tune does not exist here. |

## 7. Acceptance gates and measurement plan

Any Tier 1 port must clear all of these on the reference machine (Ryzen 7
7735HS, Radeon 680M `0x1681`, 16 GiB, 1024 MiB UMA carve-out):

- `RUN_EXIT=0`, foreground, no device removal, no shader-compile errors.
- Median FPS at least 12.5, with no regression against the previous fork build;
  frame-time p99 no worse than the previous build on the same save.
- Peak host RSS plus RADV GTT no higher than the previous build. Tier 2 is
  considered only above 14.5 GiB combined.
- No missing walls, ground or indoor windows in the curated screenshots; no
  black sky and no flicker.
- `preparing_ms` and full-upload rechecks no worse; a memory win that increases
  rechecks is not a win.
- The `blobs-*` names and the warm-manifest identity are unchanged (Section
  T1.6).

Use the archive's rounds as symptom references, not as a target: its stack,
allocator and Vulkan path differ from this one.

## 8. Summary

Ranked by expected value on this machine:

1. Landed: the existing GPU upload direct paths default on when the host is UMA
   and the probe says GPU upload heaps exist (T1.1). This is the real, portable
   no-redundant-host-shadow change.
2. Landed: mimalloc's forced collection from the existing sweep under pressure
   (T1.4). Cheap, local, and directly targets the 16 GiB pool.
3. Keep the current RDNA 2 classification, worker stack, DXIL shedding, compile
   cap and lasting waits as they are (T1.2, T1.3, T1.5). They already meet or
   exceed the archive's versions.
4. Treat full page-level host/GPU aliasing as unportable through
   `vkd3d-proton`; the quoted 45% is not a reachable target on this surface
   (Tier 3).

Nothing in Tier 1 changes a PSO cache-key input or the warm-manifest identity.
