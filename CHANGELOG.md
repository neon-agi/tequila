# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [v3.4.1 — TEQUILA] - 2026-12-26

> **Note:** Zero shader-cache invalidation — existing compiled shader and pipeline caches from `v3.3.0` and `v3.4.0` remain valid.

### Added & Fixed
- **Unbuffered SSD Reads for Streaming & Decoded Asset Cache (`crates/tequila-hle/src/modules/dstorage.rs`, `crates/tequila-hle/src/modules/dstorage/store.rs`):**
  - Added 4 KiB-aligned `FILE_FLAG_NO_BUFFERING` reads (`AlignedBuf` reusable 4 MiB chunked bounce buffer) for SSD archive reader handles and immutable warm `dstorage` store records (with automatic buffered fallback for newly appended records, HDDs, or unsupported volumes; overridable via `TEQUILA_DSTORAGE_UNBUFFERED=0|1`).
  - Eliminates multi-gigabyte Windows active System File Cache bloat during long sessions, preserving ~2.5–3 GB of free OS RAM.
- **Dedicated-VRAM Watchdog & Recovery Tuning (`crates/tequila-gpu/src/cardmem.rs`, `crates/tequila-gpu/src/shadow.rs`):**
  - Stopped the live memory watchdog from downgrading `kept_mips` and `texture_drop` (`-1/-2 mip`) on low OS RAM when VRAM textures reside strictly inside dedicated VRAM with headroom (e.g., >= 8 GiB UMA carveouts or discrete GPUs with negligible `L0` spill); trims empty spare heaps instead.
  - Lowered the OS RAM safeguard recovery floor from `2,560 MiB` to `1,536 MiB` on `<= 18 GiB` OS RAM partitions.
  - Added host OS RAM (`os ram <avail> MB free of <total> MB`) to the periodic `memory:` log line in `shadow.rs`.

## [v3.4.0 — TEQUILA] - 2026-12-25

> **Note:** Zero shader-cache invalidation — existing compiled shader and pipeline caches from `v3.3.0` remain valid.

### Added & Fixed
- **GameSetup & Installer UI/UX Overhaul (`gamesetup/main.rs`, `installer/main.rs`):**
  - Fixed dropdown index-mismatch resets when changing upscaler, Frame Gen, or other filtered controls via live `combo_items` tracking.
  - Added top **RAM / VRAM / Resolution** (9 resolutions with display nicknames) preset auto-cascade, automatic first-launch preset application when `options.ini` is absent, `Texture Filtering` (`Default / 16x / 16x-sharp`) control, `"1 level down"` / `"2 levels down"` texture detail mapping, yellow dirty-field highlighting with **Apply / Cancel** buttons, bottom-left **Benchmark Mode (4K Output Test)** + **Disable safeguards (unlock all)** checkboxes, and unified **Save & Launch Game** action.
- **Default 4K Output Test Benchmarks & Streamlined Scripts (`benchmark/main.rs`, `presets/bench-*.script`, `tools/package-release.ps1`, `tools/make-portable.ps1`):**
  - Clicking `benchmark.exe` (default invocation without `--current-res`, `--custom-settings`, `--settings`, or `--series-s`) now defaults to full **4K Output Test submission mode** (`3840x2160` Quality, Series X, RT on, FG off, `TEQUILA_4K_OUTPUT_TEST=1`, WDDM memory safeguards ON) and derives memory/preset budgets directly from the host hardware's `safeguards::derive_plan` instead of inheriting stale low-VRAM presets from `runner\options.ini`.
  - Streamlined benchmark templates to two `<= 6 min` scripts (`bench-fresh-boot.script` and `bench-golden-save.script`), removing the legacy quick scripts; spaced fresh-boot intro skip holds with clean right-turn movement, added frequent gamepad `A` jumps and obstacle back-out to golden-save, fixed fresh-boot proof screenshot matching on `(BENCH_START)`, and raised the fresh-boot post-ready watchdog to `780 s`.
- **6 GB VRAM Safeguards & Input Script Polish (`tools/safeguards.rs`, `crates/tequila-hle/src/modules/gameinput/script.rs`):**
  - Raised `VramTier::Gb6` `stream_budget_mb` (`1600 -> 1800 MB`, including 4K Output Test on 6/8 GB tiers) and disabled `alias_share` on 24–32 GB AMD UMA hosts simulating 6 GB VRAM.
  - Cleared `dred-next-run.txt` on clean scripted `quit` in `script.rs` and added `BACKSPACE` / `BACK` key support with unit tests.

## [v3.3.0 — TEQUILA] - 2026-12-25

> **Note:** First launch after upgrading from `v3.2.1` or earlier performs a one-time cold shader/PSO cache rebuild for the new Wave32/Intel lowering passes.

### Added & Fixed
- **Intel Arc & Wave32 GPU Stability (`host.rs`, `draw.rs`, `rt.rs`, `tequila-shader`):**
  - Propagated `prior_gpu_writes` across split `list_cut` parts (`TEQUILA_PART_WRITES`) so cross-part resource barriers are preserved on Intel Arc GPUs (addresses [#3](https://github.com/neon-agi/neon-tequila/issues/3) & [#4](https://github.com/neon-agi/neon-tequila/issues/4)).
  - Added all-thread in-flight command-list breadcrumb marker resolution (`try_snapshot_inflight_notes` / `resolve_breadcrumb_markers`) and automatic 1-session post-crash DRED arming (`dred-next-run.txt`, cleared on clean exit).
  - Added Wave32/Intel shader lowering passes while keeping AMD RDNA native fast lowering intact: Intel bitcast `med3` select, 64-bit typed `image_atomic_umax` ROV/CAS fallback (`TEQUILA_TYPED_ATOMIC64_FALLBACK`), `s_waitcnt_vscnt null, 0` workgroup barrier preservation (`TEQUILA_STORE_WAITS`), Wave32 cross-half barrier synthesis (`TEQUILA_HALVES_MEET`), Wave32 shared-memory light-mask accumulation (`TEQUILA_LIGHT_WORDS_SHARED`), nested-loop `fold_limits` guard (`TEQUILA_LOOP_LIMIT_NESTS`), and uniform control-flow barrier hoisting (`TEQUILA_EVEN_WAITS`).
  - Kept lossless Series X ray tracing enabled on `>= 8 GB` Intel Arc GPUs.
- **Engine Threading, Crash & Startup-PSO Hardening (`queue_put.rs`, `job_contexts.rs`, `phase_room.rs`, `hooks.rs`, `detour.rs`, `pipeline/`, `ziplogs.rs`):**
  - Added `WaitOnAddress` / `WakeByAddressAll` queue-slot wakeup (`TEQUILA_QUEUE_PUT_WAKE`), frame-job batch context pool expansion `3 -> 16` (`TEQUILA_JOB_CONTEXTS`) plus 5 s exhaustion wait (`TEQUILA_JOB_CONTEXT_WAIT`, with `call_stub` multi-slot allocation support in `tequila-loader`), 128-entry render-phase job ring backpressure wait (`TEQUILA_PHASE_QUEUE_WAIT`), early loading-screen frame-heap global-constants guard (`TEQUILA_GUARD_LOADING_CONSTANTS`), and clean bare `WM_CLOSE` shutdown handling.
  - Pre-queued 626 startup pipeline variants from `known-variants.bin` (`TEQUILA_KNOWN_VARIANTS`), enabled the SEH PSO creation guard across all Windows GPU vendors with per-driver fault quarantine (`driver-faults.txt`, `TEQUILA_PSO_QUARANTINE`), added `>= 20 ms` D3D12 stall diagnostics for `CreateHeap`/heap-release/`ExecuteCommandLists`, and upgraded `tequila.exe zip-logs` to `zlib-rs` raw DEFLATE bundling trailing pipeline recipes and fault logs.
- **VRAM/RAM Hysteresis, Driver-Cache Resilience & Large Pages (`cardmem.rs`, `mips.rs`, `heaps.rs`, `blobs.rs`, `launcher/main.rs`):**
  - Added 60 s VRAM watchdog hysteresis recovery (`restore_watchdog_cap_mb`), pre-switch upscaler empty-spare trim, churn-aware spare heap retention (`TEQUILA_HEAP_KEEP`), lazy post-device NVIDIA `DXCache` shrink detection & `.blob` re-warm (`TEQUILA_CHECK_DRIVER_CACHE`), and automatic `MIMALLOC_ALLOW_LARGE_OS_PAGES=1` (`large_pages = default`) on `>= 28 GiB` RAM hosts.
- **Visual, Display, Audio, Input & OS Guards (`pipeline/host.rs`, `planes.rs`, `xefg.rs`, `audio.rs`, `lifecycle.rs`, `gameinput.rs`, `stall.rs`, `advisor.rs`, `sampler.rs`):**
  - Added `D16_UNORM_S8_UINT` (`118`) `DepthBias * 256` shadow-acne scaling (`TEQUILA_D16_BIAS`), XeSS-FG non-16:9 letterbox/pillarbox HUDless viewport rect tagging, dynamic `avrt.dll` `Pro Audio` MMCSS XMA decoder registration (`TEQUILA_AUDIO_MMCSS`), `SC_SCREENSAVE`/`SC_MONITORPOWER` & focus-scoped Sticky/Filter/Toggle Keys suppression (`TEQUILA_ACCESSIBILITY_KEYS`), pad rumble mute while actively on KB+M (`TEQUILA_PAD_RUMBLE_ON_MNK`), sleep-aware stall watchdog (`TEQUILA_STALL_AWAY`), sub-ms frame clock remainder carry (`TEQUILA_CLOCK_CARRY`), Power Saver / single-channel desktop RAM / Raptor Lake microcode `< 0x12B` advisor checks, and opt-in `texture_filtering = default | 16x | 16x-sharp` (`TEQUILA_TEXTURE_FILTERING`).

## [v3.2.1 — TEQUILA] - 2026-12-23

### Changed
- **Repository, Binary & Script Cleanup (Zero Shader-Cache Invalidation):**
  - Cleaned user-facing strings, comments, test identifiers, benchmark script templates, and documentation across the repository and rebuilt `Setup.exe` and the portable ZIP with the cleaned binaries.

## [v3.2.0 — TEQUILA] - 2026-12-23

### Added & Fixed
- **Intel Arc / Battlemage Runtime Stability Fixes (Zero Shader-Cache Invalidation):**
  - Added runtime-only Intel fixes gated behind `is_intel()`: split `is_intel_vendor()` / `is_intel()` / `is_intel_xe_hpg()`, `host::retire()` for unused PSOs, no-op blend state for non-integer `RenderTargetWriteMask == 0`, `ID3D12Device6::SetBackgroundProcessingMode(DISABLE_BACKGROUND_WORK)`, `keep_command_memory` (`TEQUILA_COMMAND_MEMORY`), per-list command allocators (`TEQUILA_ALLOCATOR_PER_LIST`, default ON on Battlemage Xe2), RAM-scaled IGC compile gate (`3`/`4`/`6` concurrent PSOs + pause when free RAM `< 2.5 GiB`), `mesh_rest` PSO guard + 64 KiB `list_cut` (`TEQUILA_LIST_CUT`), and live F10 VRAM telemetry.
- **Cross-Hardware VRAM & RAM Safeguards, Live Watchdog & Interactive Setup UI (`tools/safeguards.rs`, `tools/hw_detect.rs`, `apps/tequila/src/run.rs`, `cardmem.rs`, `mips.rs`, `overlay.rs`, `gamesetup/main.rs`, `installer/main.rs`, `settings/menu.rs`):**
  - Added shared zero-dependency rules engine (`tools/safeguards.rs`) compiled into `tequila.exe`, `launch.exe`, `GameSetup.exe`, `TEQUILA-Setup.exe`, and `benchmark.exe`, using live DXGI `IDXGIAdapter3::QueryVideoMemoryInfo` WDDM budgets minus safety reserve.
  - Added non-blocking startup clamp in `tequila.exe` (works even on direct CLI launches without `launch.exe`) with a 10 s bottom-center HUD notice (`Place::Notice`), plus a live VRAM/RAM watchdog (`WatchdogState`) that steps down `kept_mips` and `texture_drop` automatically under sustained memory pressure.
  - Replaced flat preset lists in `GameSetup.exe` and `TEQUILA-Setup.exe` with interactive **RAM + VRAM + Resolution** 3-dropdown combos, live vendor/compatibility filtering (upscalers, FSR versions, FG, Anti-Lag 2, Reflex), read-only auto Advanced limits, **`4K Output Test`** checkbox (fixed `3840x2160` Quality / Series X with WDDM memory safeguards ON and HUD badge), and bottom **Disable safeguards (unlock all)** override; mirrored safeguard caps in the in-game `F10` menu.
- **Installer, Portable ZIP & Source Build Parity (`launcher/main.rs`, `tools/make-portable.ps1`, `presets/options.ini`, `README.md`):**
  - First launch of portable ZIP or source builds (no `configured = 1` stamp in `runner\options.ini`) now auto-detects hardware and writes the exact same safe RAM/VRAM/Resolution `options.ini` & `settings.ini` combo as `TEQUILA-Setup.exe`.
  - Added `tools/make-portable.ps1` to assemble matching self-contained portable folders directly from source (only the optional golden save remains installer-exclusive).
- **5-Minute Looped Benchmark & Script Engine (`script.rs`, `benchmark/main.rs`, `presets/bench-*.script`):**
  - Added `<when> loop <total>s [every <cycle>s] { ... }` block expansion to the input script engine with strict syntax and anchor validation.
  - Updated default benchmark scripts to wait 15 s in-world (`draws/frame >= 500`) then run a 300 s symmetric figure-8 on-foot movement loop (`stick l` + sprint `A`, `W`+`SHIFT` fallback, slow right-stick turns, no LT/aim), added `--quick` (70 s, default for `--ab-ace` / `--ab-fence` / `--suite`) and `--full` (300 s, default for `--single` & `--4k`), raised default post-ready watchdogs to `600s` (full) / `240s` (quick), wired `--4k` to the **`4K OUTPUT TEST`** safeguarded profile, and added draw-drop stretch warnings in reports and `history.jsonl`.

## [v3.1.2 — TEQUILA] - 2026-12-23

### Fixed
- **Clean Tagged Release Version Stamp:**
  - Rebuilt `tequila.exe` from the clean annotated `v3.1.2` tag so the F9 Perf HUD, Mini HUD, window title, and `tequila.exe --version` display `v3.1.2` instead of `v3.1.0-dirty`.
- **In-Game Run Menu Version (`crates/tequila-gpu/src/lib.rs`, `crates/tequila-hle/src/run_menu.rs`):**
  - Added `tequila_gpu::build_version()` and wired it into the Run Menu so it displays the exact release tag (`v3.1.2`) instead of falling back to `vdev` (and prevents double `vv` prefixing).
- **Automated Release Packaging Gate (`tools/package-release.ps1`):**
  - Rejects `-dirty` versions, verifies `installed\runner\bin\tequila.exe --version` equals `TEQUILA <Version>`, scans binary strings to reject any embedded `vN.N.N-dirty` strings, requires `<Version>` in binary strings, and checks SHA-256 parity with `target\release\tequila.exe` before packaging. Synchronized `installed\runner\BUILD.txt` stamping.

## [v3.1.1 — TEQUILA] - 2026-12-21

### Fixed
- **XeSS Frame Generation Stutter Collapse (`crates/tequila-gpu/src/xefg.rs`):**
  - Disabled `xellSleep` by default (keeping `xellSetSleepMode(bLowLatencyMode = 1)` and all 6 XeLL markers active; opt back in with `TEQUILA_XELL_SLEEP=1`) to eliminate 120–132 ms `XeLL` feedback-loop stutter spikes during camera movement, shader compiles, and cutscenes/videos while preserving smooth 50/50 display pacing (`~13.1–14.0 ms` at 1440p Quality, `~22.8–23.0 ms` at 4K Quality).
- **XeSS FG Pause/Resume Ordering & Hysteresis (`crates/tequila-gpu/src/xefg.rs`):**
  - Added 2-frame resume hysteresis after menus/videos and ensured `xefgSwapChainSetEnabled(true)` runs before `TagFrameResource` (skipping resource tags while disabled) to prevent `ERROR_MISMATCH_INPUT_RESOURCES (-12)` transitions.
- **XeSS Ultra Performance Per-Frame Context Re-Init (`crates/tequila-gpu/src/xess.rs`):**
  - Tracked `requested_render` in `Runtime` and updated `runtime_fits()` so render resolutions slightly below `xessGetOptimalInputResolution`'s `min_render` (such as `848x480` vs `854x480` at 1440p Ultra Performance) reuse their initialized context instead of recreating it every frame (`484 -> 1` init, `25.62 -> 83.79 fps avg` PresentMon).

## [v3.1.0 — TEQUILA] - 2026-12-21

### Added
- **Native Intel XeSS Upscaling (`crates/tequila-gpu/src/xess.rs`):**
  - Dynamic `libxess.dll` integration (ABI-matched to Intel XeSS SDK 3.0.2; bundled `libxess.dll` 2.0.2, `libxess_fg.dll` 1.3.1, and `libxell.dll` self-contained under `runner\bin\xess\`).
  - Boot-time eager initialization in `xess::create()`, dynamic quality range selection, resource barrier handling, NIS sharpening compatibility, and automatic frame-generation input sharing (works seamlessly with `XeSS FG`, `FSR FG`, and `DLSS-G`).
  - Wired into `settings.ini` (`upscaler = xess`), `F10` menu, `F8` Performance HUD (`XeSS <ver>` and active `XeSS FG <ver> <N>x`), all 11 locale files, `GameSetup.exe`, `benchmark.exe`, and `hw_detect.rs` (Intel Arc defaults to `xess`).
- **AMD FSR 4.1.2 INT8 Option (`ffx.rs`, `fsr.rs`, `GameSetup.exe`):**
  - Added `fsr_version = 4-int8` loading from self-contained `runner\bin\fsr4-int8\` (bundled with RDNA 3 / 3.5 `exact` INT8 weights), falling back safely to `FSR 3.1.6` if the folder is absent.
  - Added `FSR 4 INT8` HUD badge formatting (trimming redundant vendor suffixes so `F8` stays crisp) and benchmark report provider detection.

### Fixed
- **Wave32 GPU Daytime Overexposure (`93cbd0fbe56c13e3.compute.views`, closes [#2](https://github.com/neon-agi/neon-tequila/issues/2)):**
  - Added `min-wave-lanes 64` to `shaders/replace/93cbd0fbe56c13e3.compute.views` so Wave32 GPUs (NVIDIA RTX / Intel Arc) skip the `[WaveSize(64)]` override cleanly instead of hitting `0x80070057` and dropping the bloom/exposure downsample pass.
  - Added automated `[WaveSize(64)]` `.views` regression guards in both `shader_replace` unit tests and `tools/package-release.ps1`.
  - Added runtime `E_INVALIDARG` fallback in compute PSO creation (`pipeline/host.rs`) that retries with the translated DXIL shader if a replaced compute shader is ever refused.
- **`WaitForSingleObject` Failure Handling (`crates/tequila-gpu/src/host.rs`, closes [#1](https://github.com/neon-agi/neon-tequila/issues/1)):**
  - Added `poll_event()` distinguishing `WAIT_OBJECT_0` (signaled), `WAIT_TIMEOUT`, and `WAIT_FAILED`/unexpected statuses (capturing `GetLastError()` immediately before logging).
  - Updated `wait_card` and `wait_long` (release and diagnostics builds) and all 4 callers (`card_back`, `relay_fetch`, `level_read_back`, `relay`) to return/handle wait errors, restore `working` state, and verify fence completion values before reading back GPU memory. Added unit tests covering invalid handles and real Win32 events.

## [v3.0.1 — TEQUILA] - 2026-12-20

### Fixed & Improved
- **Per-Monitor V2 DPI & Display-Aware Window Scaling (`GameSetup.exe`, `TEQUILA-Setup.exe`, `uninstall.exe`):**
  - Enabled Per-Monitor V2 DPI awareness with automatic `AdjustWindowRectExForDpi` sizing and `SPI_GETWORKAREA` clamping/centering so none of the native setup dialogs clip or go off-screen at 125%–200%+ Windows display scaling.
  - Escaped all Win32 `&` groupbox/button mnemonics (`&&` instead of `_` underlines), widened hardware info banners and dropdowns to eliminate horizontal text clipping, and shortened verbose `hw_detect.rs` summary lines.
- **Post-Install UX (`installer/main.rs`):**
  - After installation succeeds, the **Install TEQUILA** button is disabled and hidden, and **Close** switches to **Finish** and takes focus (on error, **Install TEQUILA** re-enables for retry).
- **4K-Default 70-Second Benchmarking (`benchmark.exe`):**
  - `benchmark.exe` now defaults to the standardized **4K Quality lossless Series X profile** (`3840x2160`, `RT=on`, `FG=off`) on `>= 8 GB` / Series X setups with a **70-second** capture window (`w5.0s..w75.0s`) and adds `--current-res` to benchmark your saved `GameSetup.exe` resolution instead.
  - Added `duration_s` reporting in `history.jsonl` and report packs, plus automatic migration of legacy 50 s default scripts.
- **Display-Aware `UMA Auto` & Native `Motion Blur` Default (`gamesetup/main.rs`, `installer/main.rs`):**
  - `UMA Auto` (`>= 28 GB` unified memory) now picks `1920x1080` on 1080p displays and `2560x1440` on 1440p/4K displays.
  - Added `Default (Native Series X On)` to the `Motion Blur` dropdown in `GameSetup.exe` so saving options no longer silently flips native motion blur to `off`.

## [v3.0.0 — TEQUILA] - 2026-12-20

### Added
- **Multi-Vendor GPU & CPU Auto-Detection (`tools/hw_detect.rs`, `host.rs`, `amdgen.rs`, `installer/main.rs`, `gamesetup/main.rs`, `launcher/main.rs`):**
  - Shared zero-dependency DXGI `IDXGIFactory6` + D3D12 (`ARCHITECTURE1`, `OPTIONS5` DXR 1.1, `OPTIONS12` Enhanced Barriers) + `__cpuid` / `GetLogicalProcessorInformationEx` detection engine.
  - Strictly prefers DXR 1.1 + Enhanced-Barriers-capable **discrete GPUs** over integrated UMA adapters (fixing Ryzen iGPU overwriting RTX/Arc dGPUs).
  - Classifies and auto-tunes NVIDIA (RTX 20/30/40/50), AMD (RDNA 1/2/3/3.5/4 + 680M/780M/8060S/890M/860M), Intel Arc (Alchemist/Battlemage/Lunar Lake/Core Ultra), and CPU topologies (hybrid P+E, asymmetric X3D, dual-CCD, 4C/6C).
  - Added NVIDIA-only **"Apply NVIDIA 2 GB Shader Heap Profile"** checkbox (`--nv-profile` CLI) in `TEQUILA-Setup.exe` and **"Set NVIDIA 2 GB Heap"** button in `GameSetup.exe` (`tequila.exe nv-profile --mb 2048` via UAC only when current heap `< 1024 MiB`).
- **Modern Translucent Obsidian-Glass HUD & 8 Even Screen Placements (`overlay.rs`, `overlay/panels.rs`, `overlay/painted.rs`, `run_menu.rs`, `settings/menu.rs`, `locales/en.json`):**
  - Upgraded F8 Full/Mini HUD, F9 Run Menu, F10 Settings Overlay, and top progress bar to rounded translucent obsidian-glass cards with hairline border and amber-gold accent stripe.
  - Expanded `panel_corner` to 8 even placements (`top-left`, `top-center`, `top-right`, `left-center`, `right-center`, `bottom-left`, `bottom-center`, `bottom-right`) and added live `panel_opacity` (`0%..100%`, default `75%`).
  - Restored multi-vendor `upscaler` (`dlss`, `fsr`, `off`), `frame_generation` (`off`, `2x`, `3x`, `4x`), and `frame_generator` (`dlss`, `fsr`, plus `xess` in `GameSetup.exe`).
- **Wave-Lane Guard for Shader Overrides (`shader_replace.rs`):**
  - Added `min-wave-lanes <N>` directive (`fd46520032208bed`, `f0c91b4d2578f5bf` require `64`) so wave64-only overrides skip cleanly on wave32 GPUs without incrementing `REFUSED`.
- **Automated Benchmarking & Isolated Golden Saves (`benchmark.exe`, `tools/package-release.ps1`, `installer/main.rs`):**
  - Isolated golden saves for scene targeted benchmark runs are bundled exclusively inside **`TEQUILA-v3.0.0-Setup.exe`** (strictly excluded from Git source and from **`TEQUILA-v3.0.0-portable-windows-x64.zip`**) and seeded into `runner\bench\golden\default\` on install.
  - `benchmark.exe` enforces lossless defaults (`RT=on`, `FG=off`, lossless Series X, `upscaler_sharpening=off`), auto-selects your golden snapshot unless `--golden`/`--fresh-boot` is passed, adds `--4k`, `--custom-settings`, `--fresh-boot`, `--profile`, `--compile-timeout <secs>`, and `--no-warmup`, and prints a 3-step golden-save creation & usage guide when none is found.
  - Added **cold shader/pipeline cache detection** with an automatic **one-time warmup pass** (excluded from `history.jsonl` and report packs) and a **two-phase watchdog** (`compile=3600s` pre-`r0s` + `active=240s` post-`r0s`), plus bumped `bench-golden-save.script` fallback to `r360.0s`.
  - `benchmark.exe`, `runner\bench\` templates, and bundled PresentMon 2.6.0 are included in both `TEQUILA-v3.0.0-Setup.exe` and `TEQUILA-v3.0.0-portable-windows-x64.zip`.
  - Added `README.md` multi-vendor matrix, 100% self-contained layout guarantee, `benchmark.exe` + manual golden-save creation & sharing-reports guide, and v3.0.0 settings table.

### Changed
- **100% Lossless Xbox Series X Presets (`presets/settings-*.ini`, `gamesetup/main.rs`):**
  - All `>= 8 GB` discrete and `>= 24 GB` UMA presets now share identical lossless Series X visuals (`rt_dynamic_shadows = on`, `global_illumination_quality = medium`, `texture_detail = full`, `upscaler_sharpening = off`, all `[untested]` shadow/volumetrics/mirror/BVH/grass keys `default`), differing only in `resolution` and `upscaler_mode`.
  - Removed the hidden shadow/grass/mirror downgrade mapping in `GameSetup.exe` and set `alias_share = off` on 8 GB presets to prevent RDNA 3.5 blue silhouette halos.
  - Only `settings-6gb-entry.ini` uses `console = series-s` and `texture_detail = 1 level down` (with zero unsafe `[untested]` downgrades).
- **Vendor-Neutral `options.ini` Defaults:** `fsr_version = default` (FSR 4 on RDNA 4, auto-pins `3.1.x` on pre-RDNA-4), `fsr_fg_version = default`, `panel_corner = top-left`, `panel_opacity = 75`, `xess_fg = off`, `amd_fast_fp = default`, `tlas_fast_build = off`, `gpu_pacer = off`.
- **Stripped Legacy F10 Modes:** Removed `UI Style: Modern` (`style = new`) and the `Untested` tab from F10, leaving a focused 2-tab (`Picture`, `Controls`) translucent overlay.
- **Cleaned Shader Overrides:** Removed 7 unshipped experimental `.hlsl` files + `ped_mesh_common.hlsli` + stale `.dxil`s (`97` clean shipped overrides, `usable=97 refused=0`).

### Fixed
- **100% Install-Folder Self-Containment (`dlss.rs`, `launcher/main.rs`, `benchmark/main.rs`):** Redirected NVIDIA NGX `data_path` from `%TEMP%` to `runner\cache\ngx\` and pinned `TEQUILA_XESS_PATH` to `runner\bin\xess\`.
- **1st-Run Fresh-Install Hardening (`pipeline/make.rs`):** Called `blobs::save_created()` and `collect_allocator()` immediately upon startup preload completion and hold release.
- **Top Progress Bar Placement (`overlay.rs`):** Fixed `Place::Top` vertical Y centering bug so progress banners render at top center.
- **Packager Path & Naming (`tools/package-release.ps1`):** Resolved `$RepoDir` dynamically from `$PSScriptRoot` and renamed portable archive to `TEQUILA-<Version>-portable-windows-x64.zip`.

### Benchmarks (Strix Halo, Radeon 8060S, 16 GB BIOS UMA `L1`, Lossless Series X, 1080p / 1440p / 4K)
- **1080p Quality (Run #127):** `51.75 fps` PresentMon (`1% low 26.59`, `p99 24.29 ms`, `GPU busy 17.69 ms`, `8.21 GB L1`, `8.51 GB RAM`, `100% HW Indep Flip`).
- **1440p Quality (Run #126):** `43.59 fps` PresentMon (`1% low 15.13`, `p99 26.46 ms`, `GPU busy 21.69 ms`, `8.58 GB L1`, `8.64 GB RAM`, `100% HW Indep Flip`).
- **4K Quality (Run #128):** `28.84 fps` PresentMon (`1% low 16.73`, `p99 39.23 ms`, `GPU busy 33.17 ms`, `10.26 GB L1`, `9.21 GB RAM`, `100% HW Indep Flip`).
- *(Earlier profiled Runs #123–#125: `50.62` / `43.31` / `28.48 fps`.)*

## [v2.13.1 - TEQUILA] - 2026-12-17

### Fixed
- **Startup crash after controller detection (`gameinput.rs`):** the virtual input device ID copied the 7-byte name `tequila` into a 4-byte slice, panicking inside a non-unwinding callback and aborting the process. The slice is now 7 bytes.

## [v2.13.0 — TEQUILA] – 2026-12-14

### Added, Changed & Fixed
- **Strict Per-Preset VRAM & RAM Budget Enforcement (`6 GB` Minimum Entry Tier -> `16+ GB` + `UMA Auto`, `cardmem.rs`, `hostmem.rs`, `shadow.rs`, `ownedslab.rs`, `sparse.rs`, `pipeline.rs`, `pipeline/created.rs`, `wcdemand.rs`, `apps/tequila/src/run.rs`):**
  - Retired the `4 GB VRAM / 8 GB RAM` preset — hardware ray tracing (`512 MB` positions pool + BLAS/TLAS), sparse world geometry tiles, render targets, and DX12 Ultimate descriptor/driver heaps require `~3.6+ GB` non-spillable VRAM above a physical 4 GB card's `~3.35 GB` Windows DXGI budget — establishing **`6 GB VRAM / 12 GB RAM`** as the clean, crash-free minimum preset.
  - Every fixed hardware preset (`6 GB VRAM / 12 GB RAM`, `8 GB VRAM / 16 GB RAM` Balanced & Quality, `12 GB VRAM / 16 GB RAM`, `16 GB VRAM / 32 GB RAM`, and `16+ GB 4K`) now writes and enforces its own explicit `card_budget`, `ram_budget`, `stream_budget`, `kept_mips_mb`, `alias_share`, `drawn_cap`, `purge_dxil`, and `uma_mode = off` on **both UMA and Discrete GPUs** instead of falling back to the host's physical memory defaults.
  - Enabled `alias_share = on` (`poolheap` shared render-target heap, saving `~1.15 GB` VRAM) on `6 GB` and `8 GB` presets while keeping `alias_share = off` on `12 GB+` & `32 GB+ UMA Auto` presets, added `CUSTOM WRITE_BACK L0` (`Place::Pc`) overflow placement for `ownedslab`, `owned_title_buffer`, and `bufobj` copies on constrained budgets, trimmed cold one-time startup compiler pages via `K32EmptyWorkingSet` when `ram_budget` is active, and preserved the full `32,000`-entry `drawn-pipelines.txt` history on disk when running lower `drawn_cap` presets.
  - Wired `pager::set_paused_probe` (`mousehook::is_paused_or_frontend`) so `PAUSE_LOAN` (`+384 MiB` temporary streaming headroom during world load, pause menus, and map views) is active across both KB+M and gamepad sessions, enforced a `1,800 MiB` minimum `stream_budget` floor (with `>= 64 MiB` mid-category protection), and kept preset `.ini` files strictly on verified safe keys.
- **Dedicated `UMA Auto Mode (BIOS Auto / 512 MB+)` & ASUS ROG Ally (Ryzen Z1 Extreme) Support (`.cargo/config.toml`, `launcher/main.rs`, `cardmem.rs`, `sparse.rs`, `pipeline.rs`, `created.rs`, `pager.rs`, `mips.rs`, `presets/settings-uma-auto.ini`):**
  - New `uma_mode = on` (`TEQUILA_UMA_MODE=1`) preset designed for unified-memory systems even when BIOS / Armoury Crate GPU memory is left on `Auto` or `512 MB`: automatically detects total unified memory (`dedicated + os_total`), unlocking up to `15.0 GiB` unified GPU budget, full `6,236 MB` Series X streaming, `1,536–2,048 MB` `kept_mips`, hot-in-RAM `.dxil` bytecodes, `32,000` `DRAWN_CAP`, and whole-buffer geometry committing on `32+ GB` UMA systems (Strix Halo), `10.5 GiB` + Series X on `24 GB` UMA (ROG Ally X), and `6.5 GiB` + automatic Xbox Series S + `alias_share = on` on `16 GB` UMA handhelds (ROG Ally Z1 Extreme).
  - Switched base crate & tool codegen from Zen 5-only `target-cpu=znver5` to portable `target-cpu=x86-64-v3` while retaining runtime `is_x86_feature_detected!("avx512f")` dispatch in `shadow.rs`, ensuring native Zen 4 (ROG Ally Z1 Extreme), Zen 3/4/5 desktop, and Strix Halo compatibility with zero performance loss.
- **Accurate F9 Overlay Budget & UMA `L0` Accounting (`overlay/perf.rs`, `overlay/painted.rs`, `gamesetup/main.rs`, `installer/main.rs`, `launcher/main.rs`):**
  - Updated F9 (`VRAM` / `UMA GPU` & `RAM` rows) to display the active `--card-budget` and `ram_budget` ceilings (`used / target / budget`), separated whole-system `OS RAM` from game `RAM`, eliminated Windows UMA `Place::Pc` (`L0` staging/`WB L0`) double-counting between `RAM` and `VRAM` on fixed-tier presets, deduplicated repeat INI keys on save, and added a dedicated `VRAM / UMA Limit` selector to `GameSetup.exe`.

## [v2.12.1 — TEQUILA] – 2026-12-14

### Added, Changed & Fixed
- **Cross-Hardware Auto-Scaling Across `4 GB`, `6 GB`, `8 GB`, `12 GB`, and `16+ GB` UMA & Discrete GPUs (Zero Shader-Cache Invalidation):**
  - **Dynamic GPU Memory & Console Profile Scaling (`pager.rs`, `mips.rs`, `cardmem.rs`, `launcher/main.rs`):** Automatically scales `stream_budget` (`~1.15–1.4 GB` on `4 GB`, `~1.75–2.2 GB` on `6 GB`, `~2.45–4.1 GB` on `8 GB` / `24 GB` UMA, `5,000 MB` on `12 GB` / `8 GB`-`L1` 32 GB UMA, and full `6,236 MB` Series X pool on `16+ GB` GPUs & `16 GB`-`L1` Strix Halo), scales `kept_mips_mb` (`128 MB` -> `2,048 MB`), handles BIOS `Auto` (`512 MB`–`1 GB`) UMA laptops in `uma_budget_cap`, and automatically switches `console = default` to Xbox Series S on `<= 6 GB` GPUs / `<= 16 GB` UMA laptops.
  - **OS-RAM-Aware `.dxil` Purge, Drawn-PSO Caps & CPU Worker Scaling (`pipeline.rs`, `pipeline/created.rs`, `pipeline/make.rs`, `host.rs`):** Checks both dedicated VRAM and Windows OS physical/available RAM (`GlobalMemoryStatusEx`) before retaining `.dxil` bytecodes in RAM, scales `drawn-pipelines.txt` retention (`6,000` / `12,000` / `32,000` PSOs) by host memory tier, and scales post-hold compile workers (`1 + 1` on `<= 6C`, `1 + 2` on `8C`, `1 + 4` on `12C+`) by CPU logical thread count.
  - **7 Hardware-Tiered Presets (`presets/settings-*.ini`, `presets/options.ini`):** Added `settings-4gb-low.ini` (`720p` FSR Performance, Series S, `-2` mip levels — verified `40.7–49.8 fps` steady native, `6.54–6.90 GB` `dxgi L1`) and `settings-6gb-entry.ini` (`1080p` FSR Performance, Series S, `-1` mip level), restored lighter performance-tuned shadow/grass/mirror settings on `1080p Balanced` and `1440p Performance`, and kept full Series X shadow/grass fidelity on `1080p Quality` and `1440p Quality`.
- **New Native Pre-Launch Configurator (`GameSetup.exe`, `gamesetup/main.rs`):**
  - Zero-dependency Win32 GUI installed alongside `launch.exe` (and registered under Windows *Installed Apps -> Modify*), featuring live D3D12 `D3D12_FEATURE_ARCHITECTURE1` UMA/Discrete tier detection, one-click `4 GB`–`16+ GB` preset switching, and pre-launch customization of resolution, upscaler, FSR mode/version, frame generation, FPS cap, motion blur, input mode, console profile, texture detail, stream budget, kept mip cache, shadows, GI, shader startup hold, and game folder path.
- **Safe Surgical Uninstaller (`uninstall.exe`, `uninstaller/main.rs`) & Zero-`.pdb` Single-File Packaging (`installer/main.rs`, `tools/package-release.ps1`):**
  - Installed into `<InstallDir>\uninstall.exe` (and Windows *Installed Apps -> Uninstall*): removes only TEQUILA runtime files, presets, and shortcuts (with an option to preserve `runner\data` saves and `runner\cache` warm shaders) while strictly protecting `game\` and any non-TEQUILA files inside `<InstallDir>`.
  - Eliminated all `.pdb` files across standalone tools (`-C link-arg=/DEBUG:NONE`) and release packaging.
- **Clean Window Title (`lifecycle.rs`, `lib.rs`, `host.rs`):**
  - Replaced the title's internal `"America Launcher"` placeholder caption (and per-second `"| tequila ... fps"` overwrite) in `CreateWindowExW`, `CreateWindowExA`, and `WM_SETTEXT` with clean **`TEQUILA v2.12.1`** project+version branding (`TEQUILA_CAPTION_FPS=1` opt-in for caption FPS).

## [v2.12.0 — TEQUILA] – 2026-12-13

### Changed, Fixed & Benchmarked
- **16 GB OS RAM + 16 GB `L1` VRAM Smoothness & Stutter-Elimination Engine (Zero Shader-Cache Invalidation, `8.76 s` Warm Boot across `102,630` PSOs):**
  - **Pre-Built & Permanently Retained All `lasting` Character-Bake PSOs (`pipeline/make.rs`):** Extended startup `Pending::make` and `Pending::first_lane` to keep all one-shot `lasting` graphics PSOs (`BAKE_PIXEL_SHADERS` NPC skin & clothing decoration bakes) resident from boot alongside compute PSOs — preventing crowd spawns from bypassing `pipeline_wait = 4` (`wait_budgeted`) onto synchronous render-thread `wait_for` / `make_here` rebuilds (`300–593 ms` stalls).
  - **Hot-in-RAM Translated `.dxil` Bytecode on `>= 12 GiB` Dedicated-`L1` Setups (`pipeline.rs`):** Updated `purge_startup_shader_bytes()` (`TEQUILA_PURGE_DXIL` override) to evict only dead console `.cdxil` containers while keeping all ~19,073 translated `.dxil` bytecodes hot in RAM on 16 GB BIOS UMA `L1` / `>= 12 GiB` GPUs (and caching any reloaded `.dxil` in `Shader::dxil`), allowing cold open-world graphics PSOs to instantiate from RAM + `.blob` in `~1 ms` with zero shader disk I/O.
  - **Map-Wide Drawn-PSO Retention & 12C/24T Worker Scaling (`pipeline/created.rs`, `pipeline/make.rs`):** Raised `DRAWN_CAP` `12,000 -> 32,000` PSOs and `DRAWN_AGE` `128 -> 512` sessions so every visited district stays pre-built at boot indefinitely, and scaled post-hold workers to `1` foreground + `4` background (`5` active workers on Zen 5).
  - **Full `6,236 MB` Series X Streaming Budget & `2,048 MB` `L1` VRAM Mip Cache (`mips.rs`, `launcher/main.rs`, `presets/options.ini`):** Removed the legacy 8 GB-carveout `stream_budget = 5000` clip (`stream_budget = default` = `6,236 MB` native Series X pool) and scaled `kept_mips` automatically to **`2,048 MB`** on `>= 14 GiB` dedicated-`L1` UMA carveouts (`512 MB` on `<= 8 GiB` carveouts, auto-trimmed smoothly by `cardmem` if 4K fills `L1`), eliminating thousands of repeat DirectStorage decodes, CPU mip detiles, and texture uploads with zero OS RAM cost.
- **Restored Series X Native Visual Fidelity & Verified 2h 41m Endurance Benchmark (`1,909` 5-sec Windows up to `14,188` Draws/Frame):**
  - Restored Xbox Series X native `directional_shadow_quality = default` (`high`), `local_shadow_quality = default` (`high`), `grass_lod = default` (`1.0`), `shadow_grass_shadows = default` (`medium`), `shadow_particle_shadows = default` (`on`), and `mirror_quality = medium` across `1080p` and `1440p` presets (`settings-4k-quality.ini` kept strictly locked to 4K lossless Series X rules).
  - **2h 26m Native 1440p FSR 3.1.6 Quality Endurance (`1712x960 -> 2560x1440`, FG Off, `1,728` windows):** **`84.1%`** of 5-second windows `< 45 ms` longest frame; **`35.71 fps`** (`44.9` pk, **`28.10 ms` med**, **`32.20 ms` p99**, **`1.00 / 3.50 ms` jitter** — `-14%` tighter p95 jitter than `v2.11.3` despite higher shadow/grass/mirror settings) @ `3k–5.5k` draws (`n=317`); **`32.53 fps`** (`36.8` pk, `30.70 ms` med, `34.80 ms` p99, `1.20 / 4.20 ms` jitter) @ `5.5k–7.5k` (`n=322`); **`29.64 fps` avg / `29.90` med** (`34.1` pk, `33.00 ms` med, **`39.10 ms` p99**) @ `7.5k–10k` (`n=243`); **`27.22 fps` avg / `28.00` med** (`30.7` pk, `35.50 ms` med, `40.80 ms` p99, `0.31 ms/1k` CPU prep) @ `10k–14,188` ultra-dense draws (`n=86`); **`57.0–57.5 fps` (`65.2` pk, `0` late/dropped) with `2x FG`** (`n=172`); active-world Process RAM settled to **`5.53 GB` median** (`5,659 MB`, `4.07 GB` end) and **`12.13 GB` median `dxgi L1`** holding **`1,993 MB` `kept_mips`** (`L0 = 0 MB`, `0` crashes).
- **Advisor & Log Polish (`advisor.rs`, `settings.rs`, `hooks.rs`):**
  - Silenced false desktop XMP/EXPO RAM warnings on soldered LPDDR5X-8000 straps (`form_factor == 0x0D`, LPDDR types, or `>= 7200 MT/s`).

## [v2.11.3 — TEQUILA] – 2026-12-11

### Fixed & Optimized
- **Eliminated `+2.2 GB` Startup Process RAM Bloat (`10.2 GB -> ~7.8 GB` from World Entry, Zero Shader-Cache Invalidation):**
  - **Evictable Startup `.dxil` & `.cdxil` Shader Buffers (`pipeline.rs`, `pipeline/created.rs`, `pipeline/host.rs`):** Recorded exact `(offset, len)` spans in `created-shaders.bin` for all listed shaders and moved `HostShader::dxil` into an on-demand evictable `Translated::dxil` slot. Once startup pipeline preload finishes (`wait_until_all_made` / `drawn` drain), `purge_startup_shader_bytes()` frees all ~38,000 resident `.dxil` + `.cdxil` byte buffers (`~1.55 GB` of CPU RAM, including non-quad pixel containers previously pinned forever) while seamlessly reloading from `created-shaders.bin` + `shader_cache` in `<0.1 ms` if a cold PSO is built mid-drive.
  - **Zero-COM Root-Signature Warming Skip (`pipeline/host.rs`, `pipeline/blobs.rs`):** Split `serialize_root_signature` from `create_root_signature` and checked `blobs::warming_pass_over` before `ID3D12Device::CreateRootSignature`, skipping **~100,000 wasted D3D12 root-signature COM allocations** in `amdxc64.dll` on every warm boot.
  - **Post-Hold Worker Scaling & `mimalloc` Arena Decommit (`pipeline/make.rs`, `apps/tequila/src/run.rs`):** Extended post-hold worker scaling (`16 -> 3` workers: 1 foreground + 2 background) to `pipeline_hold = all` as well as `drawn`, invoking `mi_collect(true)` as the 13 surplus startup threads retire — returning `~500–600 MB` of per-thread `mimalloc` segments back to Windows OS RAM (preventing 16 GB OS RAM pagefile swaps on 16 GB BIOS UMA carveouts) and eliminating 16-thread `amdxc64.dll` compiler-lock dogpiles during cold PSO bursts in play.
- **Preset & Standalone Benchmark Harness Hardening (`ffx.rs`, `fsr.rs`, `mips.rs`, `installer/main.rs`, `presets/settings-*.ini`):**
  - Reset `reflection_quality` from `medium` back to `default` (matching Xbox Series X's native `low` reflection tier) and explicitly pinned `antilag2 = off` across all presets (`4K Quality`, `1440p Quality`, `1440p Performance`, `1080p Quality`, `1080p Balanced`).
  - Added standalone `tequila.exe` fallbacks for external benchmark harnesses that invoke `tequila.exe` without `launch.exe`: automatic `<exe_dir>\fsr` FidelityFX loader discovery when `TEQUILA_FSR_PATH` is unset, automatic FSR `3.1` selection on pre-RDNA-4 AMD GPUs (`Rdna1`–`Rdna35` and AMD UMA APUs) so Adrenalin 26.11+ never falls into FSR 4's slow FP8 software fallback, and a `512 MiB` default `kept_mips` cap on UMA APUs when `TEQUILA_KEPT_MIPS_MB` is unset.

## [v2.11.2 — TEQUILA] – 2026-12-11

### Changed & Fixed
- **Restored Full F9 Telemetry & Applied-Settings Footer on Zero-Spike Background Worker (`overlay/perf.rs`):**
  - Restored the hardware summary (`CPU`, `RAM %`, `GPU`), `version: TEQUILA v2.11.2`, `session` timer, and crucial applied-settings footer (`RT`, `upscaler`, `mode`, `resolution`, `frame gen`, `ANTI-LAG 2`, `pipelines`) on the first F9 press (`Off -> Full -> Mini -> Off`), while keeping all OS/DXGI memory queries, `frame_lows_into`, and bitmap rasterization off the Present thread at 2 Hz (`500 ms`).
- **Clean AMD-Only F10 Settings Menu (`menu.rs`, `look.rs`, `tequila-game/src/settings.rs`, `locales/en.json`):**
  - Restored plain **`Settings`** heading (no brand name clutter in the Settings title).
  - Stripped all NVIDIA-specific options and choices permanently (`NVIDIA Reflex`, `NVAPI CVV`, `NVIDIA Shader Heap`, `Streamline`, `Multi-Frame Gen`, `DLSS`, `DittoSR`, `MVFG`, `3x–6x` FG) and trimmed F10's Picture tab down to the 12 core AMD settings you actually change (fits cleanly on one screen with zero scrolling) alongside the `Controls` tab for live mouse/right-stick rebinding.

## [v2.11.1 — TEQUILA] – 2026-12-11

### Changed & Optimized
- **Zero-Spike F9 Performance Overlay (`overlay/perf.rs`, `overlay/painted.rs`, `overlay/painted/{canvas.rs, small.rs}`, `overlay.rs`):**
  - Offloaded **both** Small (Mini) and Medium F9 telemetry sampling (`frame_lows_into` with reused scratch buffer, `GetProcessMemoryInfo`, DXGI `QueryVideoMemoryInfo`, `hostmem::now()`) and bitmap rasterization completely off the Present thread onto dedicated background worker threads at a crisp **500 ms (2 Hz)** cadence, eliminating per-refresh Present spikes and pixel `.clone()` allocations (`Arc<Picture>`).
  - Pre-baked the 5-pass text drop-shadow halo into the GDI glyph cache (blits in 1 fast integer pass instead of 6 nested float loops), shrunk the GDI scratch DIB `10x` (`4096x512` `8 MB` -> `1024x192` `768 KB`), tightened the Small bar canvas (`1400 -> 900` ref width), fused `shade + straight` into a single integer pass, and halved idle F9 polling syscalls (`50 -> 100 ms`).
  - Tailored F9 telemetry for **TEQUILA (AMD Strix Halo UMA)**: added `TEQUILA` badge & compact `L1 x.xG` readout to the Mini bar, `TEQUILA v2.11.1` header + `RAM` + `UMA L1` labels to the Medium panel, and a selectable **`Tequila`** dark carbon/amber-gold panel theme.
- **Ultra-Fast TEQUILA F10 Settings Menu (`settings/look.rs`, `overlay.rs`, `locales/en.json`):**
  - Eliminated the throwaway `320x180` double-paint on every keypress (`OnceLock` GDI probe), capped internal F10 painting to aspect-preserving `1920x1080` (**4x fewer pixels, 4x less RAM/upload bandwidth on 4K: `8.3 MB` vs `33.2 MB`**) with hardware-speed GPU bilinear upscaling in `overlay::blend`, and reused a persistent GDI `Canvas` + precomputed integer background gradient buffer across keypresses (freed immediately on F10 close via `release_cache()`).
  - Applied the **TEQUILA Obsidian & Amber-Gold** theme (`TEQUILA SETTINGS`, `Default (TEQUILA)`), moved `antilag2` into `Frames -> Latency`, and automatically hid NVIDIA-only options (`*heap`, `nvapi_cvv`, `+fg_backend`, `+mfg_unlocker`, `reflex`) on AMD GPUs.

## [v2.11.0 — TEQUILA] – 2026-12-11

### Added
- **Modern Mouse & Keyboard + Live F10 Controls Stack (Zero Shader-Cache Invalidation):**
  - **Configurable Right-Stick Keyboard & Mouse-Button Bindings (`runner\controls.ini` + live `F10 -> Controls`):** Bind `right_stick_up/down/left/right` (default `I/K/J/L`), mouse buttons (`Mouse1`–`Mouse5`) on any action, and two-stick puzzle/hotwiring drag (`left_stick_drag = MOUSE4`, `right_stick_drag = R, MOUSE5`) — all editable live in F10 without restarting.
  - **World-Map Mouse & Native Vehicle/Flight Handling:** Direct mouse cursor, drag panning, and scroll-wheel zoom on the world map; live keyboard driving toggle (`W/S` gas/brake, `A/D` steer, `Space` handbrake, `Shift/Ctrl` lean), free vehicle camera (`TEQUILA_VEHICLE_AUTO_CENTER=0`), classic PC pilot-seat flight keys, and hitch-proof tap delivery.
  - **Live Auto-Switching Button Prompts (`TEQUILA_CONTROLS=auto`, `TEQUILA_PROMPTS=auto`):** Prompts automatically switch live between PC keycaps (matching your custom `controls.ini` keys), PlayStation DualSense/DS4 symbols, and Xbox icons based on the last device used.
  - **Upgraded F9 Painted Overlay & F10 Menu:** Added `menu_choices` persistence for F10 layer settings and kept `TEQUILA <version>` + `TEQUILA Settings` branding intact across overlay and menu.

## [v2.10.1 — TEQUILA] – 2026-12-11

### Added
- **TEQUILA Brand & Native Installer (`TEQUILA-Setup.exe`):**
  - Zero-dependency native Windows x64 GUI wizard (`installer/main.rs`) with live DXGI GPU / `L1`/`L0` VRAM / Strix Halo UMA detection, automatic preset recommendation (`4K Quality`, `1440p Quality`, `1440p Performance`, `1080p Balanced`, or `Keep Existing`), zero-copy game-folder linking (`runner\game_dir.txt`), upgrade-safe save/cache preservation (`settings.ini.bak` backup), native COM `IShellLinkW` Desktop & Start Menu shortcuts, and unattended CLI mode (`--probe`, `--install-dir`, `--game-dir`, `--preset`).
  - Clean release ZIP packager (`tools/package-release.ps1`) with automated safety guards ensuring zero game files, saves, logs, or local caches enter distributable archives.
  - User-facing **TEQUILA** branding across F9 performance overlay (`TEQUILA v2.10.1`), F10 settings menu (`TEQUILA Settings`), window caption, CLI metadata, and native launcher (`launch.exe` with `runner\game_dir.txt` + `TEQUILA_GAME_DIR` lookup).
- **GPU-Completion Present Pacing (`TEQUILA_OPT_PACE_PRESENT=1` in `host.rs` & `perf_flags.rs`):** After submitting 100% of Frame `N`'s scene command lists and back-buffer copy (`Host::execute_own`), waits on `LINE_LANDED` for Frame `N-1`'s present flight (`older_flown`) to land before calling `swap_chain.Present` — cutting `3k–5.5k` median jitter `-51%` (`4.79 -> 2.34 ms`) and tightening p99 `-6` to `-9 ms` across driving buckets with zero GPU starvation.

### Fixed
- **Blocking `FLIP` Even-Pacing (`frame.rs`):** Extended `even_pacing` (enabled by default with `TEQUILA_OPT_PACE_PRESENT`, per-event-kind `LAST_BEGIN` anchors) to pace the title's blocking pre-Present `FLIP` wait (`kind == 2`) in addition to `ORIGIN`.

## [v2.10.0] – 2026-12-11

### Added
- **Persistent Multi-District Warm PSO Retention (`created.rs`):** Raised `DRAWN_CAP` `6,000 -> 12,000` (`TEQUILA_DRAWN_CAP`) and `DRAWN_AGE` `10 -> 128` sessions (`TEQUILA_DRAWN_AGE`), keeping visited city districts' graphics PSOs warm across sessions (`-78%` dense-city CPU `preparing`, `-49 ms` p99 @ `10k+` draws).
- **Two Every-Frame 4K RDNA 3.5 SM 6.6 HLSL Overrides (`keep-translation-views`, `refused = 0`):**
  - `fd46520032208bed.compute.hlsl` (`[WaveSize(64)]`): hoists redundant `TextureLoad`s, 72 vignette corner-matrix ops, and `raw_exp.Load` out of the `64x` (`8x8`) inner loop into scalar SGPRs.
  - `7c649c422f6208e4.pixel.hlsl` (`KILL_ENABLE = 0`): drops `t253` root SRV (`1 -> 0`), scalarizes 243 uniform values via `WaveReadLaneFirst`, cuts heap handles (`32 -> 27`) and raw buffer loads (`88 -> 78`).

## [v2.9.0 – v2.9.1] – 2026-12-11

### Added & Fixed
- **RT Dynamic-BLAS Fast-Build & Barrier Coalescing (`TEQUILA_OPT_RT_FAST_DYNAMIC_BLAS=1` in `rt.rs`):** Upgrades dynamic non-compacted BLASes to `PREFER_FAST_BUILD` and coalesces pre-TLAS/transition barriers (`0.58–1.05 ms` RT builds).
- **RDNA 3.5 RB+ Zero-Alpha Skip on `456f02b52910aabc` & Wave32 Restore on `34fb51b8a0312e82`:** Switched `456f02b5` early-outs from `discard;` (`KILL_ENABLE = 1`, `+0.35 ms`) to `return float4(0,0,0,0);` (`KILL_ENABLE = 0` + RB+ zero-alpha hardware skip) and restored native Wave32 occupancy on `34fb51b8`. Achieved `28.16 fps` avg (`30.3–32.2 fps` peak) native 4K Quality and `7.55 GB` settled process RAM.

## [v2.5.0 – v2.8.0] – 2026-12-11

### Added
- **Whole-Game Post-Dominator Entry Hoist + Wave-Uniform Loop-Preheader LICM (`opt.rs`):** Eliminated speculative load/handle overhoisting behind early-out branches across all 19,068 shaders while vectorizing loop-preheader loads (`dwordx4`).
- **Graphics Submission Coalescing (`TEQUILA_OPT_COALESCE_PARTS=1`):** Merged consecutive already-met cut submission parts and skipped redundant single-queue write-mark splits (`no wait put on the queue` `-38%` to `-68%`).
- **Upstream `tequila` `amd-v1.3.1` + `main` Shader & GPU Port:** Dynamic meshlet culling (`SetMeshOutputCounts` + `if (out_v == 0) return;`), 2-bit `t252` shift packing, AMD user-SGPR root signatures, 65 upgraded RT shaders (`RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` + `float16_t` + `Load4`), whole-VRAM streamed geometry on `>= 14 GiB` `L1`, and `TEQUILA_OPT_TWIN_SKIP_UNASKED=1`.

## [v2.0.0 – v2.4.2] – 2026-12-10 to 2026-12-11

### Added
- **Direct Strix Halo UMA Memory Architecture:** Lock-free parallel `GPU_UPLOAD` fed graphics heap, `CUSTOM WRITE_BACK L0` + `WriteWatch` + Zen 5 AVX-512 diff-copy for `bufobj` & `taken` rings (`0.0` copy-queue transfers, `-92%` copy-queue GPU stall), `Kind::CardTiles` (`8 MiB`) segregation, `256 KiB` `copyheaps` packing across both 8 GB and 16 GB BIOS UMA carveouts, early `wcheap` decommit (`274 MB`), and whole-game `TEQUILA_AMD_FAST_LOWER=1` RDNA fast shader lowering.

---


## [2026.12.06-amd-4.3-test1] – 2026-12-06 (pre-release)

Test build for AMD Radeon RX 6000 (RDNA 2), on top of 2026.12.05-amd-4.2. Shader recompile: yes.

### Fixed
- RX 6000: the AMD crash fix (`heap_first_lane`) only in pixel shaders; in compute shaders the first
  thread's texture index went to every thread (crashes with damage effects and in cutscenes, #13;
  probably the green water and lights) (5d7f95f).
- RX 6000: compute 3e28ebd6128bd351 (first-cutscene crash) has its heap indices marked non-uniform,
  on by default on RX 6000; `TEQUILA_HEAP_NONUNIFORM` / `heap_nonuniform` to change the list (39da78c).
- A second descriptor heap keeps its table until the GPU has run the list (22dd01b).
  
- Unfilled indirect draw and mesh records run empty; direct mesh dispatches are capped (e670613).
  
- Cutscene sequence: no hang after camera transition (a128ae1).
- Pipeline wait no longer drops one-time colour-table and skin draws (fea84bb).
  
- The device-removed data is logged before a crash stops the game (464871e).

### Added
- First-person view: F7 or the F10 menu (1337ebc).
- Frame generation without the HUD in the generated frames (d2a20de); off by default in the package (`fg_hudless`) after a crash report.
  
- `TEQUILA_DSP_GAIN` and `TEQUILA_DSP_CONVOLVE=0` against crackling sound (e49298a).
- Package: launcher options Pipeline wait, CPU cores, Shader compile threads; `options.ini` keys
  `pipeline_wait`, `cpu_cores`, `compile_threads`, `heap_nonuniform`, `fg_hudless`, `leave_out`.

## [2026.12.05-amd-4.2] – 2026-12-05

Back to the base that worked: **2026.12.05-amd-3 with the RX 6000 fix of test build 3**. amd-4 and
amd-4.1 (upstream v1.1.0 merged) left characters drawn as their hair alone for some players and are
withdrawn; their changes come back one at a time once that is found.


### Fixed
- **AMD Radeon RX 6000 (RDNA 2) crash** ("device removed", exit -2005270523) a few seconds after
  entering the world: descriptor heap indices are read as one value for the wave before their handle
  is made (`heap_first_lane`, `TEQUILA_HEAP_FIRST_LANE`). On by default on RX 6000 (AMD cards without
  byte offset views); `on` in `options.ini` (or the launcher) also on other AMD cards, which helped an
  RX 9000 that crashed in an indoor scene. Found and measured on an RX 6750 XT by a tester.

### Added
- **Launcher** (`launcher.cmd`): a window to pick the console, frame rate, the AMD crash fix, mouse and
  keyboard, shader wave width, FSR frame generation version and GPU crash data, then start the game;
  it can also zip the logs for a bug report. Everything is kept in `options.ini`.
- `logs\system.log` at each start: graphics card and driver, CPU, RAM, Windows (no user names).
  the RX 6000 crash.

## [2026.12.05-amd-3] – 2026-12-05

Same `tequila.exe` as 2026.12.05-amd-2; the package changes.

### Added
- **`gpu_debug = on`** in `options.ini` (`TEQUILA_D3D12_DRED=1`): for each list of commands the runtime
  keeps how far the card came and the shader programs it ran, so a crash ("device removed",
  "device hung") names them in `logs\play.log` instead of "no breadcrumbs". Costs some speed;
  turn it on only to send a log of a crash. Off by default.

## [2026.12.05-amd-2] – 2026-12-05



### Added
  the mouse turns the camera 1:1 instead of emulating the right stick; mouse buttons follow the seat
  (on foot, driving, flying). Click into the window to capture the mouse, **F6** lets it go and takes it
  back, **[** and **]** change the sensitivity. Off by default; when on, the built-in mouse and keyboard
- **Borderless fullscreen** in the F10 menu (on/off, takes effect at once, `TEQUILA_BORDERLESS`).
  Alt+Enter still switches.
- **FSR frame generation version** can be pinned: `fsr_fg_version = 3.1 | 4.0` in `options.ini`
  (`TEQUILA_FSR_FG_VERSION`). A pin the runtime refuses falls back to its own pick.
- **`TEQUILA_FSR_VERSION=3`** pins the FSR upscaler to 3.1.6.
- The pipeline progress panel says that you can continue once the pipelines are compiled.

### Changed
- **English is the default language.** The OS language only when asked for (`TEQUILA_LANGUAGE=auto`);
  any language can still be picked in F10.
- Included water surface mosaic fix, letterbox/pillarbox on
  16:10, 21:9 and 32:9 monitors, faster pipeline prewarm, indexed DirectStorage checks, phone call
  audio, custom resolution fix, 7 UI languages, smoother built-in mouse look, stable shader cache keys
  across line endings.

### Fixed (AMD Radeon)
- **Faces and water:** compute programs that a card with 64-lane waves refused to translate (they were
  dropped, 14 dispatches per frame) are now tried without their early-outs and skips, and, if still
  refused, translated with the forms for 32-lane waves that are tested on NVIDIA. Every program that
  translated before stays as it was.
- Four replacement shaders made for 32-lane waves declare `WaveSize(32)`, so an AMD card runs them as
  NVIDIA does.
- **BVH builder atomic UAV fences** on AMD (`TEQUILA_BVH_FENCES=0|1` overrides).

### Notes
- Use the **complete ZIP**: `bin\tequila.exe` belongs to the `bin\shader-replace` of the same package.
- The first start translates every shader once (20 to 30 minutes).
- Known: with frame generation on as a Series X, the HUD wobbles (it goes through the interpolation);
  as a Series S it does not.
- Tested on an AMD Radeon RX 7800 XT (RDNA 3) with ray tracing on.

## [2026.12.05-amd-fix] – 2026-12-05



### Fixed (AMD Radeon)
- **Black picture:** the descriptor heap is 1,000,000 views on every card, as on NVIDIA. On AMD it was
  2,097,152, while the replacement shaders have the slots of a 1,000,000-view heap built in (the null
  slots 606,782 and 999,999 and the heap view at 606,783): lighting and ray-traced shadows read other
  views and the picture came out black. `TEQUILA_VIEW_HEAP=uncapped` keeps the larger heap.

### Added
- `TEQUILA_HOST_MAX_WAVE` (32 or 64): the wave width the shader translator assumes; the card's widest by
  default.

### Notes
- The first start translates every shader once.
- Tested on an AMD Radeon RX 7800 XT (RDNA 3) with ray tracing on.
