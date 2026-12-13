# Linux setup

This guide runs the VODKA command-line runtime on Linux under Proton (`umu-run`) or Wine. It
avoids Windows-only pieces: PowerShell, `scripts/get-runtimes.ps1`, and the Tauri launcher
(`vodka-launcher.exe`, which needs the Edge WebView2 runtime). Everything here was verified
against the `v0.7.0` tree.

Components:

- **VODKA** (`vodka.exe`): the Windows x64 runtime, from the upstream portable ZIP.
- **Proton** through **umu-launcher** (`umu-run`): the default runner, using the Steam Runtime
  container (`pressure-vessel`).
- **`vkd3d-proton`**: supplies desktop D3D12 (`d3d12.dll`, `d3d12core.dll`) as native DLLs inside
  the prefix. On Windows this role belongs to the Agility SDK; on Linux it belongs to
  `vkd3d-proton`.
- **Mesa RADV**: the Vulkan driver behind `vkd3d-proton` on AMD.
- **`d3dcompiler_47.dll`**: Microsoft's shader compiler, needed to translate and compile the
  title's shaders. Not redistributed. Verified by SHA-256.
- **FidelityFX** (optional but recommended on AMD): the FSR runtime DLLs.

## 1. Host prerequisites

A 64-bit Linux host, an x86-64-v3 CPU with AVX2 (the portable build refuses to start without
AVX2), a current Mesa, and Vulkan tools for diagnosis.

Fedora:

```bash
sudo dnf install mesa-vulkan-drivers mesa-vulkan-drivers.i686 vulkan-tools cabextract unzip curl
```

Debian and Ubuntu:

```bash
sudo apt install mesa-vulkan-drivers vulkan-tools cabextract unzip curl
```

Confirm the GPU and driver before going further:

```bash
vulkaninfo --summary
```

A software renderer (llvmpipe) is not suitable. You should see RADV and the expected `deviceName`.

Install `umu-launcher` from your distribution or from the upstream releases, then install a
Proton build. GE-Proton is the most commonly reported working build; Proton Experimental also
works. The wrapper looks in:

- `$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton*`
- `$HOME/.steam/root/compatibilitytools.d/GE-Proton*`
- `$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam/...`
- `$HOME/.local/share/Steam/steamapps/common/Proton - Experimental`

Set `PROTONPATH` to select a specific install:

```bash
export PROTONPATH="$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton9-27"
```

## 2. Lay out the files

Keep the runtime, the game, and the mutable state in separate places. The wrapper enforces this:
it refuses data, cache, or prefix directories inside the checkout.

```text
~/vodka/                         the extracted portable ZIP (vodka.exe, shader-replace/, linux/)
~/games/<title>/                 your game files
~/.local/share/vodka/data/       saves and settings (default)
~/.local/share/vodka/proton/     the Proton prefix (default)
~/.cache/vodka/                  shader and pipeline caches (default)
```

Extract and verify:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
unzip vodka-win64.zip -d "$HOME/vodka"
cd "$HOME/vodka"
```

The Linux wrapper resolves its executable and shaders from the folder that contains `vodka.exe`
(`shader-replace/` must be beside it).

## 3. Install the shader compiler

Upstream's `linux/setup.sh --install-compiler` downloads the Microsoft Windows SDK cabinet,
verifies the cabinet hash, extracts `d3dcompiler_47.dll`, verifies the DLL hash, and publishes it
beside `vodka.exe` with a hard link. It refuses to replace an existing file.

```bash
sudo dnf install cabextract   # once
bash linux/setup.sh --check
bash linux/setup.sh --install-compiler
bash linux/setup.sh --check
```

Expected DLL SHA-256:
`3e56c1a0867aa04cbca948b3664fcac5d51275865cd044a45a3fd6ce636ee914`.

If you install the compiler by hand instead, place the verified `d3dcompiler_47.dll` beside
`vodka.exe`, or in the prefix at `drive_c/windows/system32/` (Proton also checks
`pfx/drive_c/windows/system32/`). The hash must match exactly.

`linux/setup.sh --check` verifies the files and prints the resolved runner, prefix, saves and
cache paths. It does not start the game.

## 4. Runtime DLLs, retrieved by hand

On Windows, `scripts/get-runtimes.ps1` downloads pinned files with SHA-256 checks and an
Authenticode signer check. On Linux there is no PowerShell, so retrieve them yourself and verify
each one before use. The script is the authoritative list of names, hashes, and signers.

Read the pinned values from `scripts/get-runtimes.ps1`; each component is a table entry with
`Files = @(New-RuntimeFile <name> <SHA256> <path-in-archive>)`. The relevant ones for an AMD APU
setup:

| Component | Files | Folder beside `vodka.exe` or under the data root |
| --- | --- | --- |
| `D3D12` | Agility SDK 1.620.2 (`D3D12Core.dll`) | **Skip on Linux.** `vkd3d-proton` provides D3D12. |
| `FSR` | `amd_fidelityfx_loader_dx12.dll`, `amd_fidelityfx_upscaler_dx12.dll` | `fsr/` |
| `SDL3` | `SDL3.dll` | needed only for the SDL DualSense path |
| `DLSS`, `Streamline`, `MFG`, `DLSSRR`, `DLSSINT8` | NVIDIA runtimes | not used on RDNA 2 |
| `XeSS` | `libxess.dll`, `libxess_fg.dll`, `libxell.dll` | `xess/` |

Procedure for FSR:

1. Obtain the pinned FidelityFX SDK 2.4.0 archive from the URL recorded in the script for the
   `FSR` component.
2. Extract `signedbin/amd_fidelityfx_loader_dx12.dll` and
   `signedbin/amd_fidelityfx_upscaler_dx12.dll`.
3. Verify both SHA-256 values against the script.
4. Place them in a folder outside the checkout, for example `~/.local/share/vodka/fsr/`.
5. Point `LARP_FSR_PATH` at that folder before launching.

Do not install the Windows Agility SDK on Linux. `vkd3d-proton` replaces it, and the Windows
`D3D12Core.dll` conflicts with the prefix's own D3D12.

SDL3, if used, is a single `SDL3.dll` placed in the search path the wrapper maps through
`LARP_SDL_PATH`.

## 5. Configure the wrapper

The wrapper reads these variables (all verified in `linux/common.sh` and `linux/run.sh`):

| Variable | Meaning |
| --- | --- |
| `VODKA_RUNNER` | `proton` (default) or `wine`. |
| `PROTONPATH` | Proton directory containing an executable `proton`. |
| `GAMEID` | umu game ID; defaults to `umu-default`. |
| `WINEPREFIX` | The prefix; defaults to `$XDG_DATA_HOME/vodka/$VODKA_RUNNER`. |
| `LARP_LINUX_DATA` / `LARP_DATA_DIR` | Saves root; defaults to `$XDG_DATA_HOME/vodka/data`. |
| `LARP_LINUX_CACHE` / `LARP_CACHE_DIR` | Cache root; defaults to `$XDG_CACHE_HOME/vodka`. |
| `LARP_GAME_EXE` | Default game path when none is passed. |
| `LARP_FSR_PATH`, `LARP_DLSS_PATH`, `LARP_STREAMLINE_DIR`, `LARP_XESS_PATH`, `LARP_SDL_PATH`, `LARP_MODS_DIR`, `LARP_MNK_BINDINGS` | Absolute Linux paths; the wrapper converts them to `Z:` Windows paths. |
| `LARP_AUTO_A` | `1` (or the `--auto-a` launch option) presses A every 500 ms for the first 45 seconds of input, so title/start prompts pass without a controller. Unset or `0` disables it. |

The wrapper sets `LARP_DATA_DIR`, `LARP_CACHE_DIR`, and `LARP_SHADER_REPLACE` itself (converted to
Windows paths), and sets `VKD3D_CONFIG=pipeline_library_app_cache` so `vkd3d-proton` can reuse its
pipeline library across runs. Under Wine it also forces native `d3d12`, `d3d12core`, `dxgi`, and
`d3dcompiler_47` DLLs.

Preview without launching:

```bash
bash linux/run.sh --print-env "/path/to/title"
bash linux/run.sh --config
bash linux/run.sh --dry-run "/path/to/title" -- --console series-s
```

`--print-env` prints the exact runner command and exits; it does not start Wine or Proton.
`--dry-run` binds imports without `--execute`. Neither renders a frame.

## 6. Prefix layout and `umu-run`

`umu-run` provisions the Steam Runtime (`pressure-vessel`) container and runs Proton inside it.
The container only sees the host filesystems that are mounted into it. The wrapper adds its own
directories, and any extra runtime folders, to `PRESSURE_VESSEL_FILESYSTEMS_RW` through
`expose_paths`. Paths under `/run/media/*` are passed through unlisted, which is what a Steam Deck
microSD game library needs.

If your game is on a drive the container cannot see, pass it as the game argument so the wrapper
exposes its directory:

```bash
bash linux/run.sh "/run/media/you/ExternalSSD/Games/<title>"
```

Confirm the drive is mounted first. Avoid colons, backslashes, and newlines in Linux paths; the
wrapper rejects them because they cannot be represented as Wine paths.

A first Proton run initializes the prefix and may take longer. Subsequent runs reuse it. Do not
share a prefix between plain Wine and Proton.

## 7. Wine instead of Proton

Use a dedicated, initialized 64-bit prefix with the standard `Z:` mapping to `/`, and configure
x64 `vkd3d-proton` (`d3d12.dll`, `d3d12core.dll`) and DXVK (`dxgi.dll`) in
`drive_c/windows/system32`, or place the three trusted x64 DLLs next to `vodka.exe`. Wine's
built-in D3D12 is not sufficient.

```bash
export VODKA_RUNNER=wine
export WINEPREFIX="$HOME/.local/share/vodka/wine"
# optionally: export WINE=/absolute/path/to/wine
bash linux/setup.sh --check
bash linux/run.sh "/path/to/title" -- --console series-s
```

The wrapper's `check_wine_dll` rejects Wine built-in DLLs that carry the "Wine builtin DLL" marker
in the DOS stub, so a misconfigured prefix fails with a clear message instead of rendering
incorrectly. The wrapper does not overwrite prefix DLLs.

## 8. Persistent shader caches

Cache layout under the cache root:

```text
<CACHE>/shaders/                     translated DXIL per shader
<CACHE>/pipelines/                   compiled host pipeline blobs
<CACHE>/pipelines/blobs/             D3D12 pipelines
<CACHE>/pipelines/blobs-<host>/      under Wine, one folder per vkd3d-proton host identity
<CACHE>/pipelines/warm-manifest-v1.bin
<CACHE>/dstorage/                    DirectStorage decoded results
```

Under Wine and Proton, the pipeline blobs go into a per-host folder named `blobs-<host>`. The
host identity is derived from the `vkd3d-proton` pipeline-library header: D3D12 build, interface
key, and driver UUID. Keep it stable for a warm cache:

- Keep the same `vkd3d-proton` version and the same Mesa/RADV driver while the cache is warm. A
  driver or interface change alters the host identity and rebuilds the blobs.
- Keep `VKD3D_CONFIG` including `pipeline_library_app_cache`, which the wrapper sets.
- Do not point two different runners (Proton and Wine, or two Proton builds) at the same prefix.
  Their host identities differ and the blobs will be rebuilt.

Mesa RADV's own disk cache is separate and lives in `~/.cache/mesa_shader_cache` (or
`MESA_SHADER_CACHE_DIR` if set). Set `MESA_SHADER_CACHE_DIR` to a persistent path, and
`MESA_SHADER_CACHE_MAX_SIZE` to bound it. Keeping it across runs avoids recompiling the SPIR-V
that `vkd3d-proton` produces into GPU code. `MESA_SHADER_CACHE_DISABLE=false` must remain the
default.

```bash
export MESA_SHADER_CACHE_DIR="$HOME/.cache/mesa_shader_cache"
export MESA_SHADER_CACHE_MAX_SIZE=4G
```

`vkd3d-proton` also has its own shader cache; leave its defaults in place and keep the prefix.

## 9. Offline pipeline prewarming

`prepare-shaders` fills the shader cache without running the game. `linux/run.sh` always inserts
`run`, so call `vodka.exe` through the runner directly, with `Z:` paths. With umu:

```bash
export PROTONPATH="$HOME/.local/share/Steam/compatibilitytools.d/GE-Proton9-27"
export GAMEID=umu-default
export LARP_DATA_DIR='Z:\home\you\.local\share\vodka\data'
export LARP_CACHE_DIR='Z:\home\you\.cache\vodka'
export LARP_SHADER_REPLACE='Z:\home\you\vodka\shader-replace'

umu-run 'Z:\home\you\vodka\vodka.exe' prepare-shaders 'Z:\home\you\games\title' \
  --prepare-mode full --jobs 8
```

Adjust the `Z:` paths to your layout. `--prepare-mode` takes `fast`, `balanced`, or `full`;
`--pipelines` is an alias for `full` and cannot be combined with `--prepare-mode`. On AMD,
pipeline preparation caps itself at 8 workers unless `--jobs` says otherwise, because the AMD
driver compiler used more memory and crashed at higher concurrency.

Warm the pipeline blobs from the same runner you will play with. The blob folder name depends on
the host identity, so warming under Proton does not warm a Wine prefix's blobs.

After a successful full preparation, keep the cache. On the next start the warm manifest passes
over pipelines whose blobs are on disk, so the game starts without re-describing or re-translating
them. `LARP_WARM_MANIFEST=verify` checks every entry against the disk; `off` disables the
manifest.

## 10. Troubleshooting

| Symptom | Check |
| --- | --- |
| `Missing Microsoft shader compiler` | Run `bash linux/setup.sh --install-compiler`; verify the DLL hash. |
| `Load4` missing on `RWByteAddressBuffer` | The shader compiler in use is wrong. Use the verified `d3dcompiler_47.dll`; the wrapper requests the native compiler. |
| `Missing native d3d12.dll` (Wine) | Configure x64 `vkd3d-proton` and DXVK in the prefix, or place them beside `vodka.exe`. |
| Renders nothing, `vulkaninfo` shows llvmpipe | Install the Mesa Vulkan driver package for your GPU; remove any `VK_ICD_FILENAMES` override. |
| Game not visible to the container | Pass the game path so the wrapper exposes its directory; removable drives under `/run/media/` are handled. |
| Stutter on first visit to a scene | Run full `prepare-shaders`, keep the warm cache, and keep the driver and `vkd3d-proton` versions stable. |
| vkd3d-proton shader translation failure | Try `LARP_LOOP_SHAPE=1` on a build that includes it; it changes translation and may rebuild caches. Unset it to restore the default. |

When reporting an issue, include the runner (Proton version or Wine version), GPU, Mesa and
`vkd3d-proton` versions, the game build, and the terminal output. Issues that also reproduce on
upstream Windows NVIDIA setups belong upstream; Linux- and RDNA APU-specific reports belong here.
