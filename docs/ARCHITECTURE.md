# Architecture

A module-by-module reference of the VODKA workspace at `v0.7.0`. The goal is orientation: where
each responsibility lives and how the pieces connect. File paths are relative to the repository
root.

## 1. The execution model in one page

An Xbox Series title is an x86-64 PE32+ image built for a Zen 2 CPU, the same architecture family
as a modern desktop CPU. The title's machine code therefore runs natively; nothing is emulated or
recompiled. What differs is the platform:

1. **Image loading.** `larp-pe` parses the image. `larp-loader` makes a lightly patched copy and
   loads it as a real Windows module, so debuggers, profilers, crash dumps, and stack walking all
   see it.
2. **Import binding.** Every import is resolved through `larp-hle`'s resolver: an HLE module
   implementation first, then the host DLL if the `HostPolicy` allows it, then a reporting stub.
   The title's own bundled DLLs are mapped and bound the same way.
3. **Command recording.** The title's D3D12.X command lists contain inlined command packets. The
   layer's lists keep the put limits at zero, so every command reaches `larp-gpu` as a method call,
   which it runs on host D3D12.
4. **Shader translation.** The title's shaders are DXBC containers carrying GCN (`gfx10`) code.
   `larp-shader` decodes the GCN, lowers it to an SSA intermediate representation, and emits SM 6.6
   DXIL that host D3D12 accepts. Replacement HLSL can override any program.
5. **Host rendering.** `larp-gpu` maintains heaps, resources, descriptors, root signatures,
   pipelines, and caches, and presents through DXGI. On Linux, host D3D12 is `vkd3d-proton` over
   Vulkan.
6. **Title specifics.** `larp-game` supplies per-build function offsets, signatures, byte patches,
   and the settings table; the hook modules in `apps/larp` install them.

The workspace pins Rust 1.98.1 (`rust-toolchain.toml`), targets `x86_64-pc-windows-msvc`, edition
2024, and `resolver = "3"`. The binary is `vodka` from package `larp`.

## 2. `apps/larp`: the command-line front end

The package is named `larp`; its binary is `vodka`. It is the only executable in the workspace
besides the launcher.

- `src/main.rs`: clap definitions for `inspect`, `census`, `lib-exports`, `shader-info`,
  `translate`, `prepare-shaders`, `run`, `config`, `nvprofile` (alias `nv-profile`). Also defines
  the global allocator (mimalloc, with the DarwinLucia low-commit tuning on Windows), the
  `VODKA-BUILD-ID` and `VODKA-CPU:x86-64-v3` markers, and logging setup.
- `src/run.rs`: the run sequence. Reads and prepares the image, identifies the build, mounts the
  package drive `G:` and temp drive `T:`, sets the console model, loads title DLLs, binds imports,
  installs hooks, and optionally starts the title's entry point on its own thread. It also wires
  upscalers (DLSS, FSR, XeSS), frame generation, prompts, DualSense, and the sleep inhibitor.
- `src/translate.rs`, `src/translate/prepare.rs`, `src/translate/discovery.rs`: shader translation
  and offline preparation. Defines `PrepareMode` (`fast`, `balanced`, `full`), worker sizing (the
  memory and AMD caps), and the streaming discovery scanner that sends containers to workers.
- `src/hooks.rs`, `src/subrender.rs`, `src/copyback.rs`, `src/pieces.rs`, `src/mips.rs`,
  `src/weather.rs`, `src/first_person_fov.rs`, `src/heap_events.rs`, `src/inspect.rs`,
  `src/census.rs`, `src/shader.rs`, `src/mods.rs`: per-area hooks and helpers invoked from `run.rs`.
  `mods.rs` also starts the built-in ultrawide patcher and loads native mods.
- `src/agility.rs`: Agility SDK handling on Windows.
- `build.rs`, `build_support/shader_output.rs`: build the replacement shaders and embed the build
  ID.

The hook modules take the build hash and the mapped image base. A hook is placed only when the
build is recognized and the function's entry bytes match the recorded signature, which keeps a
wrong-version executable from being patched.

## 3. Loader and PE (`larp-pe`, `larp-loader`)

### `crates/larp-pe`

Read-only parsing; it never modifies the file.

- `image.rs`: PE32+ headers, sections, imports, exports, TLS, build identity.
- `implib.rs`: COFF import libraries, used by `lib-exports`.
- `layout.rs`: raw file offsets for the fields the loader patches.

### `crates/larp-loader`

- `prepare.rs`: produces the patched copy. It marks the image as a DLL, clears the entry point and
  import directory, and detaches TLS callbacks so Windows maps and relocates it without running
  code. Pure and cacheable.
- `windows.rs`: loads the prepared copy as a real module through the Windows loader.
- `resolve.rs`: import resolution and the `UnimplementedPolicy` (`trap` or `zero`).
- `hooks.rs`, `detour.rs`, `callhook.rs`, `thunks.rs`: detours, import hooks, and generated stubs.
- `relocate.rs`, `tls.rs`, `tls_watch.rs`, `threads.rs`: relocation, static TLS, TLS callbacks, and
  thread start/end tracking.
- `crash.rs`, `stacks.rs`, `parachute_guard.rs`, `console_insn.rs`: crash reporting, stack dumps,
  the optional cutscene recovery guard, and console-instruction assistance.
- `ps5_rumble.rs`, `vehicle_notch.rs`: small feature hooks layered on the loader.
- `replay.rs`, `after.rs`: replaying and post-processing loader work.

The loader's public flow: `prepare` -> `load` (which writes into the cache `images` folder) ->
`load_title_dlls` -> `bind_imports` -> `spawn_main`. A late-DLL loader in `run.rs` handles
`LoadLibrary` at runtime.

## 4. HLE runtime (`larp-hle`)

The layer's implementation of the console API surface. The resolution order per import is HLE
module, then host, then stub.

- `lib.rs`, `registry.rs`: the module registry and the `HleResolver`.
- `runtime.rs`: process state, title manifest (`MicrosoftGame.config`) parsing, title ID, storage
  and save paths, settings file location, and title-DLL loader hooks.
- `modules/`: one module per console area.
  - `kernel.rs`, `xmem.rs`, `xasync.rs`, `waits.rs`: kernel objects, memory, async work, waits.
  - `d3d12x.rs`: the D3D12.X entry points; delegates to `larp-gpu`. Also wires the shader and
    pipeline caches and the watchdog heartbeat.
  - `dstorage.rs`, `dstorage/`: DirectStorage decoded-result cache.
  - `files.rs`, `storage.rs`, `xpackage.rs`, `xgamesave.rs`, `xgamesave/`, `xg.rs`, `xstore.rs`,
    `xuser.rs`: package paths, drives, storage quotas, saves, and user/store APIs.
  - `audio.rs`, `apu.rs`, `dsp.rs`, `media.rs`, `speech.rs`: XMA/Opus audio decoding, media, speech.
  - `gameinput.rs`, `gameinput/`: controllers, keyboard/mouse, DualSense, prompts.
  - `display.rs`, `xgameruntime.rs`, `xgame.rs`, `xgameui.rs`, `xsystem.rs`, `net.rs`,
    `xnetworking.rs`, `placement.rs`, `lifecycle.rs`: display, the gaming runtime, UI, system,
    networking, thread placement, and process lifecycle.
- `settings.rs`, `settings/`: loads and applies the layer's `settings.ini`, runs the in-game `F10`
  menu, and enforces the "environment wins over the file" rule.
- `mouselook.rs`, `vehicle.rs`, `native_actions.rs`, `firstperson.rs`, `population.rs`,
  `rainrange.rs`, `spatial_fallback.rs`: gameplay-level hook support shared across title modules.

`cpu.rs`-style detection and `host.rs` decide host policy; the console's synthetic adapter and
device are never treated as the host's. `host.rs` in this crate is the `HostPolicy` that decides
which shared DLLs may pass through to the host; the host *adapter* selection and Wine detection
live in `larp-gpu/src/host.rs`.

## 5. Shader translator (`larp-shader`)

The translator pipeline, in order:

1. `dxbc.rs`: parse the DXBC container. An Xbox shader carries an `XDAT` table indexing blobs,
   including `xbop` compiler options and the zlib-compressed GFX10 code (`dxil.rs`).
2. `gfx10/`: decode the GCN instruction stream (`mod.rs`, `opcodes.rs`, `fields.rs`, `sp3.rs`).
3. `ir.rs`, `ir/`: lower each instruction to a one-to-one SSA representation. Scheduling-only
   instructions are dropped; implicit operands (SCC, M0, EXEC) are made explicit; phis merge
   values at control-flow joins. Nothing is "raised"; each instruction keeps its exact semantics.
4. `emit/`: emit SM 6.6 DXIL.
   - `lower.rs`, `lower/`: the main lowering.
   - `container.rs`, `shader.rs`, `bitcode.rs`: container assembly and bitcode.
   - `meshexact.rs`, `meshcounts.rs`, `threading.rs`, `counted.rs`, `wave.rs`: mesh and
     thread-group fidelity, wave-size and lane semantics.
   - `postfx.rs`: screen-effect strips (`depth_of_field`, `vignette`, `heat_haze`, and the rest)
     by decoding the native code and recognizing the patterns.
   - `by_hash.rs`, `by_hash/`: per-program special cases.
   - `host.rs`, `validator.rs`: host pipeline description for offline checks and DXIL validation.
   - `sites.rs`, `sites/`: known instruction sites.
   - `f16native.rs`, `interphigh.rs`, `alike.rs`, `halves.rs`, `made.rs`, `own_bits.rs`,
     `rayquery.rs`, `intersect.rs`, `rect.rs`, `sampler.rs`: fidelity and AMD/ray-tracing forms.
5. `resource.rs`, `io.rs`, `structure.rs`, `spill.rs`, `native.rs`, `bvh.rs`: resource bindings,
   I/O signatures, structure layouts, register spilling, and the console ray-tracing structure
   builder.

`lib.rs` keeps each module's documentation in the crate so the source and docs cannot drift.

## 6. GPU layer (`larp-gpu`)

The D3D12.X-to-host-D3D12 bridge. Every area maps a console concept onto a host object.

- Device and adapter: `device.rs`, `dxgi.rs`, `console.rs`, `host.rs` (the single largest module:
  host selection, Wine detection, device creation, copy-back, wait handling).
- Resources: `resource.rs`, `heaps.rs`, `texheap.rs`, `hostmem.rs`, `cardmem.rs`, `poolheap.rs`,
  `ownedslab.rs`, `heapfeed.rs`, `refill.rs`, `sparse.rs`, `replay`-adjacent `pager.rs`,
  `residency.rs`. `cardmem.rs` owns the budget/target/reserve policy described in
  [AMD-APU-TUNING.md](AMD-APU-TUNING.md).
- Commands: `queue.rs`, `queues.rs`, `list.rs`, `list/thin.rs`, `list/thin/adapt.rs`, `fence.rs`,
  `framewaits.rs`, `barriers.rs`, `indirect.rs`, `signature.rs`, `query.rs`.
- Descriptors and roots: `descriptor.rs`, `descriptor/host.rs`, `descriptor/stage.rs`,
  `descriptor/setnames.rs`, `root.rs`, `rootsize.rs`, `sampler.rs`.
- Pipelines: `pipeline.rs`, `pipeline/make.rs`, `pipeline/make/prebind.rs`, `pipeline/host.rs`,
  `pipeline/created.rs`, `pipeline/blobs.rs`, `pipeline/manifest.rs`, `pipeline/samplers.rs`,
  `pipeline/compiler_guard.rs`. Pipelines are made on first draw; blobs are cached on disk; the
  warm manifest indexes them; `compiler_guard.rs` is the AMD fault guard.
- Shaders: `shader_cache.rs`, `shader_replace.rs`, `retired_shaders.rs`.
- Upscalers and frame generation: `dlss.rs`, `dlssfg.rs`, `fsr.rs`, `fsrfg.rs`, `xefg.rs`,
  `ffx.rs`, `streamline.rs`, `reflex.rs`, `framewarp.rs`, `hdr.rs`, `sharpen.rs`.
- Ray tracing: `rt.rs`, `bvh.rs`, `rr.rs`, `rr/`.
- Presentation and diagnostics: `frame.rs`, `pix.rs`, `capture.rs`, `overlay.rs`, `overlay/perf.rs`,
  `overlay/font.rs`, `stall.rs`, `askwhy.rs`, `nvprofile.rs`, `aftermath.rs`, `loopreport.rs`.
- Memory helpers: `mips.rs`, `mip_bias.rs`, `staging.rs`, `byteviews.rs`, `texture.rs`,
  `detile_gpu.rs`, `formatviews.rs`, `nullviews.rs`, `titleviews.rs`, `copyback.rs`,
  `copyback/`, `safecopy.rs`, `streamed.rs`, `regions.rs`.

`build.rs` and `d3d12ma/` build the D3D12 Memory Allocator C++ sources and a small SEH-guarded
shim.

## 7. Data formats and offline conversion

- `crates/larp-formats`: pure, I/O-free conversions.
  - `texture.rs`: the GPU's tiled layouts and copies to and from linear rows, from the AMD
    `gfx10addrlib`/`addrlib2` and `gfx10SwizzlePattern` patterns.
  - `bcpack.rs`, `abc.rs`: block-compressed and other texture containers.
  - `gfx.rs`: graphics container parsing.
  - `xma.rs`, `xma/tables.rs`: XMA audio.
- `crates/larp-pipeline`: the offline conversion framework. A `Converter` is deterministic
  bytes-in/bytes-out; results live in a content-addressed `Cache` keyed by converter id, version,
  and input bytes. Re-running after a game update or converter fix redoes only what changed.
- `crates/larp-deflate`: libdeflate 1.27 behind a one-decompressor-per-thread safe type.
- `crates/larp-opus`: libopus 1.5.2 behind a small safe decoder type, used by `modules/apu.rs`.

## 8. Title specifics (`larp-game`, `larp-ultrawide`)

- `crates/larp-game/src/hooks.rs`: the per-build function table. Each `Function` carries its RVA,
  its first whole instructions (the signature a detour verifies before patching), and its meaning.
  `CodePatch` entries carry the bytes to expect and replace.
- `lib.rs`: build identities by image hash. `identify(hash)` returns the build record that all
  hooks and settings key off.
- `settings.rs`: the option table. Each `Setting` has an INI key, page, label, one-line
  description, `Target` (a title settings-block field at an offset, or one of the layer's own
  options), choices, `When` (now, frame reset, or next start), and an optional environment
  variable. This table drives `settings.ini`, the `F10` menu, and the environment overrides.
- `mips.rs`, `subrender.rs`, `subrender_table.rs`, `sgd5.rs`, `prompts.rs`, `prompts/`,
  `early_pipelines/`: mip handling, render-phase recording, SGD5 containers, prompt graphics, and
  early pipeline lists.
- `crates/larp-ultrawide`: VI-Ultrawide vendored as a library, with `uw-options.ini` support and
  any-resolution patches used for 16:10 and 3440x1440 modes.

## 9. Core, launcher, and Linux wrapper

- `crates/larp-core`: configuration and path resolution (`config.rs`), the policy that rejects
  writing game-derived data into the source tree (`policy.rs`), logging (`logging.rs`), pad
  helpers, and the switch parser (`switch.rs`).
- `crates/larp-tracy`: Tracy instrumentation; all macros compile to nothing without the `tracy`
  feature.
- `launcher/`: a Tauri 2 application. `src/` is the TypeScript UI; `src-tauri/` is the Rust back
  end (`config.rs`, `hardware.rs`, `pcsetup.rs`, `process.rs`, `runtimes.rs`, `save_import.rs`,
  `updater/`, and so on). It requires WebView2 on Windows and is not used by the Linux CLI path.
- `linux/`: the bash wrapper. `common.sh` (path conversion, runner discovery, prefix checks,
  `pressure-vessel` mounts), `setup.sh` (compiler install and checks), `run.sh` (launch), `build.sh`
  (cross-build), and `tests/launcher.sh`.

## 10. Data and cache layout

The runtime never writes game-derived data into the source tree. On Windows the roots default to
`%LOCALAPPDATA%\larp\data` and `%LOCALAPPDATA%\larp\cache`; on Linux, `LARP_DATA_DIR` and
`LARP_CACHE_DIR` are set by the wrapper. A `data` or `cache` folder beside the executable takes
precedence when it exists and lies outside the checkout.

```text
<data>/<TitleId>/settings.ini       the layer's settings for the title
<data>/<TitleId>/saves/             game saves
<data>/<TitleId>/storage/           persistent local storage
<data>/<TitleId>/temp/              the T: drive
<cache>/shaders/                    translated DXIL
<cache>/pipelines/blobs/            compiled host pipeline blobs
<cache>/pipelines/blobs-<host>/     per vkd3d-proton host identity under Wine
<cache>/pipelines/warm-manifest-v1.bin
<cache>/dstorage/                   DirectStorage decoded results
<cache>/images/                     mapped image copies
```

The pipeline identity hash covers the executable, translation settings, screen-effect choices,
shader replacements, sampler places, host D3D12 runtime, and environment switches. A change to any
of them rotates the cache, which is why a driver or `vkd3d-proton` change forces a rebuild.

## 11. Dependency order

Verified from each crate's `Cargo.toml`:

```text
larp-core, larp-pe, larp-formats, larp-ultrawide, larp-deflate, larp-opus, larp-tracy
  (leaf crates, no internal dependencies)

larp-loader    -> larp-core, larp-pe, larp-tracy
larp-shader    -> larp-tracy
larp-pipeline  -> larp-core, larp-tracy
larp-game      -> larp-core, larp-formats
larp-gpu       -> larp-shader, larp-formats, larp-pipeline, larp-tracy
larp-hle       -> larp-core, larp-gpu, larp-loader, larp-pe, larp-formats,
                  larp-game, larp-deflate, larp-opus, larp-tracy
apps/larp      -> every runtime crate
```

- `larp-core`: no internal dependencies.
- `larp-pe`, `larp-formats`, `larp-ultrawide`, `larp-deflate`, `larp-opus`, `larp-tracy`: leaf
  crates.
- `larp-loader`: `larp-core`, `larp-pe`, `larp-tracy`.
- `larp-shader`: `larp-tracy`.
- `larp-pipeline`: `larp-core`, `larp-tracy`.
- `larp-game`: `larp-core`, `larp-formats`.
- `larp-gpu`: `larp-shader`, `larp-formats`, `larp-pipeline`, `larp-tracy`.
- `larp-hle`: `larp-core`, `larp-gpu`, `larp-loader`, `larp-pe`, `larp-formats`, `larp-game`,
  `larp-deflate`, `larp-opus`, `larp-tracy`. This is the top of the runtime stack: it composes the
  loader, the GPU layer, and the title-specific crate.
- `apps/larp` (`vodka`): every runtime crate.

The graph is acyclic. The GUI launcher is a separate Cargo project under `launcher/src-tauri`.

