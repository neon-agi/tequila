# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [v0.0.4] - 2026-12-26

### Added
- **Fused Character Compute Network (`XBOX_CHARGRAPH_FUSE=1`):** Replaces multi-dispatch character MLP passes inside subrender tasks with two fused compute dispatches (`trunk` + `wide`), fusing 42k+ character jobs per session with zero dropped deferred passes.
- **GPU Pool & Heap Stall Elimination (`heaps.rs`, `poolfix.rs`, `material_pool.rs`):** Added per-kind `CreateHeap` serialization (`CREATE_GATE`), 32 MiB UMA upload slabs with churn-aware spare retention (cutting >=20 ms `CreateHeap` stalls from hundreds down to single digits), enlarged GPU record/material pools (`XBOX_RECORD_POOL`, `XBOX_MATERIAL_POOL_MIB`), and a dual-ended bitmap material allocator (`0x00f_9f00`, bottom-up 256 B constants / top-down 16 B view tables).
- **Local Shadow Map Isolation & Hardened Async Compute (`local_shadow.rs`, `barriers.rs`, `queues.rs`, `copyback.rs`):** Added sporadic 1024x1024 D16 local shadow scratch isolation with zero hot-path overhead on non-matching lists, fixed compute barrier sync/access masks, added `WriteBufferImmediate` compute capability probing with `CopyBufferRegion` fallback, fenced direct brackets for compute readbacks, and `XBOX_ASYNC_PRELUDE_SPLIT`.
- **Mip Streaming, Audio Ring, Frame Deadlines & Build Profiles:** Added per-frame mip residency budgeting (`XBOX_MIPS_FRAME_BUDGET_US`), batched COM retirement (`retire_together`) and async `xbox-mip-sent` draining, incomplete mip-exchange refusal, 8-slot audio command ring (`XBOX_AUDIO_RING_8`), millisecond buffer deadlines, 60 fps loading-screen cap (`XBOX_LOADING_FPS`), opt-in bounded worker polling (`XBOX_WORKER_POLL_US`, default `0` for APU TDP safety), `[profile.release-znver5]`, and pre-CRT CPU ISA feature guard (`.CRT$XIAA`).
- **Zero Shader Cache Rebuild:** No changes to `crates/xbox-shader/` — existing `VSH2` shader and pipeline caches stay 100% warm.

## [v0.0.3] - 2026-12-26

### Added
- **Memory Guard, Compile Throttling, RAM Trim & Texture Heap Compaction (`xbox-gpu`):** Added `memguard` and `compilemem` learned-footprint throttling (eliminating OOM crashes during cold shader/pipeline compilation), `ramtrim` driver-cache trimming (`XBOX_RAM_TRIM=driver-cache`), and sparse `texheap` compaction (`XBOX_COMPACT_TEXTURES`).
- **Shader Compiler Optimization Passes & Rooted Bindings (`xbox-shader`, `xbox-gpu`):** Added exact guarded-select elimination (`XBOX_GUARDED_SELECTS`), extra exact compiler passes (`XBOX_OPT_MORE`, `XBOX_LOOP_ALIKE`, `XBOX_OPT_WAVE_FOLD`), RayQuery guarded hit reads, widened `flat()` raw loads, `HostShader::rooted` (`XBOX_ROOT_CONSTANTS`, `XBOX_ROOT_LISTS`) with 64-dword root-signature overflow fallback, and the `VSH2` shader cache format (one-time shader/pipeline cache rebuild on first launch).
- **Sharpening, HDR, Input, Audio & Replacement Shaders:** Added AMD CAS and RCAS sharpeners (`XBOX_SHARPENER`, `XBOX_SHARPEN_DIRECT`), HDR10 PQ transfer handling for FSR frame generation, 4096-stripe descriptor table locking, per-frame mip residency gating, a dedicated raw mouse input thread, a high-priority Opus voice decode worker thread, and 38 AMD RayQuery committed-hit guards across updated replacement shaders (`99` usable).

### Changed
- **Runtime, Loader & HLE Hardening (Phases 1–3):** Performance, memory-stability, and correctness improvements across `xbox-loader`, `xbox-hle`, and `xbox-gpu`, plus updated [CREDITS.md](CREDITS.md) attribution.

## [v0.0.2] - 2026-12-26

### Fixed
- **Startup Input Initialization Panic (`xbox-hle` / `gameinput.rs`):** Fixed a slice-length panic in `Device::new` where copying the 4-byte `b"xbox"` device ID prefix into a 7-byte slice (`id[..7]`) crashed `emu-xbox.exe` immediately on startup. Added a unit test covering device ID initialization.
- **Controls Path Test (`xbox-hle` / `gameinput/mouse.rs`):** Updated the case-insensitive candidate-path test fixture to match the `emu-xbox` directory name.

## [v0.0.1 — EMU-XBOX] - 2026-12-26

Initial public release of **EMU-XBOX** (`emu-xbox`).

### Highlights
- **Multi-Vendor DirectX 12 & Direct-UMA Runtime (`emu-xbox.exe`, `crates/xbox-*`):**
  - Supports NVIDIA RTX 20/30/40/50, AMD Radeon RDNA 2/3/3.5/4 & Strix Halo APUs, and Intel Arc (Alchemist / Battlemage / Core Ultra) on Windows 11 x64.
  - Lossless Xbox Series X visuals on `>= 8 GB` discrete and `>= 24 GB` UMA systems; safe `series-s` entry tier for `6 GB` discrete / `16 GB` UMA GPUs.
  - Bundled Agility SDK, 97 HLSL shader overrides (`shader-replace\`), hardware ACE compute queue, Wave32/Intel/AMD shader lowering passes, and SEH PSO creation guard.
- **Upscaling & Frame Generation:**
  - Native DLSS / DLSS-G, AMD FSR `3.1.6` / `4-int8` / `4` & FSR `3.1` FG, and Intel XeSS `2.0.2` & XeSS FG with vendor-aware auto defaults.
- **Memory Safeguards & Unbuffered SSD Streaming:**
  - Shared VRAM/RAM safeguard engine (`tools/safeguards.rs`), live WDDM memory watchdog with hysteresis recovery that skips VRAM downgrades when dedicated VRAM has headroom, and periodic OS RAM logging.
  - 4 KiB-aligned `FILE_FLAG_NO_BUFFERING` SSD reads for archive streaming and immutable warm `dstorage` store records (overridable via `XBOX_DSTORAGE_UNBUFFERED=0|1`) to prevent Windows active System File Cache bloat.
- **Installer, Configurator, HUD & Automated Benchmarking:**
  - Zero-dependency native Windows installer (`EMU-XBOX-Setup.exe`), `GameSetup.exe` with RAM/VRAM/Resolution presets & 4K Output Test mode, `launch.exe`, and `uninstall.exe`.
  - Translucent obsidian-glass `F8`/`F9`/`F10` HUD & menus with live position/opacity/keybind controls.
  - Automated `benchmark.exe` with bundled PresentMon `2.6.0`, isolated golden saves, 5-minute looped routes, and shareable 4K report submission packs.
