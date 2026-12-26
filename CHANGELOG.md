# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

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
