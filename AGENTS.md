# AGENTS.md

Rules for every agent working in this checkout. ASCII only. Keep this file under
150 lines. These rules exist to protect one laptop's SSD and its 16 GiB of
unified RAM while running and building this fork.

## What this is

`uniVIed` is a downstream fork of `skuza-oss/vodka` (GPL-3.0-or-later), a
standalone Windows x64 Xbox Series compatibility layer. Preserve upstream
attribution and license headers. `origin` is the fork; `upstream` is
`skuza-oss/vodka`.

## Hardware and runtime

- Nobara Linux 44, GNOME 50 on Wayland (games run through XWayland).
- Ryzen 7 7735HS, Radeon 680M iGPU: `gfx1035`, PCI `0x1002:0x1681`, RDNA 2,
  1024 MiB UMA carve-out, 16 GiB LPDDR5-6400 shared between CPU and GPU.
- Xbox 360 pad `045e:028e`. Game data on a USB drive at
  `/run/media/triadwoozie/GTAVI` (read-only for the game container).
- Disk: WD PC SN5000S NVMe (`/dev/nvme0n1`). Treat all bulk writes as
  expensive.

## Never do these (SSD and RAM protection)

1. Never delete, move, or re-copy `cache/rpf-hot` (about 59.6 GiB) unless the
   user explicitly asks for it in that message. Re-staging it costs hours of
   NVMe writes.
2. Never delete persistent caches: `cache/mesa`, `cache/vkd3d`,
   `cache/pipelines/`, `warm-manifest-v1.bin`, `cache/vodka`, or the release
   tree's `shader-replace/`. They exist to stop repeated shader compilation.
3. Never run `cargo clean`, never delete `target/`, and never wipe a build
   cache to "fix" an error, unless the user explicitly asks. Rebuilds from
   scratch thrash both the NVMe and swap.
4. Never write PNG captures, logs, scratch archives, or build artifacts to
   `/tmp`. `/tmp` is a 6.9 GiB tmpfs (RAM). Keep logs and captures under
   `cache/` or another directory on `/home`.
5. Never add pause loops that poll `MemAvailable`, swap usage, or similar and
   sleep "waiting for memory". Fix the concurrency cap instead.
6. Keep the workload inside the 16 GiB unified pool: Series S profile, ray
   tracing off, FSR upscaling, `stream_budget` 2500-3500 MB.
7. Cap compile and prewarm concurrency at 4 to 8 workers (`CARGO_BUILD_JOBS=4`,
   `LARP_PIPELINE_WORKERS<=8`). More workers spend RAM and swap without
   finishing faster on this laptop.

## Building the Windows binary

- Use the repository script: `bash linux/build.sh`. It cross-builds with
  `cargo xwin build --locked --release --target x86_64-pc-windows-msvc -p larp`
  and compiles the shader replacements into `target/shader-replace/` through
  `apps/larp/build.rs` with DXC.
- Required environment: `PATH="$HOME/.cargo/bin:$PATH"`, `DXC` pointing at a
  working `dxc` (the bundle in `/home/triadwoozie/Documents/GTAVI/tools/bin`),
  `CARGO_BUILD_JOBS=4`, `CARGO_INCREMENTAL=0`, `RUSTUP_AUTO_INSTALL=0`.
- `CARGO_TARGET_DIR` rule: use `/tmp/cargo-target` only if `df -h /tmp` shows
  at least 5 GiB free AND that directory already holds a build cache. A cold
  build of about 300 crates overflows a 6.9 GiB RAM-backed tmpfs, so for a
  cold build use the on-disk directory
  `/home/triadwoozie/Documents/GTAVI/uniVIed/target` instead. Keep one target
  directory; never alternate between them to "clean up".
- Check `df -h /tmp /home` and `free -h` before a build. Stop and report if
  `/home` has less than 20 GiB free.
- Do not run `cargo xtask check`, `cargo xtask website-shots`, or
  `cargo build --release` directly; they bypass the cross-build setup.

## Launching the game

- Run in the foreground so progress is visible. Do not background, `nohup`, or
  detach the game process.
- Kill stale Wine first:
  `WINEPREFIX=/home/triadwoozie/Documents/GTAVI/prefix wineserver -k 2>/dev/null || true`.
- Use stock Mesa RADV. Never set `RADV_PERFTEST=nosam`, never set
  `VKD3D_CONFIG=nodxr` or similar feature-disabling flags.
- 1920x1080 windowed on XWayland: `unset PROTON_ENABLE_WAYLAND`, leave
  `VK_DRIVER_FILES` and `RADV_PERFTEST` unset.
- Export the USB data directory read-only to the container:
  `PRESSURE_VESSEL_FILESYSTEMS_RO=/run/media/triadwoozie/GTAVI`.
- Launch through `linux/run.sh` with the game path
  `/home/triadwoozie/Documents/GTAVI/gameassets/maingame` and Vodka options
  after `--`, for example `-- --console series-s`.
- The executable must be co-located with the `.rpf` archives in
  `gameassets/maingame`. `linux/common.sh` resolves paths with
  `realpath -m`, so use a hard link, not a symlink: a symlink makes the
  launcher look for `MicrosoftGame.Config` and title DLLs in the wrong
  directory (title id becomes `00000000`).
- When `PROTON_VERB=runinprefix` is used to keep stdout visible, set
  `WINEDLLOVERRIDES="d3d12,d3d12core,dxgi=n"` yourself; that verb skips
  Proton's `setup_prefix()`, which normally installs vkd3d-proton and DXVK.
- Never send gameplay input (no `LARP_AUTO_A=1`, no `--auto-a`, no synthetic
  button presses) while the game is compiling pipelines. Rendering and
  compiling then compete for the CPU and compile times balloon. Disable inputs
  during compilation runs, and only drive the pad once compilation is done.
- Never change the machine's power profile or AC/battery state. The user
  manages the profile themselves (battery saver with the lid closed; back to
  performance when gaming). Leave it alone.
- The game data drive is USB and is NOT mounted at boot. Before launching,
  check that `/run/media/triadwoozie/GTAVI` exists; if not,
  `udisksctl mount -b /dev/sda1`. Unmounted, six `.rpf` symlinks dangle and
  the title asserts at `+0x1ce6e13` (0x80000003).
- Diagnose with logs under `/home/triadwoozie/Documents/GTAVI/cache/vodka/`.
  Report the exact failing lines; do not retry a failing launch in a loop.
