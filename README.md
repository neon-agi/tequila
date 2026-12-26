# EMU-XBOX

**A multi-vendor DirectX 12 & Direct-UMA Xbox Series compatibility runtime for NVIDIA RTX, AMD Radeon (RDNA 2–4 / Strix Halo / handheld APUs), and Intel Arc GPUs on Windows 11.**

> **Disclaimer:** This repository, its installer, and its releases contain **no third-party application files, code, or copyrighted assets**. You must supply your own legally obtained files. EMU-XBOX is an independent open-source project (`GPL-3.0-or-later`).

**[⬇ Download v0.0.1](https://github.com/neon-agi/emu-xbox/releases)**: standalone installer (**`EMU-XBOX-v0.0.1-Setup.exe`**) or portable ZIP (**`EMU-XBOX-v0.0.1-portable-windows-x64.zip`**).

**Contents:** [Quick start](#quick-start) · [Supported hardware](#supported-hardware) · [Automated benchmarking](#automated-benchmarking) · [Hotkeys & configuration](#hotkeys--configuration) · [Build from source](#build-from-source)

- **Multi-vendor auto-tuning:** detects GPU vendor, architecture, DXR 1.1 / Enhanced Barriers, VRAM/RAM budgets, and CPU topology automatically.
- **Lossless Xbox Series X visuals:** full fidelity defaults on all `>= 8 GB` discrete and `>= 24 GB` UMA systems, with safe entry profiles for `6 GB` discrete / `16 GB` UMA GPUs.
- **VRAM/RAM safeguards & unbuffered SSD I/O:** live WDDM memory watchdog with hysteresis recovery and `FILE_FLAG_NO_BUFFERING` SSD streaming reads to keep OS RAM free during long sessions.
- **Translucent obsidian-glass HUD:** 8 screen placements, live opacity slider, and streamlined `F10` settings menu.
- **Self-contained install folder:** shaders, pipeline blobs, asset caches, NGX data, logs, and benchmark reports stay strictly inside `<InstallDir>\`.
- **Automated benchmarking:** bundled PresentMon `2.6.0`, isolated golden saves, and shareable **4K report submission packs**.

---

## Quick start

| Requirement | Minimum |
| :-- | :-- |
| **OS** | Windows 11 x64 |
| **CPU** | x86-64-v3 (`AVX2`): AMD Zen 2–5 or Intel Core (AVX-512 auto-enabled on Zen 4 / 5) |
| **GPU** | DirectX 12 Ultimate (**Ray Tracing Tier 1.1** + **Enhanced Barriers**): `6 GB+` VRAM discrete GPU or `16 GB+` UMA APU |
| **Drivers** | AMD Adrenalin **26.11+**, current NVIDIA Game Ready, or current Intel Arc driver |

**Installer (recommended):**
1. Download and run **`EMU-XBOX-v0.0.1-Setup.exe`** from [Releases](https://github.com/neon-agi/emu-xbox/releases).
2. It detects your GPU/CPU, links your game folder without copying (`runner\game_dir.txt`), preserves existing saves and warm shader caches on upgrades, and offers the optional NVIDIA 2 GB Shader Heap Profile.
3. Launch via **`launch.exe`** (or **Save & Launch** in `GameSetup.exe`).

**Portable ZIP:**
1. Extract **`EMU-XBOX-v0.0.1-portable-windows-x64.zip`** (e.g. `D:\Games\EMU-XBOX\`).
2. Run **`GameSetup.exe`**, select your game folder and preset, then start **`launch.exe`**.

> **First launch:** shaders compile once (~10–25 min, progress on screen). Subsequent launches boot in ~8 seconds.

<details>
<summary>Unattended CLI install & self-contained folder layout</summary>

```powershell
# Print detected GPU, CPU topology, DXR/EB status, and recommended preset
.\EMU-XBOX-v0.0.1-Setup.exe --probe

# Unattended install with auto preset and optional NVIDIA 2 GB shader heap profile
.\EMU-XBOX-v0.0.1-Setup.exe --install-dir "D:\Games\EMU-XBOX" --game-dir "D:\Games\MyApp\game" --preset auto --nv-profile
```

Valid `--preset` values: `auto`, `uma-auto`, `6gb`, `8gb`, `8gb-quality`, `12gb`, `16gb`, `4k`, `keep`.

*Upgrading a portable install: overwrite `launch.exe`, `benchmark.exe`, `GameSetup.exe`, `uninstall.exe`, `presets\`, and `runner\bin\`; keep `runner\cache\`, `runner\data\`, `runner\bench\`, and `runner\options.ini`.*

```text
<InstallDir>\
├── launch.exe            # Launcher (reads runner\options.ini, manages restarts & logs)
├── benchmark.exe         # Automated benchmark, PresentMon capture & 4K report submission pack
├── GameSetup.exe         # Hardware detector & multi-vendor options configurator
├── uninstall.exe         # Surgical uninstaller (never touches game\ or unrelated files)
├── presets\              # Lossless Xbox Series X & 6 GB entry preset templates
└── runner\
    ├── bin\              # emu-xbox.exe, Agility SDK (D3D12\), fsr\, xess\, presentmon\, shader-replace\ (97 .dxil)
    ├── cache\            # Shader cache, pipeline blobs, dstorage, images, and ngx\ (DLSS data)
    ├── data\             # Saves & in-game settings.ini
    ├── logs\             # Per-run logs, latest play.log, runs.tsv, raw PresentMon CSVs
    ├── bench\            # Automated bench scripts, suites, history.jsonl
    │   ├── golden\       # Isolated golden saves for repeatable benchmark runs
    │   ├── reports\      # Shareable benchmark reports, 4K report submission packs, CSVs & proof PNGs
    │   └── suites\       # Custom A/B suite INI files
    ├── options.ini       # Runtime & overlay configuration
    ├── controls.ini      # Mouse, keyboard & right-stick bindings
    └── bindings.ini      # Custom key mappings
```

</details>

---

## Supported hardware

All **`>= 8 GB` discrete** and **`>= 24 GB` UMA** presets use **lossless Xbox Series X settings** (`rt_dynamic_shadows = on`, `global_illumination_quality = medium`, `texture_detail = full`, `upscaler_sharpening = off`). Only the **`6 GB` discrete / `16 GB` UMA entry tier** uses `console = series-s` and `texture_detail = 1 level down`.

| GPU Family | Default Upscaler | Default Frame Gen | Notes |
| :-- | :-- | :-- | :-- |
| **NVIDIA RTX 20 / 30 / 40 / 50** | DLSS | FSR 3.1 (20/30) · DLSS-G (40/50) | `reflex = on`, `nvapi_cvv = on` (Turing), optional 2 GB shader heap profile |
| **AMD RDNA 2 / 3 / 3.5 & APUs** | FSR `3.1.6` | FSR `3.1` FG | `antilag2 = off`, `fg_proxy = off`, `uma_mode = on` on `>= 24 GB` UMA |
| **AMD RDNA 4 (RX 9000)** | FSR Auto (`FSR 4`) | FSR Auto | `antilag2 = off`, `fg_proxy = off`, RDNA 4 defaults |
| **Intel Arc (Alchemist / Battlemage / Core Ultra)** | FSR `3.1.6` | FSR `3.1` FG (or optional `XeSS FG`) | `XBOX_XESS_PATH` pinned to `runner\bin\xess\` |

<details>
<summary>CPU topology auto-tuning & Strix Halo BIOS UMA guide</summary>

| CPU Topology | `cpu_cores` | `recording_threads` | `compile_threads` |
| :-- | :---: | :---: | :---: |
| **4 physical cores** | `fast` | `5` (with async compute) | `4` (if `<= 8T`) / `default` |
| **6 physical cores (non-hybrid or `<= 4` P-cores)** | `fast` | `6` | `4` (if `<= 8T`) / `default` |
| **8+ cores / hybrid P+E / dual-CCD / X3D** | `fast` | `default` (`8T-SQ`) | `default` |

**Strix Halo 32 GB BIOS UMA guide:**
- **`Auto` (no BIOS change):** choose **UMA Auto** in `GameSetup.exe` (scales up to `15 GiB` on 32 GB / `20 GiB` on 64 GB+; auto-picks `1920x1080` on 1080p panels and `2560x1440` on 1440p/4K displays).
- **`16 GB`:** recommended for dedicated 4K so the full working set fits inside dedicated `L1`.
- **`Auto` or `8 GB`:** leaves 24+ GB for Windows when multitasking at 1080p / 1440p.

</details>

---

## Automated benchmarking

Launch via **`benchmark.exe`**, **`launch.exe --benchmark`**, or the in-game **`F9`** menu:

- **Isolated golden saves:** executes inside `runner\bench\active_data\` and never modifies your real saves.
- **Cold-cache aware:** automatically runs a one-time warmup pass on fresh installs (`--compile-timeout 3600s`, excluded from reports) before the clean warm measured run.
- **Bundled PresentMon `2.6.0`:** automatically writes a shareable **4K report submission pack** (summary markdown, trimmed PresentMon CSV, and HUD proof PNG) to `runner\bench\reports\`.

```powershell
.\benchmark.exe                          # 5-minute (300 s) looped world benchmark (4K default on >=8 GB GPUs)
.\benchmark.exe --full                   # Force full 5-minute (300 s) looped world route
.\benchmark.exe --current-res            # Benchmark your currently saved GameSetup resolution
.\benchmark.exe --4k                     # 4K Output Test (3840x2160 Quality, Series X, WDDM memory safeguards ON)
.\benchmark.exe --save-golden default    # Snapshot your latest save into runner\bench\golden\default\
.\benchmark.exe --fresh-boot             # Force a fresh boot without saves
.\benchmark.exe --history                # View benchmark history ledger
.\benchmark.exe --compare-latest         # Compare the latest two runs side by side
```

<details>
<summary>Creating a golden save & report pack contents</summary>

1. Run **`launch.exe`**, complete first-time setup, and load into your target scene.
2. Create a manual save via **Pause Menu → Game** and exit cleanly.
3. Run **`.\benchmark.exe --save-golden default`** (saves-only copy; excludes `settings.xml` and `settings.ini`).

| Artifact | Location | Contents |
| :-- | :--- | :--- |
| **Summary report** | `runner\bench\reports\bench-run<NNN>.md` | FPS, p99, jitter, CPU prep, GPU gfx/cmp breakdown |
| **4K report submission pack** | `runner\bench\reports\` | Markdown summary with hardware, driver, settings & artifact list |
| **Trimmed PresentMon CSV & proof PNG** | `runner\bench\reports\` | Benchmark-window PresentMon v2 CSV + mid-run Full Perf HUD PNG |
| **Full raw logs & telemetry** | `runner\logs\` | Complete per-run logs, raw PresentMon CSV & frame CSV |

</details>

---

## Hotkeys & configuration

| Key | Action |
| :-- | :-- |
| **`F8`** | Cycle translucent obsidian-glass **Performance HUD** (`Full` → `Mini` → `Off`) |
| **`F9`** | Run menu (HUD placement, marker, PresentMon CSV, queue/ACE/fence controls, Restart & Benchmark) |
| **`F10`** | 2-tab **Settings** menu (`Picture` with live HUD Position & Opacity, `Controls` with live rebinding) |
| **`F6`** | Capture / release 1:1 mouse camera (`[` / `]` adjust sensitivity) |
| **`F7`** | Toggle first-person view |

<details>
<summary>Key runtime settings & stability notes</summary>

**Launcher flags:** `.\launch.exe` (normal start), `.\launch.exe --profile` (pass telemetry), `.\launch.exe --benchmark`.

| Setting | File / Menu | Default | Description |
| :--- | :--- | :---: | :--- |
| **`panel_corner`** | `options.ini` / `F10` / `F9` / `GameSetup` | `top-left` | 8 placements: `top-left/center/right`, `left-center`, `right-center`, `bottom-left/center/right` |
| **`panel_opacity`** | `options.ini` / `F10` / `GameSetup` | `75` | Translucent glass card opacity (`0`, `25`, `50`, `75`, `85`, `100`) |
| **`upscaler`** | `settings.ini` / `F10` / `GameSetup` | Vendor auto | `dlss` (NVIDIA), `fsr` (`3.1.6` / `4-int8` / `4`), `xess` (Intel XeSS `2.0.2`), or `off` |
| **`frame_generator`** | `settings.ini` / `F10` / `GameSetup` | Vendor auto | `dlss` (RTX 40/50), `fsr`, or `xess` (`runner\bin\xess\`) |
| **`xess_fg`** | `options.ini` / `GameSetup` | `off` | Intel XeSS Frame Generation multiplier (`off`, `2`, `3`, `4`) |
| **`fsr_version` / `fsr_fg_version`** | `options.ini` / `GameSetup` | `default` | `default` (FSR 4 on RDNA 4, `3.1.6` on RDNA 1–3.5 & APUs), `3.1.6`, `4-int8` (`runner\bin\fsr4-int8\`), or `4` |
| **`amd_fast_fp`** | `options.ini` | `default` | AMD RDNA fast FP (`default`/`0` = safe `0x19`, `1` = opt-in `0x1f`) |
| **`tlas_fast_build`** | `options.ini` | `off` | Optional fast TLAS ray-tracing build mode |
| **`gpu_pacer`** | `options.ini` | `off` | Optional title-frame GPU pacer when Anti-Lag 2 & FG are off |
| **`ace_compute` / `fence_wait`** | `options.ini` / `F9` | `default` | Hardware ACE compute queue & blocking `WaitOnAddress` fence wait |
| **`recording_threads`** | `options.ini` / `F9` / `GameSetup` | `default` | `default` (`8T-SQ`), `5` (with async compute), `6`, `7`, or `8` |
| **`safeguards`** | `options.ini` / `GameSetup` | `on` | WDDM VRAM/RAM startup clamp and live watchdog (skips VRAM downgrades when dedicated VRAM has headroom) |

**Stability notes (verified on AMD Strix Halo / Radeon 8060S):**
- Keep `fsr_version = default` (or `3.1.6` on RDNA 1–3.5 APUs) to avoid slow FP8 fallback.
- Keep `fg_proxy = off` (prevents alternating black frames with 2x FG) and `antilag2 = off` (prevents GPU hangs).
- Keep `global_illumination_quality` at `medium` or `high` (`low` causes lighting flicker).
- Keep `alias_share = off` on `>= 8 GB` discrete & `>= 24 GB` UMA systems and `uma_zerocopy = off`.
- Never enable `vrs_enabled = on` or bulk-enable untested settings in `settings.ini`.

</details>

---

## Build from source

**Prerequisites:** Windows 11 x64, Rust toolchain from `rust-toolchain.toml`, VS 2022 C++ Build Tools (MSVC), and Windows 10/11 SDK (`dxc.exe`).

```powershell
# 1. Runtime + 97 HLSL shader overrides
cargo build --offline --locked --release -p emu-xbox
Copy-Item target\release\emu-xbox.exe ..\installed\runner\bin\emu-xbox.exe -Force
Copy-Item target\shader-replace\* ..\installed\runner\bin\shader-replace\ -Force

# 2. Standalone tools
$flags = "--edition","2024","-C","opt-level=3","-C","target-cpu=x86-64-v3","-C","strip=symbols","-C","link-arg=/DEBUG:NONE","-D","warnings"
New-Item -ItemType Directory -Path target\installer -Force | Out-Null
rustc @flags launcher\main.rs    -o ..\installed\launch.exe
rustc @flags benchmark\main.rs   -o ..\installed\benchmark.exe
rustc @flags gamesetup\main.rs   -o ..\installed\GameSetup.exe
rustc @flags uninstaller\main.rs -o ..\installed\uninstall.exe
rustc @flags installer\main.rs   -o target\installer\EMU-XBOX-Setup.exe

# 3. Assemble a source portable folder (auto-configures on first launch)
powershell -ExecutionPolicy Bypass -File .\tools\make-portable.ps1

# 4. Package installer, portable ZIP & SHA-256 checksums
powershell -ExecutionPolicy Bypass -File .\tools\package-release.ps1 -Version v0.0.1
```

---

## License

Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).
