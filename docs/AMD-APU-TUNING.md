# AMD APU tuning

This document covers the RDNA 2 APU path in VODKA `v0.7.0`, with concrete settings for a
Ryzen 7 7735HS and Radeon 680M (`gfx1035`) at 16 GiB of LPDDR5-6400 and a 1024 MiB UMA
carve-out. Every flag and key below was checked against the `v0.7.0` tree; file references are
given so you can verify them.

## 1. What v0.7.0 added for Radeon

The Radeon path is based on [VGLALALA/vodka-rdna](https://github.com/VGLALALA/vodka-rdna), with
contributions credited in [CHANGELOG.md](../CHANGELOG.md). The mechanisms that matter on Linux and
APUs:

**Adapter classification.** When the host D3D12 device is created
(`crates/larp-gpu/src/host.rs`), the adapter's `VendorId` and `DeviceId` set three process-wide
flags in `crates/larp-shader/src/emit/lower.rs`:

- `host_is_amd`: `VendorId == 0x1002`.
- `host_is_rdna2`: AMD and the device ID falls in the discrete RX 6000 ranges (Navi 21
  `0x73A0..=0x73BF`, Navi 22 `0x73C0..=0x73DF`, Navi 23 `0x73E0..=0x73FF`, Navi 24
  `0x7420..=0x743F`) or is Rembrandt's `0x1681`, which this fork adds.
- `host_is_nvidia`: `VendorId == 0x10de`.

These flags are set before any worker, heap probe, or translation cache key is made, because they
feed the cache key. The console's synthetic DXGI adapter is not consulted; only the host adapter
is.

**APU classification (fork change).** Upstream excludes all RDNA 2 APU graphics from
`host_is_rdna2`, which names discrete RX 6000 cards only. This fork lists Rembrandt's `0x1681`
(Radeon 680M/660M, `gfx1035`) in `rdna2_device()`
(`crates/larp-shader/src/emit/mod.rs`) so the 680M is classified as RDNA 2 natively. On that
device:

- `host_is_amd` is true, so AMD-only code paths are active.
- `host_is_rdna2` is true, so the RDNA 2 lowering and defaults apply.

Other APU graphics (Van Gogh `0x163F`, Raphael `0x164E`, Mendocino `0x1506`) stay unclassified
and keep upstream behaviour.

The classification is read when the host device is created, before any shader compiles, and it
reaches the caches: the translation cache and the warm manifest key the effective
`LARP_KILLS_GO_ON` policy, which differs between an AMD card that is RDNA 2 and one that is not.
The first run after the patch therefore discards the old translation-level identities and
rebuilds them once.

Two behaviours follow from the vendor and family flags.

**Car-glass prepass.** The breakable-glass prepass can crash the AMD compiler
(`amdxc64.dll`) on some devices, and omitting it can leave black or flickering car glass on RX
6000 and 7000. The gate is in `crates/larp-gpu/src/pipeline/make.rs`:

- `glass_safe_device()` lists the discrete RX 6000 and 7000 device IDs, plus `0x1681` (this
  fork's addition).
- `left_out_on_amd()` skips the prepass only when the host is AMD, the device is not in that list,
  and `LARP_AMD_GLASS_PREPASS` does not override the decision.
- On the 680M the device is in the list, so the prepass is **compiled** by default, without
  `LARP_AMD_GLASS_PREPASS=1`.
- `LARP_AMD_GLASS_PREPASS=0` forces it off if the compiler crashes; `1` forces it on elsewhere.

The shader is identified by hash `cad3ecfdcdcf2a7d`.

**`LARP_KILLS_GO_ON`.** This switch enables a set of AMD-only pixel-shader forms where a lane
continues past a lane-kill. Its default depends on the same classification:
`kills_go_on_default_for(is_amd, rdna2)` returns `is_amd && !rdna2`. On the 680M, now classified
as RDNA 2, that is **off by default**, as on the RX 6000 cards. If these forms turn out to be
needed, set `LARP_KILLS_GO_ON=all`; to disable them on another AMD device, set `0`. On non-AMD
hosts the switch is inert.

**Shader compiler fault guard.** On native Windows, the guard
(`crates/larp-gpu/src/pipeline/compiler_guard.rs`) wraps pipeline creation in a structured
exception handler so that specific read faults inside `amdxc64.dll` return a pipeline creation
error instead of taking down the process. It is enabled for AMD when not under Wine.
`LARP_COMPILER_GUARD=0` (or `off`, `false`) disables it. Under Wine and Proton it is off because
the guard's SEH path is a Windows-MSVC-only code path; `vkd3d-proton` and Mesa replace that
compiler anyway.

**Worker caps.** AMD's compiler crashed with too many concurrent compiles. Pipeline preparation
and translation therefore cap workers:

- Default pipeline workers are three quarters of logical CPUs, clamped to 2..24, then capped by
  physical memory (`memory_cap`: 16 GiB gives 4, 24 GiB gives 6, 32 GiB gives 8).
- On AMD, pipeline preparation further caps at 8 unless `--jobs` (or the run's
  `LARP_PIPELINE_WORKERS`) asks otherwise.

On a 16-core 7735HS, the memory cap and the AMD cap both land the default at 4 to 8 workers.

**Other Radeon work carried in v0.7.0.** Radeon texture remapping now waits for outstanding GPU
copies before remapping; reflection and ray-tracing fixes are backported; shadow sample allocation
and shadow-mask handling are corrected on GPUs that process 32 lanes at a time, which targets
grainy columns and square blocks. These are engine-side and need no tuning.

## 2. Memory model on a unified-memory APU

On a discrete card, video memory is separate from system RAM. On an APU both come from the same
LPDDR5. With a 16 GiB machine the split is roughly:

- 1024 MiB reserved as the UMA carve-out (BIOS setting, reported to the OS as dedicated GPU
  memory).
- The rest shared with the OS, the Proton prefix, the game's host allocations, and the layer's
  host-side buffers.

VODKA's card-memory accounting is in `crates/larp-gpu/src/cardmem.rs`. Three figures matter:

- **Budget**: the system-reported card budget, or `--card-budget` if that is lower. The layer
  takes the lower of the two.
- **Target**: the budget minus a margin of `max(budget / 32, 160 MiB)`. The layer aims to keep use
  at or under the target.
- **Reserve**: `budget / 16`, clamped to `256 MiB..1 GiB`, held free for the streamed-texture
  heaps while use is near the target.

What happens as use approaches the target, in order:

1. Caches are dropped: kept mip textures (`crates/larp-gpu/src/mips.rs`, bounded by
   `target / 24` clamped to `128..512 MiB`, or `LARP_KEPT_MIPS_MB`) and free space in the layer's
   heaps.
2. What can live in host memory is placed there instead of in the card budget.
3. The title's own stream budget bounds its demand. The player can additionally ask for coarser
   streamed textures (`texture_detail`, 0 to 2 levels down).
4. Required allocations are never refused.

On a 1024 MiB carve-out the target is about 864 MiB and the reserve is 256 MiB, which is tight for
the title's texture streaming. That is why `stream_budget` matters on an APU: it lowers the
category budgets the title aims for, so fewer large textures are requested in the first place,
rather than being placed in host memory and re-read over PCIe-equivalent shared memory.

When use goes past the budget, the system does not refuse it; it migrates the excess to host
memory, and frames can take seconds until the device is removed. Keeping use under the target is
therefore the single most important tuning goal on an APU.

## 3. Recommended baseline

Hardware: Ryzen 7 7735HS, Radeon 680M (`gfx1035`), 16 GiB LPDDR5-6400, 1024 MiB UMA carve-out,
Proton with Mesa RADV, 1920x1080 output.

Launch profile:

```bash
export LARP_FSR_PATH="$HOME/.local/share/vodka/fsr"
export MESA_SHADER_CACHE_DIR="$HOME/.cache/mesa_shader_cache"
export MESA_SHADER_CACHE_MAX_SIZE=4G

bash linux/run.sh "/path/to/title" -- \
  --console series-s \
  --stream-budget 4096 \
  --card-budget 1024
```

Why each choice:

- `--console series-s` makes the title see the Series S device type and a single 7,776 MiB title
  memory range (`crates/larp-gpu/src/console.rs`), instead of Series X's split GPU-optimal and
  standard ranges. Titles pick resolution and budgets by device type, so Series S is the workload
  this fork targets. Series X expects a larger pool than a 1024 MiB carve-out can support.
- `--stream-budget 4096` lowers texture and geometry category budgets relative to the console
  streaming pool. The native pool stays available for required loads, but streaming aims lower.
  Start at 4096 MB on 16 GiB and step down to 3584 or 3072 if `F9` shows use at or above the
  target.
- `--card-budget 1024` tells the layer the carve-out is 1024 MiB so the target is computed from
  the real figure. Omit it if the system already reports 1024 MiB, or if your carve-out is larger.
- Series S DLAA is unsupported above 2560x1440 and is fragile on APUs; stay at 1080p.

The loader also tunes the title's own console memory table. `crates/larp-loader/src/prepare.rs`
rewrites the Series S record at image file offset `0x6185050`: `Pool` grows from 258 to 596 MiB
(`0x10200000` -> `0x25400000`, the Series X figure the stream budget below already assumes) and the
record total rises by the same 338 MiB. Game Physical (1277 MiB) and Game External (4722 MiB) keep
their lean Series S values. The rewrite is byte-checked: it happens only when the record total and
`Pool` still hold the stock Series S values, so a different build or an already patched image is
left alone. The prepared image is regenerated on the next launch when the bytes differ, and the
run prints `console pool   Series S 258 MiB -> 596 MiB` when it applies.

`settings.ini` (under `<data>/<TitleId>/settings.ini`):

```ini
[picture]
frame_rate = 60
upscaler = fsr
upscaler_mode = quality
upscaler_sharpening = 0.2
ray_reconstruction = off
frame_generation = off
texture_detail = full
draw_scale = 100%
crowd_density = 100%
traffic_density = 100%
display_mode = borderless
panel_scale = 100%

[untested]
rt_directional_shadows = low
rt_local_shadows = low
rt_lod_light_shadows = off
rt_dynamic_shadows = off
bvh_quality = low
volumetrics_lighting_quality = high
water_reflection_res_x = 512
water_reflection_res_y = 256
shadow_soft_shadows = low
```

Set `resolution` through `LARP_RESOLUTION=1920x1080`, not in the file: resolution is an
at-launch option and the file ignores it with a warning.

Notes on the values:

- `upscaler = fsr` with `upscaler_mode = quality` renders at 1280x720 and upscales to 1080p. Begin
  there and move to `balanced` only if you need headroom.
- `texture_detail = full` first. If `F9` shows texture pressure, switch to `1 level down`: each
  level down removes roughly three quarters of the nearest textures' memory.
- `draw_scale`, `crowd_density`, and `traffic_density` at 100% are the title's own values. On a
  CPU-bound APU, dropping `crowd_density` to 75% or `traffic_density` to 75% cuts AI and draw
  load with a smaller visual impact than lowering resolution.
- The `[untested]` overrides force the ray-traced shadow fields off or low and shrink water
  reflection buffers. They are title fields whose effect on this host is marked untested upstream,
  so enable them one at a time and compare in the same scene.

## 4. Ray tracing and frame generation

- **Ray tracing**: off. Both the Radeon path and the APU cannot afford it. `ray_reconstruction`
  off, the `rt_*` fields at low/off, `bvh_quality` low. `LARP_RT=off` makes rays trace against an
  empty TLAS if a build still queries ray tracing; leave it unset unless you hit a ray-tracing
  stall.
- **Frame generation**: off. DLSS Frame Generation is NVIDIA; FSR Frame Generation at 2x adds GPU
  and memory cost that a 1024 MiB carve-out must absorb alongside the base frame, and this profile
  has no headroom for it. Leave it off; revisit only after `F9` shows steady use well below the
  target with frames comfortably below the cap.
- **Upscaling**: FSR, quality or balanced. Sharpening at 0.2 is the layer default and a good
  starting point; FSR runs its own RCAS.

## 5. Shader and pipeline preparation

Cold shader compilation is the dominant startup cost and a major source of in-game hitches on an
APU. Prepare offline and keep the cache.

```bash
umu-run 'Z:\home\you\vodka\vodka.exe' prepare-shaders 'Z:\home\you\games\title' \
  --prepare-mode balanced --jobs 8
```

- Use `balanced` first: it translates every shader and additionally warms compute shaders and the
  graphics shaders used in previous draws. `full` warms a host pipeline for every translated
  shader, which is slower and uses more memory; use it once, ideally on AC power, when the cache
  is cold.
- Keep the cache across runs. The warm manifest (`warm-manifest-v1.bin`) lets later starts skip
  pipelines whose blobs are present.
- Keep the Mesa RADV cache persistent (`MESA_SHADER_CACHE_DIR`) and the same `vkd3d-proton` and
  Mesa versions. A driver or interface change rotates the per-host blob folder and forces a
  rebuild.
- Do not run `cargo clean` or delete the cache to "fix" stutter; it recreates the cold path.

Translation workers default to every logical core without pipeline checks, and to the capped
count with them. On a 7735HS, leave `--jobs` unset unless you see memory pressure during
preparation; then set `--jobs 4`.

## 6. Host-side memory knobs

These are process-level and apply to the run, not the title's own settings:

| Variable | Default (APU) | Effect |
| --- | --- | --- |
| `LARP_TEXTURE_DETAIL` | `full` | Same as the setting; 0 to 2 levels coarser. |
| `LARP_KEPT_MIPS_MB` | `target / 24`, 128..512 MiB | Cap on kept mip textures. Lower it if host memory is tight. |
| `LARP_HOST_RAM_FLOOR_MB` | unset (off) | Skip optional GPU copies below this free host RAM; `768` is a reasonable APU value because host and card memory compete. |
| `LARP_DSTORAGE_CACHE_GB` | see `store.rs` | Caps the DirectStorage decoded-result store. Lower it on a small disk or a shared cache. |
| `LARP_SUBRENDER_WORKERS` | `most` if the build has room | Extra recording threads, 6 to 8; on a 8-core/16-thread APU the default is usually fine. |
| `LARP_PIPELINE_WORKERS` | memory- and AMD-capped | Pipeline worker count; lower it if preparation exhausts memory. |
| `LARP_AMD_GLASS_PREPASS` | unset (prepass on for `0x1681`) | `1` forces the car-glass prepass on; `0` off, for a compiler crash. |
| `LARP_HEAP_DIRECT` | on (UMA host with GPU upload heaps) | Heap-feed announcements written in place instead of queued. `0` opts out. |
| `LARP_OBJECT_DIRECT` | on (UMA host with GPU upload heaps) | Buffer-object copies written in place instead of queued. `0` opts out. |
| `LARP_KILLS_GO_ON` | off (RDNA 2 default) | `0` disables the AMD-only shader forms; `all` forces them on. |
| `LARP_COMPILER_GUARD` | on (AMD, Windows) | Off under Wine. `0` disables. |
| `LARP_HITCH_MS` | unset | Set to `100` to log frames of 100 ms or longer while tuning. |

`LARP_HOST_RAM_FLOOR_MB` is particularly relevant on a unified-memory APU: without it the layer
may copy to host memory that the OS needs, which trades card pressure for system pressure. Watch
free RAM alongside `F9` when you enable it.

The two direct paths are on by default only when the D3D12 device reports unified memory
(`D3D12_FEATURE_ARCHITECTURE1::UMA`) and GPU upload heaps that the CPU can map. Under Wine the
UMA bit is replaced by the GPU upload heap probe, because `vkd3d-proton` reports UMA false on
RADV APUs: RADV exposes the device-local heap and a separate GTT heap, and `vkd3d-proton` reads
that layout as discrete. The startup log line `host device: unified memory copy policy` records
the decision:

```text
uma=true gpu_upload_heaps=true heap_direct=true object_direct=true
```

A host without those heaps keeps the copy-queue path whatever the variables say. The direct paths
hold the same bytes once instead of a title-side staging copy plus a card copy, which matters on a
shared 16 GiB pool; they do not change how much the title itself asks for. If a run shows corrupted
buffers on a driver update, set one or both variables to `0` to compare, and report the driver
version.

The host sweep also purges mimalloc's arenas (`port_heap::collect`) once per second while the
card's use is over its target or its budget is tight. This is automatic; there is no knob. It
returns freed host pages instead of leaving them in mimalloc's arenas, which reduces swap pressure
during texture streaming.

## 7. Reading the F9 panel while tuning

`F9` shows the performance panel; `LARP_PERF_OVERLAY=1` shows it from the start. Use it to decide
between knobs:

- If **VRAM use** sits at or above the target, lower `stream_budget` first, then
  `texture_detail` to `1 level down`, then reduce `draw_scale`, crowd, or traffic.
- If **VRAM use** is comfortably under the target but frames are slow, the bottleneck is CPU or
  GPU throughput, not memory. Prefer lower upscaling modes (`balanced`), lower crowd/traffic, and
  confirm the shader cache is warm.
- If **host RAM** is exhausted while VRAM is fine, set `LARP_HOST_RAM_FLOOR_MB` and reduce
  `LARP_KEPT_MIPS_MB`.
- Frame intervals of 65 ms or more after startup are logged as `hitch: frame interval`; set
  `LARP_HITCH_MS` to widen or narrow the threshold.

## 8. What not to do

- Do not install Microsoft's Agility SDK DLLs on Linux; `vkd3d-proton` supplies D3D12.
- Do not raise `--stream-budget` above the console value on a 16 GiB APU; it only increases
  pressure against a shared pool.
- Do not enable Series X on a 1024 MiB carve-out. The title's constants assume a Series X memory
  target the APU cannot meet.
- Do not enable ray tracing, ray reconstruction, or frame generation on this profile.
- Do not mix Proton and Wine on one prefix, and do not move the prefix between runners while the
  cache is warm.

## 9. Source map

| Topic | Location |
| --- | --- |
| Adapter classification | `crates/larp-gpu/src/host.rs` (`set_host_amd`, `set_host_rdna2`, `set_glass_safe_device`) |
| RDNA 2 ranges and `LARP_KILLS_GO_ON` default | `crates/larp-shader/src/emit/lower.rs`, `crates/larp-shader/src/emit/mod.rs` |
| Car-glass prepass gate | `crates/larp-gpu/src/pipeline/make.rs` (`glass_safe_device`, `left_out_on_amd`) |
| Compiler fault guard | `crates/larp-gpu/src/pipeline/compiler_guard.rs` |
| Worker caps | `crates/larp-gpu/src/pipeline/make.rs` (`memory_cap`, `default_workers_for`), `apps/larp/src/translate.rs` (`worker_threads`) |
| Card memory budget, target, reserve | `crates/larp-gpu/src/cardmem.rs` |
| Kept mips | `crates/larp-gpu/src/mips.rs` (`kept_limit`) |
| Settings table | `crates/larp-game/src/settings.rs` |
| Warm manifest | `crates/larp-gpu/src/pipeline/manifest.rs` |
| Linux wrapper | `linux/common.sh`, `linux/run.sh` |
