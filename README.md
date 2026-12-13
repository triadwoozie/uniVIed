# uniVIed

`uniVIed` is a downstream fork of [skuza-oss/vodka](https://github.com/skuza-oss/vodka), a standalone
Windows x64 compatibility layer for Xbox Series titles. VODKA is written by **skuza** and is based on
the `larp` layer. The console CPU is a Zen 2 family part, so the title's x86-64 code runs natively;
the layer supplies the platform underneath it: the PE loader, the console system DLLs, the
GCN-to-DXIL shader translator, and a D3D12 host layer that maps the console's D3D12.X command
recording onto desktop D3D12.

This fork is rebased cleanly onto upstream release tags and targets Linux desktops with AMD RDNA 2
graphics. Its practical focus is the shared-memory APU: the Ryzen 7 7735HS with a Radeon 680M
(`gfx1035`, PCI `0x1002:0x1681`) and 16 GiB of unified LPDDR5. It runs under Proton or a Wine prefix
through `umu-run`, with `vkd3d-proton` providing D3D12 and Mesa RADV providing Vulkan. A Linux run
does not need PowerShell, `get-runtimes.ps1`, or the WebView2-based `vodka-launcher.exe`.

- Upstream: <https://github.com/skuza-oss/vodka>
- Upstream author: skuza
- Base release: `v0.7.0` (commit `ad61e45734ef790fe2de3f16e425eb566e48fc2d`, 2026-12-12)
- License: `GPL-3.0-or-later` (see [LICENSE](LICENSE))
- Maintainer of this fork: [triadwoozie](https://github.com/triadwoozie)

This repository contains no game files, game code, game assets, saves, caches, or proprietary SDK
binaries. You supply your own copy of the title. The project is independent of the game's developer
and publisher.

## What uniVIed Changes

The fork currently carries runtime edits against `v0.7.0` in the device classification and in the
unified-memory copy policy:

- `rdna2_device` in `crates/larp-shader/src/emit/mod.rs` includes `0x1681`. Upstream excludes APU
  graphics from its RDNA 2 table by PCI device ID. With the fork's entry, the Radeon 680M/660M
  (`gfx1035`) takes the RDNA 2 shader lowering, and `LARP_KILLS_GO_ON` defaults to off on that
  device as it does on RX 6000 cards.
- `glass_safe_device` in `crates/larp-gpu/src/pipeline/make.rs` includes `0x1681`. This is a
  separate table from `rdna2_device`; adding the device here makes the car-glass prepass run by
  default without `LARP_AMD_GLASS_PREPASS=1`.
- On a host whose memory is UMA (`D3D12_FEATURE_ARCHITECTURE1::UMA`) and whose D3D12 reports GPU
  upload heaps the CPU can map, the two direct copy paths now default on: `LARP_HEAP_DIRECT`
  (heap-feed announcements written in place) and `LARP_OBJECT_DIRECT` (buffer-object copies
  written in place). Under Wine the UMA bit is replaced by the GPU upload heap probe, because
  `vkd3d-proton` reports UMA false on RADV APUs (RADV exposes a separate GTT heap). A host
  without GPU upload heaps still uses the copy queue. Set either variable to `0` to turn it off.
  The resolved state is logged once at startup as `host device: unified memory copy policy` with
  `uma`, `gpu_upload_heaps`, `heap_direct` and `object_direct`.
- The host sweep, once a second, now calls `port_heap::collect` to hand mimalloc's freed arena
  pages back to the system, but only while the card's use is over its target or its budget is
  tight. Idle hosts do not pay for it.

The rest of the fork is documentation and Linux workflow:

- [docs/LINUX-SETUP.md](docs/LINUX-SETUP.md): a Linux setup path with `umu-run`, a Proton or Wine
  prefix, external asset drives, and persistent shader caches.
- [docs/AMD-APU-TUNING.md](docs/AMD-APU-TUNING.md): memory and performance tuning for RDNA 2 APUs,
  including the 680M at a 16 GiB unified budget.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): a module-by-module reference to the Rust workspace.
- [docs/PORTING-AUDIT.md](docs/PORTING-AUDIT.md): a tiered audit of unified-memory and RDNA 2 work
  from the project's research archive and related forks, with the changes that are safe to port to
  this tree and the ones that are not.
- [AGENTS.md](AGENTS.md): the build, cache and launch rules used on the reference machine.

The fork does not modify the shader translator beyond the device classification, does not replace
`vkd3d-proton`, and does not ship a patched Mesa. It uses stock RADV. Anything in this tree that is
not listed above tracks upstream `v0.7.0`.

## Key Fork Changes and Roadmap

Landed:

- Native RDNA 2 classification for Rembrandt `0x1681`, in both the shader device table and the
  car-glass prepass table.
- Unified-memory defaults: `LARP_HEAP_DIRECT` and `LARP_OBJECT_DIRECT` are on by default where
  the host is UMA and offers CPU-mapped GPU upload heaps, and the host sweep purges mimalloc's
  arenas under real card pressure. Both have environment opt-outs.
- A Linux command-line workflow that runs the upstream `vodka.exe` directly, without the Windows
  launcher, PowerShell scripts, or the Agility SDK.
- Fork documentation and machine-specific build/cache rules.

Still under evaluation:

- Further card-budget tuning, the texture placement experiments, and the pipeline-worker changes
  that need more than 16 GiB to pay off. See Tiers 2 and 3 in
  [docs/PORTING-AUDIT.md](docs/PORTING-AUDIT.md).

Not planned:

- Page-level aliasing of host and GPU memory through a patched RADV. This is not reachable through
  the D3D12 surface that `vkd3d-proton` exposes. The audit explains why the archive's duplicate
  backing cannot be removed in full.
- Windows-specific command-list workarounds, absolute memory constants from other machines, and
  feature-disabling environment flags. These are listed as Tier 3 in the audit.

The fork tracks upstream tags. Runtime changes are kept small and are rebased when a new upstream
release is imported.

## Linux and Proton Quickstart

This path runs the command-line runtime directly. A longer walkthrough, including Wine, external
asset drives and shader cache persistence, is in [docs/LINUX-SETUP.md](docs/LINUX-SETUP.md).

Requirements:

- An x86-64-v3 CPU with AVX2. `v0.7.0` checks this at startup.
- A D3D12 device that exposes Shader Model 6.6, enhanced barriers, Resource Binding Tier 3 and
  wave32. Under Linux this comes from a recent `vkd3d-proton` over Mesa RADV.
- A Proton build or a prepared Wine prefix, and `umu-run` for the Proton path.
- Your own game files.

Steps:

1. Get a build. Use `vodka-win64.zip` from the upstream `v0.7.0` release and verify it against
   `SHA256SUMS.txt`, or build this checkout with `bash linux/build.sh`. The build needs `cargo-xwin`,
   `clang-cl`, `llvm-lib`, `lld-link` and a Linux build of Microsoft's DirectX Shader Compiler. The
   executable lands in `target/x86_64-pc-windows-msvc/release/vodka.exe`, and replacement shaders in
   `target/shader-replace/`.

2. Install the shader compiler. Upstream's `linux/setup.sh --install-compiler` downloads the
   cabinet from Microsoft, verifies the cabinet and the extracted DLL against pinned SHA-256
   digests, and hard-links the DLL beside `vodka.exe`. Running `bash linux/setup.sh --check` after
   installation validates the local files and tools. The check does not launch a runner and does
   not prove that rendering works.

   ```bash
   sudo dnf install cabextract   # or: sudo apt install cabextract
   bash linux/setup.sh --install-compiler
   bash linux/setup.sh --check
   ```

3. Do not install the Agility SDK on Linux. `vkd3d-proton` supplies `D3D12Core.dll`. Only the
   optional AMD FidelityFX runtimes are useful: point `LARP_FSR_PATH` at a folder containing
   `amd_fidelityfx_loader_dx12.dll` and `amd_fidelityfx_upscaler_dx12.dll` from a trusted
   FidelityFX SDK 2.4.0 build. DLSS and Streamline are NVIDIA-only and are not used on RDNA 2.

4. Launch in the foreground. `linux/run.sh` adds `--execute` itself and passes everything after the
   first `--` to `vodka run`; arguments after a second `--` go to the title. The wrapper resolves
   the data, cache and prefix directories, sets the native DLL overrides for `d3d12`, `d3d12core`
   and `dxgi`, and uses `umu-run` with Proton unless `VODKA_RUNNER=wine` is set.

   ```bash
   LARP_FSR_PATH="$HOME/.local/share/vodka/fsr" \
     bash linux/run.sh "/path/to/title" -- \
       --console series-s --stream-budget 3072 --auto-a
   ```

5. Keep the frame visible while it runs. Do not background, `nohup` or detach the game process. Run
   it in a terminal so progress and the first errors are visible.

`--auto-a` (same as `LARP_AUTO_A=1`) presses A every 500 ms for the first 45 seconds of input, so
the title's start and title prompts pass without a controller. The press is added only to the pad
the title reads, after keyboard and real controllers are merged, so it neither changes the prompt
icons nor holds A during normal play. Leave it off once the title screens are done.

Notes specific to this machine class:

- Use stock Mesa RADV. Leave `RADV_PERFTEST` and `VK_DRIVER_FILES` unset, and do not set
  `VKD3D_CONFIG` to disable features.
- On Wayland, games run through XWayland. Leave `PROTON_ENABLE_WAYLAND` unset for a 1920x1080
  windowed run.
- If the game data is on an external drive and the runtime runs inside a container, export that
  directory read-only, for example
  `PRESSURE_VESSEL_FILESYSTEMS_RO=/run/media/$USER/GTAVI`.
- The executable must sit beside the `.rpf` archives. `linux/common.sh` resolves paths with
  `realpath -m`, so use a hard link rather than a symlink; a symlink makes the launcher look for
  `MicrosoftGame.Config` and the title DLLs in the wrong directory.
- Keep one Cargo target directory. Do not run `cargo clean` or delete `target/` to fix a build
  error; the caches and the machine's SSD budget matter more than a clean slate.

## Recommended 16 GiB AMD APU Baseline

The reference profile is a Ryzen 7 7735HS with a Radeon 680M (`gfx1035`), 16 GiB of LPDDR5-6400,
and a 1024 MiB UMA carve-out. The console model is Series S, ray tracing is off, FSR does the
upscaling, and the stream budget is trimmed to fit the shared pool.

```bash
LARP_FSR_PATH="$HOME/.local/share/vodka/fsr" \
  bash linux/run.sh "/path/to/title" -- \
    --console series-s \
    --stream-budget 3072 \
    --auto-a
```

Start with `--stream-budget` between 2500 and 3500 MB. Use `--card-budget 1024` only when the UMA
carve-out really is 1024 MiB; otherwise let the layer read the adapter's reported budget and trim
only the stream budget. Do not raise the stream budget to the console's full value on a 16 GiB
machine.

The same profile as `settings.ini`, written under the data directory at
`<TitleId>/settings.ini` (for example `~/.local/share/vodka/data/<TitleId>/settings.ini`). Resolution
is set at launch through `LARP_RESOLUTION`, so it is not repeated here:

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

`default` leaves the title's own value. Environment variables win over the file. The file is
created on first run with comments describing every key, and the same options are available from
the in-game `F10` menu.

Concurrency on this machine:

- `LARP_PIPELINE_WORKERS` is capped automatically at 4 on a 16 GiB system, because each live
  shader compile needs a driver working set of roughly 400 to 600 MB. Upstream's memory cap is
  already stricter than the archive's four-live-compile rule. Keep the cap at 4 to 8 workers; more
  workers spend RAM and swap without finishing faster.
- The pipeline worker stack is 64 MiB under Wine by default, which covers the `vkd3d-proton`
  DXIL-to-SPIR-V path. `LARP_WORKER_STACK_MB` can lower it, but there is no reason to do so on this
  machine.
- Keep ray tracing off. The profile targets the 16 GiB unified pool, not a discrete GPU.
- Full rationale and per-key notes are in [docs/AMD-APU-TUNING.md](docs/AMD-APU-TUNING.md).

### Measured result on the reference laptop

Run on 2026-12-13 with `--console series-s --auto-a --stream-budget 2200`,
`LARP_F16_NATIVE=0`, 1920x1080 borderless, ray tracing off:

- Startup pipeline preload: 91,895 of 95,557 queued pipelines hit cached blobs; 3,662 were
  compiled. With `LARP_PIPELINE_WORKERS=6` the cold queue drained in 2m53s; the next run at the
  default 4 workers drained the same queue in 16s because the driver cache was warm. Six workers
  were safe only while the title sat on its loading screen (`avail_phys_mb` about 10.9 GiB at
  start); keep the default 4 for live play.
- Loading and menus hold 30 fps at 33.3 ms/frame. The intro scene rendered at 13.5 to 14.2 fps
  (70 to 75 ms/frame) with 2,300 to 3,000 draws per frame and about 12 MB per frame written into
  the fed graphics heap.
- The title stayed inside the 16 GiB pool: system memory peaked at 3.8 GiB in use, no OOM kill,
  and no new crash log. Earlier `series-s` runs died in intro prestream at about 2m22s of game
  time; this run was still rendering the intro after about 9 minutes.
- `LARP_F16_NATIVE=0` emulates the missing native half-float path. It changes the translated
  DXIL, so the existing blob entries miss and the queue recompiles; it does not select a separate
  `blobs-<hash>` directory. The cutscene mouth/jaw test is still visual and has not been captured
  successfully (X11 grabs of the scene came back black).
- Static note for the 258 MiB Pool crash: the XMem console size table gives `Pool` 258 MiB on
  Series S (`0x10200000`) and 596 MiB on Series X (`0x25400000`), matching the crash logs
  exactly. Raising it on Series S would need a layer-side `prepare()` patch, because the prepared
  image is regenerated from the original on every launch.

## Workspace Layout and Documentation Links

The workspace is a Rust workspace (`resolver = "3"`, edition 2024, Rust 1.88 minimum, pinned to
1.98.1 by `rust-toolchain.toml`). The binary target is `vodka` (`apps/larp`, package name `larp`).

| Path | Role |
| --- | --- |
| `apps/larp` | The `vodka` command-line front end (`inspect`, `census`, `translate`, `prepare-shaders`, `run`, `config`, `nvprofile`), the title hooks and the hotkeys. |
| `crates/larp-core` | Configuration, cache and data directory resolution, path policy, logging, switch parsing. |
| `crates/larp-pe` | PE32+ and COFF import-library parsing. |
| `crates/larp-loader` | Maps the title's x86-64 code in the host process, resolves imports, binds title DLLs, applies byte patches. |
| `crates/larp-hle` | The Xbox system API surface: console DLLs in `modules`, host pass-through, runtime, settings, input, saves, audio, rendering. |
| `crates/larp-shader` | DXBC parsing, the `gfx10` GCN decoder, the IR, and DXIL emission with replacement-shader support. |
| `crates/larp-pipeline` | Offline conversion of user data into host formats, content-addressed and cached. |
| `crates/larp-gpu` | D3D12.X on host D3D12: device, adapter side, heaps, resources, fences, queues, descriptors, root signatures, pipeline and blob caches, warm manifest, upscalers, frame generation, overlay. |
| `crates/larp-game` | Per-build offsets, the `settings.ini` table, byte-pattern signatures, hooks, prompts, subrender. |
| `crates/larp-formats` | Tiled texture layouts, BCPack, XMA, and the zlib streams used by hardware decompression. |
| `crates/larp-ultrawide` | VI-Ultrawide by outcome, vendored, for ultrawide output and a scaled HUD. |
| `linux/` | `common.sh`, `setup.sh`, `run.sh`, `build.sh`, and wrapper tests. |
| `shaders/` | Replacement HLSL and disabled shader sources. |

Documentation:

- [docs/LINUX-SETUP.md](docs/LINUX-SETUP.md): Linux installation, Proton and Wine prefixes, cache
  layout, and troubleshooting.
- [docs/AMD-APU-TUNING.md](docs/AMD-APU-TUNING.md): the 16 GiB RDNA 2 APU profile and the reasons
  behind each setting.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the crates fit together at runtime.
- [docs/PORTING-AUDIT.md](docs/PORTING-AUDIT.md): the unified-memory and RDNA 2 porting audit.

Build from this checkout with `bash linux/build.sh`. Use `bash linux/build.sh --check-deps` first
if the cross-compilation tools are not installed. Windows build scripts under `scripts/` are
upstream tooling and are not needed for a Linux run.

## In-Game Hotkeys

Verified in `crates/larp-hle/src/modules/gameinput.rs` and
`crates/larp-hle/src/modules/gameinput/mnk.rs`:

| Key | Action |
| --- | --- |
| `F8` | Cycle vehicle camera auto-center: `auto`, `off`, `on`. |
| `F9` | Performance HUD: card memory use, target and budget, render and output sizes, frame timings. |
| `F10` | Settings menu over the game, including the live Controls editor. |

Also available: `F7` toggles first-person view on supported builds, `F5` forces on-foot mode, `F6`
locks or unlocks the cursor, `[` and `]` lower and raise aim sensitivity, and `Alt+Enter` toggles
borderless fullscreen.

## Upstream Attribution and License

`uniVIed` is licensed under **GPL-3.0-or-later**, the same as upstream VODKA. The upstream copyright
and attribution are preserved in [LICENSE](LICENSE) and in the source headers. Any binary release
must be published with equivalent access to the complete corresponding source for that exact
build, as GPLv3 section 6 requires.

VODKA is by **skuza** and is built on the work of many upstream projects and contributors,
including VIctory (Marvisak), XCL (ivall), Darner (TrustNo1), the CNF `larp` build, LarpCity,
VI-Ultrawide (outcome), OceanDrive (SpaYco), Universal MFG-Unlocker (dashdogy), GIMZZY, and the
`vodka-rdna` work by VGLALALA and contributors that the `v0.7.0` Radeon path is based on. The full
credits list is in the upstream project and in [CHANGELOG.md](CHANGELOG.md).

This fork's documentation, rebase and Linux workflow are maintained by
[triadwoozie](https://github.com/triadwoozie).
