# uniVIed

`uniVIed` is a downstream fork of [skuza-oss/vodka](https://github.com/skuza-oss/vodka), rebased
cleanly onto the upstream release tags. It targets Linux desktops and AMD RDNA 2 integrated and
discrete GPUs, with the practical focus on shared-memory APUs under Proton and `umu-run`.

VODKA is a standalone Windows x64 compatibility layer for Xbox Series titles, written by **skuza**
and derived from the `larp` layer. The host CPU is the same Zen 2 family as the console, so the
title's x86-64 code runs natively. The layer supplies the platform underneath it: the PE loader,
the console system DLLs, the GCN-to-DXIL shader translator, and a D3D12 host layer that maps the
console's D3D12.X command recording onto desktop D3D12. On Linux, desktop D3D12 is provided by
`vkd3d-proton`, which lowers the API to Vulkan and is served by Mesa RADV on AMD hardware.

This repository tracks upstream closely. Except for the rebase and the documentation under `docs/`,
the tree is unmodified upstream VODKA at the tag named below. Bug reports that are not specific to
Linux or AMD APU behaviour should go to upstream.

- Upstream: <https://github.com/skuza-oss/vodka>
- Upstream author: skuza
- Base release: `v0.7.0` (commit `ad61e45734ef790fe2de3f16e425eb566e48fc2d`, 2026-12-12)
- License: `GPL-3.0-or-later` (see [LICENSE](LICENSE))

**This repository contains no game files, game code, game assets, saves, caches, or proprietary
SDK binaries.** You supply your own copy of the title. The project is independent of the game's
developer and publisher.

## What changed in the fork

Nothing in the runtime. `v0.7.0` is the first upstream release with experimental Radeon support,
and it is the base this fork documents and targets. The fork adds:

- `docs/LINUX-SETUP.md`: a Linux setup path that does not need PowerShell, `get-runtimes.ps1`, or
  the Edge WebView2-based `vodka-launcher.exe`.
- `docs/AMD-APU-TUNING.md`: memory and performance tuning for RDNA 2 APUs, including the Radeon
  680M (`gfx1035`) at a 16 GiB unified-memory budget.
- `docs/ARCHITECTURE.md`: a module-by-module reference of the Rust workspace.
- A rewritten root README oriented around the command-line runtime on Linux.

Read the architecture reference in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Requirements

- An x86-64-v3 CPU with AVX2 (`v0.7.0` checks this at startup; the binary carries a
  `VODKA-CPU:x86-64-v3` marker).
- A Direct3D 12 device that exposes Shader Model 6.6, enhanced barriers, Resource Binding Tier 3
  for direct descriptor indexing, and 32-lane wave support. Under Linux this comes from
  `vkd3d-proton` over a current Vulkan driver.
- On **AMD Radeon RDNA 2 and newer**: supported experimentally. Radeon RX 6000 and 7000 desktop
  cards get the car-glass shader enabled by default; RX 9000 and unrecognized Radeon devices keep
  it off. Upstream excludes the RDNA 2 APUs from that classification by PCI device ID; **this fork
  adds Rembrandt's `0x1681` (Radeon 680M/660M, `gfx1035`) to `rdna2_device`**, so the 680M is
  classified as RDNA 2 natively. On that device the RDNA 2 shader lowering applies, the car-glass
  prepass runs without `LARP_AMD_GLASS_PREPASS=1`, and the `LARP_KILLS_GO_ON` AMD shader forms are
  off by default as on the RX 6000 cards. Other APU graphics (Van Gogh, Raphael, Mendocino) remain
  unclassified and keep upstream behaviour. Details are in
  [docs/AMD-APU-TUNING.md](docs/AMD-APU-TUNING.md).
- On Linux: Mesa RADV (the default Mesa Vulkan driver for AMD), a recent `vkd3d-proton`, and one of
  `umu-run` with a Proton build, or a prepared Wine prefix. An NVIDIA card works as well; RDNA 2
  is what this fork tests and documents.
- Your own game files.

## Architecture

The workspace is a Rust workspace (`resolver = "3"`, edition 2024, Rust 1.88 minimum, pinned to
1.98.1 by `rust-toolchain.toml`). The binary target is `vodka` (`apps/larp`, package name `larp`).

| Path | Role |
| --- | --- |
| `apps/larp` | The `vodka` command-line front end: `inspect`, `census`, `lib-exports`, `shader-info`, `translate`, `prepare-shaders`, `run`, `config`, `nvprofile`. Installs the title hooks and hotkeys. |
| `crates/larp-core` | Shared plumbing: configuration and cache/data directory resolution, the policy that refuses to write game-derived data into the source tree, logging, and the switch parser. |
| `crates/larp-pe` | Read-only PE32+ and COFF import-library parsing. The console CPU is Zen 2, so titles are ordinary x86-64 PE32+ images. |
| `crates/larp-loader` | Maps the title's original x86-64 code inside the host process: prepares a patched copy, loads it as a real module, resolves imports, binds title DLLs, and applies byte patches. |
| `crates/larp-hle` | The Xbox system API surface: console-only DLLs implemented in `modules`, host pass-through for shared Windows API sets, plus runtime, settings, input, save, audio and rendering modules. |
| `crates/larp-shader` | The shader translator: DXBC container parsing, the `gfx10` GCN decoder, the intermediate representation, and DXIL emission with replacement-shader support. |
| `crates/larp-pipeline` | Offline conversion of user data into host formats, content-addressed and cached. |
| `crates/larp-gpu` | D3D12.X on host D3D12: device, DXGI adapter side, heaps, resources, fences, queues, command lists, descriptors, root signatures, pipeline and blob caches, the warm manifest, upscalers, frame generation, and the performance overlay. |
| `crates/larp-formats` | Platform data formats: tiled texture layouts and linear copies, BCPack, XMA audio, and the zlib streams used by hardware decompression. |
| `crates/larp-game` | Title-specific data: build identities, `settings.ini` option table, code hooks and byte-pattern signatures, prompts, subrender, SGD5. |
| `crates/larp-ultrawide` | VI-Ultrawide by outcome, vendored as a library, for any-resolution and ultrawide output with a scaled HUD. |
| `crates/larp-deflate` | libdeflate 1.27 behind a safe one-decompressor-per-thread type (MIT). |
| `crates/larp-opus` | libopus 1.5.2 behind a small safe decoder type (BSD-3-Clause). |
| `crates/larp-tracy` | Tracy profiler instrumentation, compiled out unless the `tracy` feature is on. |
| `launcher/` | The Tauri 2 GUI launcher (`vodka-launcher.exe`), its TypeScript UI, and its Rust back end. Not needed for command-line runs. |
| `linux/` | The Linux wrapper scripts: `common.sh`, `setup.sh`, `run.sh`, `build.sh`, and wrapper tests. |
| `scripts/` | Windows PowerShell tooling: `get-runtimes.ps1`, `check.ps1`, `build-release.ps1`, `publish-mirror.ps1`. |
| `shaders/` | Replacement HLSL (`shaders/replace`) and disabled shader sources (`shaders/disabled`). |
| `third-party/` | Vendored libdeflate and opus sources. |

The data flow at a high level: `larp-pe` parses the image, `larp-loader` maps it, `larp-hle`
binds every import to either an HLE module or the host, `larp-shader` translates the title's GCN
shaders to DXIL, and `larp-gpu` feeds the resulting pipelines to D3D12 (or through `vkd3d-proton`
to Vulkan). `larp-game` supplies the per-build offsets and patches that the hook modules in
`apps/larp` use.

## Quickstart: Linux with Proton and `umu-run`

This path runs the command-line runtime directly. It does not need PowerShell, `get-runtimes.ps1`,
or the WebView2 launcher. A longer walkthrough, including Wine, external asset drives and shader
cache persistence, is in [docs/LINUX-SETUP.md](docs/LINUX-SETUP.md).

### 1. Get a VODKA build

Download `vodka-win64.zip` and `SHA256SUMS.txt` from the upstream `v0.7.0` release and verify the
ZIP hash before extracting. Extract into a writable folder on a Linux filesystem, outside the game
directory. The ZIP includes the `linux/` wrapper scripts used below.

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
unzip vodka-win64.zip -d ~/vodka
cd ~/vodka
```

If you build from this checkout instead, use `bash linux/build.sh`; it cross-compiles with
`cargo-xwin` and requires `clang-cl`, `llvm-lib`, `lld-link`, and a Linux build of the DirectX
Shader Compiler. See [docs/LINUX-SETUP.md](docs/LINUX-SETUP.md).

### 2. Install the shader compiler

The translated shaders are compiled by Microsoft's `d3dcompiler_47.dll`. Upstream's
`linux/setup.sh --install-compiler` downloads the cabinet from Microsoft, verifies both the
cabinet and the extracted DLL against pinned SHA-256 digests, and hard-links the DLL beside
`vodka.exe`. If you must fetch it by hand, the expected DLL hash is
`3e56c1a0867aa04cbca948b3664fcac5d51275865cd044a45a3fd6ce636ee914`. The DLL is not redistributed
by this repository.

```bash
sudo dnf install cabextract   # or apt install cabextract
bash linux/setup.sh --install-compiler
bash linux/setup.sh --check
```

`setup.sh --check` validates local files and tools. It does not launch a runner or prove that
rendering works.

### 3. Do not install the Agility SDK on Linux

On Windows the layer needs Microsoft's Direct3D 12 Agility SDK 1.620.2 (`D3D12Core.dll`) beside
the executable. On Linux this is supplied by `vkd3d-proton`, so skip `D3D12` from
`get-runtimes.ps1`. Only the optional graphics runtimes matter:

- FSR (recommended on AMD): `amd_fidelityfx_loader_dx12.dll` and
  `amd_fidelityfx_upscaler_dx12.dll`, from a trusted FidelityFX SDK 2.4.0 build. Point
  `LARP_FSR_PATH` at the folder that holds them.
- DLSS and Streamline are NVIDIA-only and not used on RDNA 2.
- SDL3 is only needed for the SDL DualSense input path. The wrapper maps `LARP_SDL_PATH` for it.

The pinned SHA-256 digests and Authenticode signer names are in `scripts/get-runtimes.ps1`; use
them as the reference when fetching files by hand. Verify each file before placing it beside
`vodka.exe` or in `~/.local/share/vodka/fsr`.

### 4. Run `config` and a dry run

```bash
bash linux/run.sh --config
bash linux/run.sh --dry-run "/path/to/title" -- --console series-s
```

`--config` starts the runtime just far enough to print the resolved data, cache, and game paths.
`--dry-run` maps the image and binds imports without passing `--execute`. Neither renders a frame.

### 5. Prepare shaders offline

`prepare-shaders` translates shaders into the persistent shader cache before the first gameplay
run, which moves most of the startup cost out of the game process. The cache key and host device
limits are the same ones `run` uses. `linux/run.sh` always inserts the `run` subcommand, so it
cannot forward `prepare-shaders`; invoke `vodka.exe` through the same runner directly.

The paths `vodka.exe` receives must be Windows paths. Wine maps `Z:` to `/`, so a Linux path
`/home/you/games/title` becomes `Z:\home\you\games\title`. Point the data and cache variables at
the same directories the wrapper uses, then call the runner:

```bash
# Proton through umu-run; PROTONPATH and GAMEID as linux/run.sh sets them
export PROTONPATH="$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton9-27"
export GAMEID=umu-default
export LARP_DATA_DIR='Z:\home\you\.local\share\vodka\data'
export LARP_CACHE_DIR='Z:\home\you\.cache\vodka'
umu-run 'Z:\home\you\vodka\vodka.exe' prepare-shaders 'Z:\home\you\games\title' \
  --prepare-mode full --jobs 8
```

For a Wine prefix, set `VODKA_RUNNER=wine` and use `wine` with the same variables; the wrapper's
`WINEDLLOVERRIDES` (native `d3d12`, `d3d12core`, `dxgi`) must be in the environment so the host
pipelines are built against `vkd3d-proton`.

The CLI defaults to `fast` mode, which translates shaders without host pipeline checks.
`balanced` adds compute shaders and graphics shaders used in previous draws; `full` requests a host
pipeline for every translated shader. `--pipelines` is an alias for full preparation and cannot be
combined with `--prepare-mode`. On an AMD card, pipeline preparation defaults to at most 8 workers
unless `--jobs` asks for more.

Preparation writes translations under the shader cache and, in full mode, the host pipeline blobs
and their `warm-manifest-v1.bin` index. On subsequent starts the manifest lets the layer skip
pipelines whose blobs already exist instead of re-describing and re-translating them. The switch
`LARP_WARM_MANIFEST` accepts `on`/`off` (and `verify` to check every entry against disk).

### 6. Play

```bash
LARP_FSR_PATH="$HOME/.local/share/vodka/fsr" \
  bash linux/run.sh "/path/to/title" -- --console series-s --stream-budget 4096
```

Only this command starts gameplay. The wrapper passes `--execute` itself and refuses a forwarded
`--execute`. Options after `--` go to `vodka run`; anything after a second `--` is passed verbatim
to the title.

The wrapper defaults save data to `$XDG_DATA_HOME/vodka/data` (usually
`~/.local/share/vodka/data`), cache to `$XDG_CACHE_HOME/vodka` (usually `~/.cache/vodka`), and the
prefix to a sibling named `proton` or `wine`. Override with `LARP_LINUX_DATA`, `LARP_LINUX_CACHE`
or `WINEPREFIX` (absolute Linux paths). It also translates absolute Linux paths in `LARP_DLSS_PATH`,
`LARP_STREAMLINE_DIR`, `LARP_XESS_PATH`, `LARP_SDL_PATH`, `LARP_MODS_DIR` and `LARP_MNK_BINDINGS`.

## Command-line reference

`vodka` subcommands, verified against `apps/larp/src/main.rs`:

| Command | Purpose |
| --- | --- |
| `vodka run <exe> [flags]` | Prepare, map and bind a title; with `--execute`, run it. |
| `vodka prepare-shaders <paths...> [--prepare-mode fast\|balanced\|full] [--pipelines] [--jobs N]` | Warm the shader cache offline. |
| `vodka translate <paths...> [--validate] [--pipelines] [--list] [--jobs N]` | Translate every shader found and report failures. |
| `vodka inspect <file> [--imports] [--exports]` | Summarize one PE image. |
| `vodka census [paths...] [--strict] [--missing]` | Aggregate imports and show coverage. |
| `vodka lib-exports <lib> [--list]` | List `dll!export` pairs from an import library. |
| `vodka shader-info <paths...> [--verbose] [--disasm]` | Find shader containers and report layout. |
| `vodka config` | Print the resolved game, cache and data paths. |
| `vodka nvprofile` / `vodka nv-profile` | Write NVIDIA's shader-heap profile setting. Windows only. |

`vodka run` flags:

| Flag | Meaning |
| --- | --- |
| `--execute` | Actually start the title. Without it the command stops after binding. |
| `--console series-x\|series-s` | Console model the title sees. Default `series-x`. |
| `--stream-budget <MB>` | Lower the texture and geometry category budgets relative to the console streaming pool. The native pool stays available for required loads. |
| `--card-budget <MB>` | Lower the card-memory budget the layer enforces, for a shared card or to emulate a smaller one. |
| `--unimplemented trap\|zero` | What an unimplemented import does when called. Default `trap`. |
| `--strict` | Disable host pass-through; everything must be HLE. |
| `-- <args>` | Arguments for the title. |

Environment variables read by the runtime (selected, verified in the tree):

| Variable | Effect |
| --- | --- |
| `LARP_GAME_DIR` | Default game directory for commands that take paths. |
| `LARP_DATA_DIR`, `LARP_CACHE_DIR` | Override the data and cache roots. Must be outside the source tree. |
| `LARP_RESOLUTION` | Output size, for example `1920x1080` or `3440x1440`. |
| `LARP_FRAME_RATE` | Frame-rate cap, in frames per second. |
| `LARP_UPSCALER` | `off`, `dlss`, `fsr`, `xess` (or `0`/`1`/`2`/`3`). |
| `LARP_UPSCALER_SCALE` | Render-scale factor from `0.33` to `1.0`. The text modes (`native`, `quality`, and so on) are `settings.ini` and `F10` values, not environment values. |
| `LARP_TEXTURE_DETAIL` | `full`, `1 level down`, `2 levels down` (or `0`/`1`/`2`). |
| `LARP_DRAW_SCALE` | `20%` to `150%`, or a factor. |
| `LARP_CROWD_DENSITY`, `LARP_TRAFFIC_DENSITY` | `0%` to `150%`, or a factor. |
| `LARP_PANEL_SCALE` | F9 overlay scale, `75%` to `200%` (a bare percentage or a factor). |
| `LARP_PERF_OVERLAY` | `1` shows the F9 performance panel from the start. |
| `LARP_WARM_MANIFEST` | `on`/`off`/`verify` for the pipeline warm manifest. |
| `LARP_PIPELINE_WORKERS` | Pipeline worker count (1 to 24; low memory reduces it). |
| `LARP_AMD_GLASS_PREPASS` | `1` forces the car-glass prepass on, `0` forces it off, unset follows the device table. |
| `LARP_COMPILER_GUARD` | `0`/`off`/`false` disables the AMD shader-compiler fault guard. Default on for AMD, off under Wine. |
| `LARP_KILLS_GO_ON` | `all`, `0`, or a list of shader hashes; enables AMD-only shader forms. On by default for AMD cards that are not classified as RDNA 2, which in this fork includes every APU except Rembrandt `0x1681`. Inert on non-AMD hosts. |
| `LARP_RT` | `off` traces rays against an empty TLAS; unset or `hardware` uses the host's ray tracing. |
| `LARP_SHADER_REPLACE` | Folder of compiled replacement shaders. |
| `LARP_D3D12_DRED` | `hw` enables hardware breadcrumbs for GPU crash reports. |
| `LARP_HITCH_MS` | Log frame intervals at or above this many milliseconds; `0` disables. |
| `LARP_HOST_RAM_FLOOR_MB` | Skip optional GPU copies below this free host memory threshold. |
| `LARP_PROMPTS` | Button-prompt style: `auto`, `keys`, `playstation`, `off`. |
| `LARP_ULTRAWIDE` | `1` enables the built-in ultrawide patches. |
| `LARP_MODS_DIR`, `LARP_NO_MODS` | Native mod folder, and `LARP_NO_MODS=1` to disable native mods. |
| `LARP_PARACHUTE_GUARD` | `1` enables the optional cutscene recovery guard on supported builds. |

Some settings also have environment variables that win over `settings.ini`; `vodka run` logs the
ones in effect with the option name.

## Recommended baseline: AMD APU, 16 GiB unified memory

This is the profile the fork was built around: a Ryzen 7 7735HS with a Radeon 680M (`gfx1035`),
16 GiB of LPDDR5-6400, and a 1024 MiB UMA carve-out. The console model is Series S, ray tracing
is off, FSR does the upscaling, and the stream budget is trimmed to fit the shared pool. Full
rationale and per-key notes are in [docs/AMD-APU-TUNING.md](docs/AMD-APU-TUNING.md).

```bash
LARP_FSR_PATH="$HOME/.local/share/vodka/fsr" \
  bash linux/run.sh "/path/to/title" -- \
    --console series-s \
    --stream-budget 4096 \
    --card-budget 1024
```

The same run as a `settings.ini`, written under the data directory at
`<TitleId>/settings.ini` (for example `~/.local/share/vodka/data/<TitleId>/settings.ini`). The
resolution is given at launch through `LARP_RESOLUTION`, not in the file, so it is left out here:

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
created on first run with comments describing every key; the same options are available in the
in-game `F10` menu. Quality-valued keys (`low`, `medium`, `high`, `ultra`) and switch-valued keys
(`off`, `on`) take their text or their stored number. Use `--card-budget 1024` only when the UMA
carve-out is genuinely 1024 MiB; otherwise let the layer read the system-reported budget and set
`--stream-budget` alone. Probe how the title behaves at a lower `stream_budget` before enabling
the more aggressive `[untested]` overrides.

## Hotkeys

Verified in `crates/larp-hle/src/modules/gameinput.rs` and
`crates/larp-hle/src/modules/gameinput/mnk.rs`:

| Key | Action |
| --- | --- |
| `F9` | Performance HUD (VRAM use/target/budget, render and output sizes, frame timings). |
| `F10` | Settings menu over the game, including the live Controls editor. |
| `F7` | First-person view toggle on supported builds. |
| `F5` | Force on-foot mode. |
| `F6` | Cursor lock/unlock. |
| `F8` | Cycle vehicle camera auto-center (`auto`, `off`, `on`). |
| `[` / `]` | Aim sensitivity down/up. |
| `Alt+Enter` | Toggle borderless fullscreen. |

## Security and integrity

- Runtime files are pinned by SHA-256 in `scripts/get-runtimes.ps1`, and the DLLs are additionally
  required to carry a valid Authenticode signature from the expected signer (Microsoft, NVIDIA,
  AMD, Intel). Files that are already present are re-verified on every invocation.
- On Linux, `linux/common.sh` checks the shader compiler against the known hash and refuses to
  replace an existing file. It also rejects Wine built-in DLLs masquerading as native
  `d3d12.dll`, `d3d12core.dll` or `dxgi.dll`.
- The loader refuses to write game-derived data into the source tree (`larp-core::policy`), and
  the wrapper rejects data, cache or prefix directories inside the checkout (`.larp-root`).
- Only run trusted mods. Native mods execute code in the game process.

## Building from source

The Windows build needs Rust, Visual Studio Build Tools with the C++ x64 workload and Windows SDK,
an x64 DirectX Shader Compiler, and (for the launcher) Node.js 24, pnpm 11 and WebView2. Use
`scripts/check.ps1` and `scripts/build-release.ps1` on Windows.

On Linux, cross-compile the CLI and shader replacements:

```bash
bash linux/build.sh --check-deps
bash linux/build.sh
bash linux/tests/launcher.sh
```

The executable lands in `target/x86_64-pc-windows-msvc/release/vodka.exe`, and compiled replacement
shaders in `target/shader-replace/`. Keep one Cargo target directory per checkout; sharing one
between checkouts can reuse stale binaries and stale pipeline blobs.

## License and credits

`uniVIed` is licensed under **GPL-3.0-or-later**, the same as upstream VODKA. The upstream
copyright and attribution are preserved in [LICENSE](LICENSE) and in the source headers. Any
binary release must be published with equivalent access to the complete corresponding source for
that exact build, as GPLv3 section 6 requires.

VODKA is by **skuza** and is built on the work of many upstream projects and contributors,
including VIctory (Marvisak), XCL (ivall), Darner (TrustNo1), the CNF `larp` build, LarpCity,
VI-Ultrawide (outcome), OceanDrive (SpaYco), Universal MFG-Unlocker (dashdogy), GIMZZY, and the
`vodka-rdna` work by VGLALALA and contributors that the `v0.7.0` Radeon path is based on. The full
credits list is in the upstream project and in [CHANGELOG.md](CHANGELOG.md).

This fork's documentation and rebase are maintained by
[triadwoozie](https://github.com/triadwoozie).
