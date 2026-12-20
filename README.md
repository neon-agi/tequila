# TEQUILA

**A multi-vendor DirectX 12 compatibility runtime for NVIDIA RTX, AMD Radeon (RDNA 2 / 3 / 3.5 / 4 & Strix Halo / handheld APUs), and Intel Arc GPUs on Windows 11.**

Benchmarked on **Ryzen AI Max+ 392 · Radeon 8060S · 32 GB unified RAM** with **100% lossless Xbox Series X visuals**.

> **Disclaimer:** this repository, its installer and its releases contain **no third-party application files, code or copyrighted assets**. You must supply your own legally obtained files. TEQUILA is an independent open-source project (`GPL-3.0-or-later`) and is not affiliated with or endorsed by any developer or publisher.

**[⬇ Download the latest release](https://github.com/neon-agi/tequila/releases)** (`v3.0.0`): standalone installer (**`TEQUILA-v3.0.0-Setup.exe`**) or portable ZIP (**`TEQUILA-v3.0.0-portable-windows-x64.zip`**).

**Contents:** [Quick start](#quick-start) · [Self-contained folder guarantee](#100-self-contained-install-folder) · [Multi-vendor GPU & CPU matrix](#multi-vendor-gpu--cpu-auto-tuning) · [Benchmarks](#benchmarks-v300--lossless-xbox-series-x) · [Automated benchmarking & reports](#automated-benchmarking--sharing-reports) · [New & changed settings](#new--changed-settings-in-v300) · [Launcher & hotkeys](#launcher-flags--hotkeys) · [BIOS UMA guide](#bios-uma-memory-guide-32-gb-strix-halo) · [Stability rules](#stability-rules) · [Build](#build-from-source)

---

## Quick start

### Requirements

| | |
| :-- | :-- |
| **OS** | Windows 11 x64 |
| **CPU** | x86-64-v3 (`AVX2`): AMD Zen 2–5 or Intel Core (hybrid P+E, dual-CCD, and X3D auto-detected). AVX-512 is used automatically on Zen 4 / 5 |
| **GPU** | DirectX 12 Ultimate with **Ray Tracing Tier 1.1** and **Enhanced Barriers**: `6 GB+` VRAM discrete GPU, or `16 GB+` unified-memory APU |
| **Drivers** | AMD Adrenalin **26.11+**, current NVIDIA Game Ready driver, or current Intel Arc Graphics driver |

### Option 1: Installer (recommended)

1. Download **`TEQUILA-v3.0.0-Setup.exe`** from [Releases](https://github.com/neon-agi/tequila/releases) and run it.
2. The installer automatically:
   - detects your **GPU vendor & architecture** (strictly preferring discrete RTX / Arc / Radeon over integrated Ryzen/Intel iGPUs, plus DXR 1.1 & Enhanced Barriers check) and **CPU topology** (`hybrid P+E`, `asymmetric X3D`, `dual-CCD`, `4C/6C`);
   - links your existing game folder **without copying 100+ GB** (`runner\game_dir.txt`);
   - installs **`launch.exe`**, **`benchmark.exe`**, **`GameSetup.exe`**, and **`uninstall.exe`**;
   - offers an optional NVIDIA-only **"Apply NVIDIA 2 GB Shader Heap Profile"** checkbox (elevates via UAC only if your driver heap is below `1024 MiB`);
   - preserves your saved games (`runner\data\`) and warm shader cache (`runner\cache\`) on upgrades, backing up `settings.ini` to `settings.ini.bak` when switching presets.
3. Start with **`launch.exe`** (or **Save & Launch** in `GameSetup.exe`).

> **First launch:** shaders compile once for your GPU (about 10–25 minutes, progress shown on screen). v3.0.0 persists compiled pipeline blobs and collects allocator arenas immediately upon preload completion and hold release for rock-solid first runs. Subsequent launches boot in roughly **8 seconds**.

### Option 2: Portable ZIP

1. Extract **`TEQUILA-v3.0.0-portable-windows-x64.zip`** anywhere (for example `D:\Games\TEQUILA\`).
2. Run **`GameSetup.exe`**, choose your game folder and preset.
3. Run **`launch.exe`**.

*Upgrading a portable install: overwrite only `launch.exe`, `benchmark.exe`, `GameSetup.exe`, `uninstall.exe`, `presets\` and `runner\bin\`. Keep `runner\cache\`, `runner\data\`, `runner\bench\` and `runner\options.ini`.*

### Unattended install

```powershell
# Show detected GPU, CPU topology, DXR/EB status, tier, and recommended preset
.\TEQUILA-v3.0.0-Setup.exe --probe

# Install with zero-copy link, auto-detected preset, and optional NVIDIA 2 GB shader heap
.\TEQUILA-v3.0.0-Setup.exe --install-dir "D:\Games\TEQUILA" --game-dir "D:\Games\MyApp\game" --preset auto --nv-profile
```

Valid `--preset` values: `auto`, `uma-auto`, `6gb`, `8gb`, `8gb-quality`, `12gb`, `16gb`, `4k`, `keep`.

---

## 100% self-contained install folder

Everything TEQUILA writes, caches, logs, or captures stays **strictly inside your install folder** — zero hidden `%APPDATA%` clutter, zero `%TEMP%` NGX leaks, zero stray reports elsewhere on disk:

```text
<InstallDir>\
├── launch.exe            # Launcher (reads runner\options.ini, manages restarts & logs)
├── benchmark.exe         # Automated benchmark, PresentMon capture & PortWatch report pack generator
├── GameSetup.exe         # Pre-launch hardware detector & multi-vendor options configurator
├── uninstall.exe         # Surgical uninstaller (never touches game\ or non-TEQUILA files)
├── presets\              # Lossless Xbox Series X & 6 GB entry preset templates + bench scripts
└── runner\
    ├── bin\              # tequila.exe, Agility SDK (D3D12\), fsr\, xess\, presentmon\, shader-replace\ (97 .dxil)
    ├── cache\            # Warm shader cache, compiled pipeline blobs, dstorage, images, and ngx\ (DLSS data)
    ├── data\             # Saves & in-game settings.ini (protected on upgrades and optional uninstall keep)
    ├── logs\             # Per-run logs (runNNN-*.log), latest play.log mirror, runs.tsv, raw PresentMon CSVs
    ├── bench\            # Automated bench scripts, suites, golden snapshots, history.jsonl & reports\
    │   ├── golden\       # Isolated golden saves (`downtown` preloaded by Setup.exe; saves-only, no settings.xml)
    │   ├── reports\      # Shareable bench-runNNN.md, portwatch-runNNN.md, *-pm.csv & proof PNGs
    │   └── suites\       # Custom A/B suite INI files
    ├── options.ini       # Runtime & overlay configuration
    ├── controls.ini      # Mouse & keyboard / right-stick bindings
    └── bindings.ini      # Custom key mappings
```

---

## Multi-vendor GPU & CPU auto-tuning

All presets at **`>= 8 GB` discrete VRAM** and **`>= 24 GB` UMA** use **100% lossless Xbox Series X visuals** (`rt_dynamic_shadows = on`, `global_illumination_quality = medium`, `texture_detail = full`, `upscaler_sharpening = off`, all shadow/volumetrics/mirror/BVH/grass keys at `default`). Only the **`6 GB` discrete / `16 GB` UMA entry tier** uses `console = series-s` and `texture_detail = 1 level down` to prevent OOM crashes.

### GPU architecture matrix

| GPU Family | Default Upscaler | Default Frame Gen | Low Latency & Extra Tuning |
| :-- | :-- | :-- | :-- |
| **NVIDIA RTX 20 (Turing)** | DLSS | FSR 3.1 FG | `reflex = on`, `nvapi_cvv = on`, optional `2 GB` shader heap profile |
| **NVIDIA RTX 30 (Ampere)** | DLSS | FSR 3.1 FG | `reflex = on`, optional `2 GB` shader heap profile |
| **NVIDIA RTX 40 (Ada)** | DLSS | DLSS-G | `reflex = on`, optional `2 GB` shader heap profile |
| **NVIDIA RTX 50 (Blackwell)** | DLSS | DLSS-G (`2x/3x/4x`) | `reflex = on`, optional `2 GB` shader heap profile |
| **AMD RDNA 2 (RX 6000, 680M/660M)** | FSR `3.1.6` | FSR `3.1` FG | `antilag2 = off`, `fg_proxy = off`, RDNA 2 shader guards auto-active |
| **AMD RDNA 3 (RX 7000, 780M/760M, Z1E)** | FSR `3.1.6` | FSR `3.1` FG | `antilag2 = off`, `fg_proxy = off`, `wave64`-only overrides skipped on wave32 |
| **AMD RDNA 3.5 (Strix Halo 8060S/8050S, 890M/860M)** | FSR `3.1.6` | FSR `3.1` FG | `antilag2 = off`, `fg_proxy = off`, native `amd_fast_lower`, `uma_mode = on` on `>= 24 GB` UMA |
| **AMD RDNA 4 (RX 9000)** | FSR **Auto (`FSR 4`)** | FSR **Auto** | `antilag2 = off`, `fg_proxy = off`, RDNA 4 `amd_leave_out = default` |
| **Intel Arc (Alchemist / Battlemage / Lunar & Core Ultra)** | FSR `3.1.6` | FSR `3.1` FG (or optional `XeSS FG` via `runner\bin\xess\`) | `antilag2 = off`, `fg_proxy = off`, `TEQUILA_XESS_PATH` pinned to install folder |

### CPU topology tuning (`tools/hw_detect.rs`)

| CPU Topology | `cpu_cores` | `recording_threads` | `compile_threads` |
| :-- | :---: | :---: | :---: |
| **4 physical cores** | `fast` | `5` (with async compute) | `4` (if `<= 8T`) / `default` |
| **6 physical cores (non-hybrid or `<= 4` P-cores)** | `fast` | `6` | `4` (if `<= 8T`) / `default` |
| **8+ cores / hybrid P+E / dual-CCD / X3D** | `fast` | `default` (`8T-SQ`) | `default` |

*Override manually anytime in `GameSetup.exe` (`CPU Affinity` / `Rec. Threads`) or `runner\options.ini`.*

---

## Benchmarks (`v3.0.0` — Lossless Xbox Series X, PortWatch-Compliant, Unprofiled)

Measured via **`benchmark.exe`** (auto-selected preloaded **`downtown`** golden save, saves-only copy with zero stale `settings.xml`, **PortWatch compliance enforced**, **unprofiled**, warm cache) on **Ryzen AI Max+ 392 · Radeon 8060S · `16 GB` BIOS UMA (`16,206 MB` `L1`) · Driver `32.0.32029.2010` · FSR `3.1.6` Quality · FG `off` · `rt_dynamic_shadows = on` · `global_illumination_quality = medium` · `texture_detail = full` · `upscaler_sharpening = off` · all `[untested]` keys `default` · `97` `.dxil` overrides (`refused = 0`)**.

| Preset (Internal → Output) | PresentMon Avg FPS | 1% / 0.1% Low | Med / p95 / p99 ms | Jitter med / p95 | GPU Busy (% bound) | Peak L1 / Proc RAM | Flip Mode |
| :-- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **1080p Quality** (`1280×720 → 1920×1080`, Run #127) | **`51.75 fps`** (`2,588 f`) | `26.59 / 12.04 fps` | `19.32 / 21.65 / 24.29 ms` | `0.68 / 3.77 ms` | `17.69 ms` (`84.8%`) | `8.21 / 8.51 GB` | `100%` HW Indep Flip |
| **1440p Quality** (`1712×960 → 2560×1440`, Run #126) | **`43.59 fps`** (`2,179 f`) | `15.13 / 6.92 fps` | `23.02 / 25.00 / 26.46 ms` | `0.37 / 11.81 ms` | `21.69 ms` (`93.3%`) | `8.58 / 8.64 GB` | `100%` HW Indep Flip |
| **4K Quality** (`2560×1440 → 3840×2160`, Run #128, `--portwatch-4k`) | **`28.84 fps`** (`1,442 f`) | `16.73 / 5.80 fps` | `36.32 / 37.90 / 39.23 ms` | `0.44 / 2.82 ms` | `33.17 ms` (`91.7%`) | `10.26 / 9.21 GB` | `100%` HW Indep Flip |

- All 3 runs completed with **`PortWatch Compliance: PASS`**, **`0` dropped presents**, **`0` errors**, **`0 MB` spill into shared `L0`**, and **`100% Hardware: Independent Flip`**.
- Full raw logs, PresentMon CSVs, and proof screenshots are stored under `runner\bench\reports\` (see `docs\SESSION_02_V130_STRIX_HALO.md` §24–§25).

---

## Automated benchmarking & sharing reports

`benchmark.exe` ships with every install (and can also be triggered directly from the in-game **`F9`** menu or **`launch.exe --benchmark`**). Out of the box, right after installation, it is:

- **Preloaded clean `downtown` golden save (`TEQUILA-v3.0.0-Setup.exe` only):** the standalone installer embeds the saves-only `downtown` snapshot (`runner\bench\golden\downtown\7952987A\saves\`, zero stale `settings.xml`) and auto-selects it unless you pass `--golden <name>` or `--fresh-boot`. Both the Git repository and **`TEQUILA-v3.0.0-portable-windows-x64.zip`** contain **zero save files**.
- **PortWatch-compliant by default** (`RT = on`, `FG = off`, lossless Series X, `upscaler_sharpening = off`, `unprofiled` raw FPS, never mutates your real `runner\data\7952987A\settings.ini`). Pass `--custom-settings` to allow FG 2x or custom overrides.
- **Cold-cache / first-run aware:** if `runner\cache\pipelines\` is cold after a fresh install, `benchmark.exe` automatically runs a **one-time warmup pass** (up to `--compile-timeout 3600s` pre-`r0s`) to compile shaders & pipelines — excluded from `history.jsonl` and PortWatch packs — then automatically runs the clean warm measured benchmark with a separate `240s` post-`r0s` watchdog.
- **Isolated & self-contained:** bundles **PresentMon 2.6.0**, captures a mid-run proof PNG with the translucent Full Perf HUD visible, and **never touches your real saves**.

### Creating your own golden save (Portable ZIP or custom scene)

1. Run **`launch.exe`**, complete the intro/first-time setup, and load into the scene you want to benchmark (e.g., Downtown).
2. Create a manual save in-game via the phone and close the game cleanly.
3. Run **`.\benchmark.exe --save-golden downtown`** (copies only `saves\` into `runner\bench\golden\downtown\`, excluding `settings.xml` and `settings.ini`). Future `.\benchmark.exe` runs will auto-select it.

### Common commands (run from `<InstallDir>`)

```powershell
# 1. Zero-config PortWatch-compliant benchmark (auto-uses preloaded `downtown` golden save)
.\benchmark.exe

# 2. Exact PortWatch Lab 4K reference target (3840x2160 Quality, RT=on, FG=off, Lossless Series X)
.\benchmark.exe --portwatch-4k

# 3. Custom preset or non-PortWatch run (e.g. FG 2x or pass profiling)
.\benchmark.exe --settings .\presets\settings-1080p-quality.ini --label my-1080p-run
.\benchmark.exe --custom-settings --profile --label custom-fg-prof

# 4. Force a no-save fresh boot, or snapshot your own save
.\benchmark.exe --fresh-boot
.\benchmark.exe --save-golden my-scene

# 5. View your autonomous history ledger or compare two runs side by side
.\benchmark.exe --history
.\benchmark.exe --compare 126 128
.\benchmark.exe --compare-latest
```

### Sharing a benchmark report

After each run completes, share the generated files directly from **`<InstallDir>\runner\bench\reports\`**:

| Artifact | Path | What it contains |
| :--- | :--- | :--- |
| **Summary report** | `runner\bench\reports\bench-run<NNN>.md` | FPS, p99, jitter, CPU prep, GPU gfx/cmp breakdown |
| **PortWatch submission pack** | `runner\bench\reports\portwatch-run<NNN>.md` | Hardware, driver, settings, PresentMon summary & artifact list |
| **PresentMon CSV (trimmed)** | `runner\bench\reports\portwatch-run<NNN>-pm.csv` | `BENCH_START..BENCH_END` PresentMon v2 CSV for leaderboard upload |
| **Proof screenshot** | `runner\bench\reports\portwatch-run<NNN>.png` | Mid-benchmark PNG with the translucent Full Perf HUD visible |
| **Full raw log & CSVs** | `runner\logs\run<NNN>-*.log` / `run<NNN>-pm.csv` / `run<NNN>-frames.csv` | Complete telemetry for debugging |

---

## New & changed settings in `v3.0.0`

| Setting | File / Menu | Default | Description |
| :--- | :--- | :---: | :--- |
| **`panel_corner`** | `options.ini` / `F10` / `F9` / `GameSetup` | `top-left` | **8 even HUD placements:** `top-left`, `top-center`, `top-right`, `left-center` (*Left Centered*), `right-center` (*Right Centered*), `bottom-left`, `bottom-center`, `bottom-right` |
| **`panel_opacity`** | `options.ini` / `F10` / `GameSetup` | `75` | Translucent obsidian-glass card opacity (`0`, `25`, `50`, `75`, `85`, `100`) |
| **`upscaler`** | `settings.ini` / `F10` / `GameSetup` | Vendor auto | Restored multi-vendor choice: `dlss` (NVIDIA), `fsr`, `off` |
| **`frame_generator`** | `settings.ini` / `F10` / `GameSetup` | Vendor auto | Multi-vendor frame generator: `dlss` (RTX 40/50), `fsr`, `xess` (in `GameSetup` via `runner\bin\xess\`) |
| **`xess_fg`** | `options.ini` / `GameSetup` | `off` | Intel XeSS Frame Generation multiplier (`off`, `2`, `3`, `4`); `TEQUILA_XESS_PATH` pinned inside `<InstallDir>\runner\bin\xess\` |
| **`fsr_version` / `fsr_fg_version`** | `options.ini` / `GameSetup` | `default` | Vendor-neutral auto: FSR 4 on RDNA 4, auto-pins `3.1.6` / `3.1` on RDNA 1–3.5 & APUs |
| **`amd_fast_fp`** | `options.ini` | `default` | AMD RDNA fast FP flags (`default`/`0` = strict-safe `0x19`, `1` = opt-in `0x1f`) |
| **`tlas_fast_build`** | `options.ini` | `off` | Optional fast TLAS ray-tracing build mode |
| **`gpu_pacer`** | `options.ini` | `off` | Optional title-frame GPU pacer when Anti-Lag 2 & FG are off |
| **`ace_compute`** | `options.ini` / `F9` | `default` | Hardware ACE async compute queue (`D3D12_COMMAND_LIST_TYPE_COMPUTE`) |
| **`fence_wait`** | `options.ini` / `F9` | `default` | Blocking `WaitOnAddress` detour for the title's busy-wait GPU fence spin loop |
| **`recording_threads`** | `options.ini` / `F9` / `GameSetup` | `default` | `default` (`8T-SQ`), `5` (with async compute), `6`, `7`, or `8` |
| **`UI Style: Modern` & `Untested` tab** | Removed | — | Stripped from `F10` in favor of a clean 2-tab translucent glass menu (`Picture`, `Controls`) |

---

## Launcher flags & hotkeys

```powershell
.\launch.exe                # normal start (auto-detects console profile & GPU/CPU defaults)
.\launch.exe --profile      # GPU/CPU pass telemetry in runner\logs\runNNN-*.log
.\launch.exe --benchmark    # launch benchmark.exe directly
```

| Key | Action |
| :-- | :-- |
| **`F8`** | Cycle the translucent obsidian-glass **Performance HUD** (`Full` → `Mini` → `Off`) |
| **`F9`** | Run menu: HUD mode/placement, drop marker, toggle PresentMon CSV, queue/ACE/fence controls, Restart & Benchmark trigger |
| **`F10`** | Clean 2-tab translucent glass **Settings** menu (`Picture` with live HUD Position & Opacity, `Controls` with live rebinding) |
| **`F6`** | Capture / release the 1:1 mouse camera (`[` / `]` change sensitivity) |
| **`F7`** | Toggle first-person view |

---

## BIOS UMA memory guide (32 GB Strix Halo)

TEQUILA works with `Auto` (512 MB), `8 GB` and `16 GB` BIOS UMA carveouts.

- **No BIOS change (`Auto`):** pick **UMA Auto** in `GameSetup.exe`. TEQUILA detects total unified RAM (32 GB → up to `15 GiB`, 64 GB+ → up to `20 GiB`) and unlocks the GPU budget, full streaming, kept mips, hot `.dxil` and whole-buffer geometry.
- **Dedicated 4K:** set UMA to **`16 GB`** so the entire `10.46 GB` 4K Quality working set stays inside dedicated `L1`.
- **1080p / 1440p with multitasking:** `Auto` or `8 GB` UMA leaves 24+ GB to Windows while `UMA Auto` keeps shaders and geometry resident.

---

## Stability rules

Verified on Strix Halo (Radeon 8060S):

- Keep **`fsr_version = default`** (auto-pins `3.1.x` on pre-RDNA-4) or **`3.1.6`** on RDNA 1–3.5 APUs to avoid slow FSR 4 FP8 fallback.
- Keep **`fg_proxy = off`** (prevents alternating black frames with 2x FG) and **`antilag2 = off`** (prevents GPU hangs on 8060S).
- Keep **`global_illumination_quality`** at `medium` or `high` (`low` makes lighting flicker).
- Keep **`alias_share = off`** on `>= 8 GB` discrete & `>= 24 GB` UMA systems (prevents blue silhouette edge halos on RDNA 3.5) and **`uma_zerocopy = off`**.
- Never enable **`vrs_enabled = on`** or bulk-enable untested settings in `settings.ini`.

---

## Build from source

**Prerequisites:** Windows 11 x64, the Rust toolchain from `rust-toolchain.toml`, Visual Studio 2022 C++ Build Tools (MSVC) and a Windows 10/11 SDK (`dxc.exe`).

```powershell
# 1. Runtime (portable x86-64-v3 + runtime AVX-512; compiles the 97 HLSL overrides via dxc)
cargo build --offline --locked --release -p tequila
Copy-Item target\release\tequila.exe ..\installed\runner\bin\tequila.exe -Force
Copy-Item target\shader-replace\* ..\installed\runner\bin\shader-replace\ -Force

# 2. Launcher, benchmark runner, configurator, uninstaller, installer stub
$flags = "--edition","2024","-C","opt-level=3","-C","target-cpu=x86-64-v3","-C","strip=symbols","-C","link-arg=/DEBUG:NONE","-D","warnings"
New-Item -ItemType Directory -Path target\installer -Force | Out-Null
rustc @flags launcher\main.rs    -o ..\installed\launch.exe
rustc @flags benchmark\main.rs   -o ..\installed\benchmark.exe
rustc @flags gamesetup\main.rs   -o ..\installed\GameSetup.exe
rustc @flags uninstaller\main.rs -o ..\installed\uninstall.exe
rustc @flags installer\main.rs   -o target\installer\TEQUILA-Setup.exe

# 3. Package the installer, portable ZIP and SHA-256 checksums
powershell -ExecutionPolicy Bypass -File .\tools\package-release.ps1 -Version v3.0.0
```

---

## Credits & license

- TEQUILA multi-vendor D3D12 / Direct-UMA engine, shader overrides, automated benchmarking, HUD overlay, launcher and installer: **[neon-agi/tequila](https://github.com/neon-agi/tequila)**.
- Inspired by compatibility layers such as [Proton](https://github.com/ValveSoftware/Proton) and [FEX](https://github.com/FEX-Emu/FEX).
- Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).
