# Changelog

TEQUILA (**AMD Strix Halo & RDNA 3.5 Direct-UMA Runtime**) release history, built on top of `iceboerg00/larp-amd` (`amd-4.6.1`) and `larpcity/larp` (`amd-v1.3.1`).
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [v2.11.3 — TEQUILA] – 2026-12-11

### Fixed & Optimized
- **Eliminated `+2.2 GB` Startup Process RAM Bloat (`10.2 GB -> ~7.8 GB` from World Entry, Zero Shader-Cache Invalidation):**
  - **Evictable Startup `.dxil` & `.cdxil` Shader Buffers (`pipeline.rs`, `pipeline/created.rs`, `pipeline/host.rs`):** Recorded exact `(offset, len)` spans in `created-shaders.bin` for all listed shaders and moved `HostShader::dxil` into an on-demand evictable `Translated::dxil` slot. Once startup pipeline preload finishes (`wait_until_all_made` / `drawn` drain), `purge_startup_shader_bytes()` frees all ~38,000 resident `.dxil` + `.cdxil` byte buffers (`~1.55 GB` of CPU RAM, including non-quad pixel containers previously pinned forever) while seamlessly reloading from `created-shaders.bin` + `shader_cache` in `<0.1 ms` if a cold PSO is built mid-drive.
  - **Zero-COM Root-Signature Warming Skip (`pipeline/host.rs`, `pipeline/blobs.rs`):** Split `serialize_root_signature` from `create_root_signature` and checked `blobs::warming_pass_over` before `ID3D12Device::CreateRootSignature`, skipping **~100,000 wasted D3D12 root-signature COM allocations** in `amdxc64.dll` on every warm boot.
  - **Post-Hold Worker Scaling & `mimalloc` Arena Decommit (`pipeline/make.rs`, `apps/larp/src/run.rs`):** Extended post-hold worker scaling (`16 -> 3` workers: 1 foreground + 2 background) to `pipeline_hold = all` as well as `drawn`, invoking `mi_collect(true)` as the 13 surplus startup threads retire — returning `~500–600 MB` of per-thread `mimalloc` segments back to Windows OS RAM (preventing 16 GB OS RAM pagefile swaps on 16 GB BIOS UMA carveouts) and eliminating 16-thread `amdxc64.dll` compiler-lock dogpiles during cold PSO bursts in play.
- **Preset & Standalone PortWatch Harness Hardening (`ffx.rs`, `fsr.rs`, `mips.rs`, `installer/main.rs`, `presets/settings-*.ini`):**
  - Reset `reflection_quality` from `medium` back to `default` (matching Xbox Series X's native `low` reflection tier) and explicitly pinned `antilag2 = off` across all presets (`4K Quality PortWatch`, `1440p Quality`, `1440p Performance`, `1080p Quality`, `1080p Balanced`).
  - Added standalone `larp.exe` fallbacks for external benchmark harnesses that invoke `larp.exe` without `launch.exe`: automatic `<exe_dir>\fsr` FidelityFX loader discovery when `LARP_FSR_PATH` is unset, automatic FSR `3.1` selection on pre-RDNA-4 AMD GPUs (`Rdna1`–`Rdna35` and AMD UMA APUs) so Adrenalin 26.11+ never falls into FSR 4's slow FP8 software fallback, and a `512 MiB` default `kept_mips` cap on UMA APUs when `LARP_KEPT_MIPS_MB` is unset.

## [v2.11.2 — TEQUILA] – 2026-12-11

### Changed & Fixed
- **Restored Full F9 Telemetry & Applied-Settings Footer on Zero-Spike Background Worker (`overlay/perf.rs`):**
  - Restored the hardware summary (`CPU`, `RAM %`, `GPU`), `version: TEQUILA v2.11.2`, `session` timer, and crucial applied-settings footer (`RT`, `upscaler`, `mode`, `resolution`, `frame gen`, `ANTI-LAG 2`, `pipelines`) on the first F9 press (`Off -> Full -> Mini -> Off`), while keeping all OS/DXGI memory queries, `frame_lows_into`, and bitmap rasterization off the Present thread at 2 Hz (`500 ms`).
- **Clean AMD-Only F10 Settings Menu (`menu.rs`, `look.rs`, `larp-game/src/settings.rs`, `locales/en.json`):**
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
  - Ported `larpcity/main`'s unified KB+M input engine (`mouse.rs`, `taps.rs`, `mapmouse.rs`, `vehicle.rs`, `mousehook.rs`, `inputnames.rs`, `haptics.rs`, `ps5_trigger.rs`, `touchpad.rs`, `settings/*`) replacing the legacy Darner `mnk.rs` backend.
  - **Configurable Right-Stick Keyboard & Mouse-Button Bindings (`runner\controls.ini` + live `F10 -> Controls`):** Bind `right_stick_up/down/left/right` (default `I/K/J/L`), mouse buttons (`Mouse1`–`Mouse5`) on any action, and two-stick puzzle/hotwiring drag (`left_stick_drag = MOUSE4`, `right_stick_drag = R, MOUSE5`) — all editable live in F10 without restarting.
  - **World-Map Mouse & Native Vehicle/Flight Handling:** Direct mouse cursor, drag panning, and scroll-wheel zoom on the world map; live keyboard driving toggle (`W/S` gas/brake, `A/D` steer, `Space` handbrake, `Shift/Ctrl` lean), free vehicle camera (`LARP_VEHICLE_AUTO_CENTER=0`), classic PC pilot-seat flight keys, and hitch-proof tap delivery.
  - **Live Auto-Switching Button Prompts (`LARP_CONTROLS=auto`, `LARP_PROMPTS=auto`):** Prompts automatically switch live between PC keycaps (matching your custom `controls.ini` keys), PlayStation DualSense/DS4 symbols, and Xbox icons based on the last device used.
  - **Upgraded F9 Painted Overlay & F10 Menu:** Added `menu_choices` persistence for F10 layer settings and kept `TEQUILA <version>` + `TEQUILA Settings` branding intact across overlay and menu.

## [v2.10.1 — TEQUILA] – 2026-12-11

### Added
- **TEQUILA Brand & Native Installer (`TEQUILA-Setup.exe`):**
  - Zero-dependency native Windows x64 GUI wizard (`installer/main.rs`) with live DXGI GPU / `L1`/`L0` VRAM / Strix Halo UMA detection, automatic preset recommendation (`4K Quality PortWatch`, `1440p Quality`, `1440p Performance`, `1080p Balanced`, or `Keep Existing`), zero-copy game-folder linking (`runner\game_dir.txt`), upgrade-safe save/cache preservation (`settings.ini.bak` backup), native COM `IShellLinkW` Desktop & Start Menu shortcuts, and unattended CLI mode (`--probe`, `--install-dir`, `--game-dir`, `--preset`).
  - Clean release ZIP packager (`tools/package-release.ps1`) with automated safety guards ensuring zero game files, saves, logs, or local caches enter distributable archives.
  - User-facing **TEQUILA** branding across F9 performance overlay (`TEQUILA v2.10.1`), F10 settings menu (`TEQUILA Settings`), window caption, CLI metadata, and native launcher (`launch.exe` with `runner\game_dir.txt` + `TEQUILA_GAME_DIR` lookup).
- **GPU-Completion Present Pacing (`LARP_OPT_PACE_PRESENT=1` in `host.rs` & `perf_flags.rs`):** After submitting 100% of Frame `N`'s scene command lists and back-buffer copy (`Host::execute_own`), waits on `LINE_LANDED` for Frame `N-1`'s present flight (`older_flown`) to land before calling `swap_chain.Present` — cutting `3k–5.5k` median jitter `-51%` (`4.79 -> 2.34 ms`) and tightening p99 `-6` to `-9 ms` across driving buckets with zero GPU starvation.

### Fixed
- **Blocking `FLIP` Even-Pacing (`frame.rs`):** Extended `even_pacing` (enabled by default with `LARP_OPT_PACE_PRESENT`, per-event-kind `LAST_BEGIN` anchors) to pace GTA VI's blocking pre-Present `FLIP` wait (`kind == 2`) in addition to `ORIGIN`.

## [v2.10.0] – 2026-12-11

### Added
- **Persistent Multi-District Warm PSO Retention (`created.rs`):** Raised `DRAWN_CAP` `6,000 -> 12,000` (`LARP_DRAWN_CAP`) and `DRAWN_AGE` `10 -> 128` sessions (`LARP_DRAWN_AGE`), keeping visited city districts' graphics PSOs warm across sessions (`-78%` dense-city CPU `preparing`, `-49 ms` p99 @ `10k+` draws).
- **Two Every-Frame 4K RDNA 3.5 SM 6.6 HLSL Overrides (`keep-translation-views`, `refused = 0`):**
  - `fd46520032208bed.compute.hlsl` (`[WaveSize(64)]`): hoists redundant `TextureLoad`s, 72 vignette corner-matrix ops, and `raw_exp.Load` out of the `64x` (`8x8`) inner loop into scalar SGPRs.
  - `7c649c422f6208e4.pixel.hlsl` (`KILL_ENABLE = 0`): drops `t253` root SRV (`1 -> 0`), scalarizes 243 uniform values via `WaveReadLaneFirst`, cuts heap handles (`32 -> 27`) and raw buffer loads (`88 -> 78`).

## [v2.9.0 – v2.9.1] – 2026-12-11

### Added & Fixed
- **RT Dynamic-BLAS Fast-Build & Barrier Coalescing (`LARP_OPT_RT_FAST_DYNAMIC_BLAS=1` in `rt.rs`):** Upgrades dynamic non-compacted BLASes to `PREFER_FAST_BUILD` and coalesces pre-TLAS/transition barriers (`0.58–1.05 ms` RT builds).
- **RDNA 3.5 RB+ Zero-Alpha Skip on `456f02b52910aabc` & Wave32 Restore on `34fb51b8a0312e82`:** Switched `456f02b5` early-outs from `discard;` (`KILL_ENABLE = 1`, `+0.35 ms`) to `return float4(0,0,0,0);` (`KILL_ENABLE = 0` + RB+ zero-alpha hardware skip) and restored native Wave32 occupancy on `34fb51b8`. Achieved `28.16 fps` avg (`30.3–32.2 fps` peak) native 4K Quality and `7.55 GB` settled process RAM.

## [v2.5.0 – v2.8.0] – 2026-12-11

### Added
- **Whole-Game Post-Dominator Entry Hoist + Wave-Uniform Loop-Preheader LICM (`opt.rs`):** Eliminated speculative load/handle overhoisting behind early-out branches across all 19,068 shaders while vectorizing loop-preheader loads (`dwordx4`).
- **Graphics Submission Coalescing (`LARP_OPT_COALESCE_PARTS=1`):** Merged consecutive already-met cut submission parts and skipped redundant single-queue write-mark splits (`no wait put on the queue` `-38%` to `-68%`).
- **Upstream `larpcity` `amd-v1.3.1` + `main` Shader & GPU Port:** Dynamic meshlet culling (`SetMeshOutputCounts` + `if (out_v == 0) return;`), 2-bit `t252` shift packing, AMD user-SGPR root signatures, 65 upgraded RT shaders (`RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` + `float16_t` + `Load4`), whole-VRAM streamed geometry on `>= 14 GiB` `L1`, and `LARP_OPT_TWIN_SKIP_UNASKED=1`.

## [v2.0.0 – v2.4.2] – 2026-12-10 to 2026-12-11

### Added
- **Direct Strix Halo UMA Memory Architecture:** Lock-free parallel `GPU_UPLOAD` fed graphics heap, `CUSTOM WRITE_BACK L0` + `WriteWatch` + Zen 5 AVX-512 diff-copy for `bufobj` & `taken` rings (`0.0` copy-queue transfers, `-92%` copy-queue GPU stall), `Kind::CardTiles` (`8 MiB`) segregation, `256 KiB` `copyheaps` packing across both 8 GB and 16 GB BIOS UMA carveouts, early `wcheap` decommit (`274 MB`), and whole-game `LARP_AMD_FAST_LOWER=1` RDNA fast shader lowering.

---

## Upstream `iceboerg00/larp-amd` History

## [2026.12.06-amd-4.3-test1] – 2026-12-06 (pre-release)

Test build for AMD Radeon RX 6000 (RDNA 2), on top of 2026.12.05-amd-4.2. Shader recompile: yes.

### Fixed
- RX 6000: the AMD crash fix (`heap_first_lane`) only in pixel shaders; in compute shaders the first
  thread's texture index went to every thread (crashes with damage effects and in cutscenes, #13;
  probably the green water and lights) (5d7f95f).
- RX 6000: compute 3e28ebd6128bd351 (first-cutscene crash) has its heap indices marked non-uniform,
  on by default on RX 6000; `LARP_HEAP_NONUNIFORM` / `heap_nonuniform` to change the list (39da78c).
- A second descriptor heap keeps its table until the GPU has run the list (22dd01b, from
  gamingwithhomie/larp a3eef66).
- Unfilled indirect draw and mesh records run empty; direct mesh dispatches are capped (e670613,
  from gamingwithhomie/larp 037e2b7).
- Boat mission: no hang after the binoculars scene (a128ae1, from gamingwithhomie/larp PR #103).
- Pipeline wait no longer drops one-time colour-table and skin draws (fea84bb, from
  gamingwithhomie/larp c048b3a, #335).
- The device-removed data is logged before a crash stops the game (464871e).

### Added
- First-person view: F7 or the F10 menu (1337ebc, from gamingwithhomie/larp PR #86).
- F10 menu: mouse and keyboard (Darner) on and off (464871e).
- Frame generation without the HUD in the generated frames (d2a20de, from gamingwithhomie/larp
  PR #84); off by default in the package (`fg_hudless`) after a crash report (#56).
- `LARP_DSP_GAIN` and `LARP_DSP_CONVOLVE=0` against crackling sound (e49298a).
- Package: launcher options Pipeline wait, CPU cores, Shader compile threads; `options.ini` keys
  `pipeline_wait`, `cpu_cores`, `compile_threads`, `heap_nonuniform`, `fg_hudless`, `leave_out`.

## [2026.12.05-amd-4.2] – 2026-12-05

Back to the base that worked: **2026.12.05-amd-3 with the RX 6000 fix of test build 3**. amd-4 and
amd-4.1 (upstream v1.1.0 merged) left characters drawn as their hair alone for some players and are
withdrawn; their changes come back one at a time once that is found. Built on gamingwithhomie/larp
v1.0.10.

### Fixed
- **AMD Radeon RX 6000 (RDNA 2) crash** ("device removed", exit -2005270523) a few seconds after
  entering the world: descriptor heap indices are read as one value for the wave before their handle
  is made (`heap_first_lane`, `LARP_HEAP_FIRST_LANE`). On by default on RX 6000 (AMD cards without
  byte offset views); `on` in `options.ini` (or the launcher) also on other AMD cards, which helped an
  RX 9000 that crashed at the gun shop. Found and measured on an RX 6750 XT by a tester.

### Added
- **Launcher** (`launcher.cmd`): a window to pick the console, frame rate, the AMD crash fix, mouse and
  keyboard, shader wave width, FSR frame generation version and GPU crash data, then start the game;
  it can also zip the logs for a bug report. Everything is kept in `options.ini`.
- `logs\system.log` at each start: graphics card and driver, CPU, RAM, Windows (no user names).
- `mesh_counts = exact` (`LARP_MESH_COUNTS`), a test switch ported from Darner; off, it did not fix
  the RX 6000 crash.

## [2026.12.05-amd-3] – 2026-12-05

Same `larp.exe` as 2026.12.05-amd-2; the package changes.

### Added
- **`gpu_debug = on`** in `options.ini` (`LARP_D3D12_DRED=1`): for each list of commands the runtime
  keeps how far the card came and the shader programs it ran, so a crash ("device removed",
  "device hung") names them in `logs\play.log` instead of "no breadcrumbs". Costs some speed;
  turn it on only to send a log of a crash. Off by default.

## [2026.12.05-amd-2] – 2026-12-05

Based on gamingwithhomie/larp up to **v1.0.10**.

### Added
- **Darner mouse and keyboard** as an option (`darner_mouse = on` in `options.ini`, or `LARP_MNK=1`):
  the mouse turns the camera 1:1 instead of emulating the right stick; mouse buttons follow the seat
  (on foot, driving, flying). Click into the window to capture the mouse, **F6** lets it go and takes it
  back, **[** and **]** change the sensitivity. Off by default; when on, the built-in mouse and keyboard
  is not used. Port by IndianStalker of Darner's code (GPL-3.0).
- **`bindings.ini`** beside `series-x.cmd` is read for the Darner keys without a switch
  (`LARP_MNK_BINDINGS` still wins). The package ships one with Darner's defaults.
- **Borderless fullscreen** in the F10 menu (on/off, takes effect at once, `LARP_BORDERLESS`).
  Alt+Enter still switches.
- **FSR frame generation version** can be pinned: `fsr_fg_version = 3.1 | 4.0` in `options.ini`
  (`LARP_FSR_FG_VERSION`). A pin the runtime refuses falls back to its own pick.
- **`LARP_FSR_VERSION=3`** pins the FSR upscaler to 3.1.6 (from gamingwithhomie's `amd-test`).
- `options.ini`: `wave_lanes`, `darner_mouse`, `fsr_fg_version`.
- The pipeline progress panel says that you can continue once the pipelines are compiled.

### Changed
- **English is the default language.** The OS language only when asked for (`LARP_LANGUAGE=auto`);
  any language can still be picked in F10.
- Merged gamingwithhomie/larp v1.0.7 to v1.0.10: water surface mosaic fix, letterbox/pillarbox on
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
- **BVH builder atomic UAV fences** on AMD (`LARP_BVH_FENCES=0|1` overrides; from gamingwithhomie's
  `amd-test`, a port of VIctory-Belobug-AMD / Darner).

### Notes
- Use the **complete ZIP**: `bin\larp.exe` belongs to the `bin\shader-replace` of the same package.
- The first start translates every shader once (20 to 30 minutes).
- Known: with frame generation on as a Series X, the HUD wobbles (it goes through the interpolation);
  as a Series S it does not.
- Tested on an AMD Radeon RX 7800 XT (RDNA 3) with ray tracing on.

## [2026.12.05-amd-fix] – 2026-12-05

Based on gamingwithhomie/larp `1c2a608` with its changes up to `d5656ef3`.

### Fixed (AMD Radeon)
- **Black picture:** the descriptor heap is 1,000,000 views on every card, as on NVIDIA. On AMD it was
  2,097,152, while the replacement shaders have the slots of a 1,000,000-view heap built in (the null
  slots 606,782 and 999,999 and the heap view at 606,783): lighting and ray-traced shadows read other
  views and the picture came out black. `LARP_VIEW_HEAP=uncapped` keeps the larger heap.

### Added
- `LARP_HOST_MAX_WAVE` (32 or 64): the wave width the shader translator assumes; the card's widest by
  default.

### Notes
- The first start translates every shader once.
- Tested on an AMD Radeon RX 7800 XT (RDNA 3) with ray tracing on.
