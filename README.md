# TEQUILA

**A Direct-UMA Xbox Series compatibility runtime for AMD Strix Halo APUs, handhelds (ROG Ally / Ally X, Legion Go) and Radeon RDNA 2 / 3 / 3.5 / 4 GPUs on Windows 11.**

Developed and benchmarked on **Ryzen AI Max+ 392 · Radeon 8060S (40 CUs) · 32 GB unified LPDDR5X · Adrenalin 26.11+**.

> **Disclaimer:** this repository, its installer and its releases contain **no game files, game code or copyrighted assets**. You must supply your own legally obtained files. TEQUILA is an independent open-source project (`GPL-3.0-or-later`) and is not affiliated with or endorsed by any game developer or publisher.

**[⬇ Download the latest release](https://github.com/neon-agi/tequila/releases)** (`v2.13.0`): a standalone installer (`TEQUILA-v2.13.0-Setup.exe`) or a portable ZIP (`TEQUILA-v2.13.0-portable-windows-amd.zip`).

**Contents:** [Quick start](#quick-start) · [Which preset?](#which-preset-should-i-use) · [Controls](#launcher-flags--hotkeys) · [Benchmarks](#benchmarks) · [BIOS UMA guide](#bios-uma-memory-guide-32-gb-strix-halo) · [How it works](#how-it-works) · [Stability rules](#stability-rules) · [Build](#build-from-source)

---

## Quick start

### Requirements

| | |
| :-- | :-- |
| **OS** | Windows 11 x64 |
| **CPU** | x86-64-v3 (`AVX2`): AMD Zen 2–5 or Intel Core. AVX-512 is used automatically on Zen 4 / 5 |
| **GPU** | DirectX 12 Ultimate with Ray Tracing Tier 1.1: `6 GB+` VRAM, or a `16 GB+` unified-memory APU |
| **Driver** | AMD Adrenalin **26.11+** (or the current OEM driver for ROG Ally / RDNA 3+ handhelds) |

### Option 1: Installer (recommended)

1. Download **`TEQUILA-v2.13.0-Setup.exe`** from [Releases](https://github.com/neon-agi/tequila/releases) and run it.
2. The installer will:
   - detect your GPU, VRAM and RAM (UMA or discrete) and pick the matching preset;
   - link your existing game folder **without copying 100+ GB** (path stored in `runner\game_dir.txt`, or it uses `game\game_scarlett_master.exe` if you put the game there);
   - install **`GameSetup.exe`** (change preset, resolution, FSR, frame generation, memory limits, shadows, controls) and **`uninstall.exe`** (removes TEQUILA, never touches `game\`);
   - keep your saves (`runner\data\7952987A\storage`) and shader cache (`runner\cache\`) on upgrades, and back up `settings.ini` to `settings.ini.bak` when you switch presets.
3. Start the game with **`launch.exe`** (or **Save & Launch** in `GameSetup.exe`).

> **First launch:** shaders compile once for your GPU (about 10–25 minutes, progress shown on screen). Every launch after that boots in roughly **8 seconds** (`102,664` warm pipelines).

### Option 2: Portable ZIP

1. Extract `TEQUILA-v2.13.0-portable-windows-amd.zip` anywhere (for example `D:\Games\TEQUILA\`).
2. Run `GameSetup.exe`, choose your game folder and preset (or edit `runner\game_dir.txt` by hand).
3. Run `launch.exe`.

*Upgrading a portable install: overwrite only `launch.exe`, `GameSetup.exe`, `uninstall.exe`, `presets\` and `runner\bin\`. Keep `runner\cache\`, `runner\data\` and `runner\options.ini`.*

### Unattended install

```powershell
# Show detected hardware tier and recommended preset
.\TEQUILA-v2.13.0-Setup.exe --probe

# Install with a zero-copy game link and a preset (uma-auto, 6gb, 8gb, 8gb-quality, 12gb, 16gb, 4k)
.\TEQUILA-v2.13.0-Setup.exe --install-dir "D:\Games\TEQUILA" --game-dir "D:\Games\MyTitle\game" --preset uma-auto
```

---

## Which preset should I use?

Fixed presets strictly enforce both their VRAM and RAM limits (verify live in the **`F9`** overlay). **UMA Auto** unlocks the full unified memory pool on APUs and handhelds even when the BIOS VRAM is left on `Auto` (512 MB).

| Hardware | BIOS VRAM | Preset in `GameSetup.exe` | What you get |
| :-- | :-- | :-- | :-- |
| **Strix Halo** (Ryzen AI Max / Max+ 385–395, 32–128 GB) | `Auto`, `8 GB` or `16 GB` (`16 GB` for dedicated 4K) | **UMA Auto** (or `16 GB` / `16 GB 4K` to cap) | 1440p or 4K FSR 3.1.6 Quality; unlocks a `15 GiB` GPU pool, the full `6,236 MB` Series X streaming budget and `1.5–2 GB` of kept mips |
| **ROG Ally**, Legion Go, Ryzen 7840U / 8840U (16 GB) | `Auto` (or `6 GB`; avoid a static `8 GB`) | **UMA Auto** (or `6 GB / 12 GB RAM`) | Series S mode, `6.5 GiB` pool. At 25–30 W run 1080p FSR Performance or 720p Balanced plus `2x FG` for about 40–55 fps |
| **ROG Ally X**, Z2 Extreme, HX 370 (24–32 GB) | `Auto` or `8 GB` | **UMA Auto** (or `8 GB / 16 GB RAM`) | Series X mode, `10.5 GiB` pool, `4,096 MB` streaming, 1080p FSR Balanced / Performance |
| **6 GB discrete** (RX 6600M, RX 5600 XT, RTX 2060 / 3060 / 4050 Laptop) | n/a | **6 GB VRAM / 12 GB RAM** | 1080p FSR Performance, Series S, `-1` mip |
| **8 GB discrete** (RX 6600 / 6650 XT, RX 7600, RX 9060, RTX 3060 Ti / 3070 / 4060) | n/a | **8 GB / 16 GB RAM** (Balanced or Quality) | 1080p FSR Balanced (`-1` mip) or Quality (full mips), Series X |
| **12 GB discrete** (RX 6700 XT, RX 7700 XT, RTX 3060 12 GB / 4070) | n/a | **12 GB / 16 GB RAM** | 1440p FSR Performance / Balanced, Series X, full mips |
| **16 GB+ discrete** (RX 6800–6900 XT, RX 7800 XT–7900 XTX, RX 9070 / XT, RTX 4080 / 4090) | n/a | **16 GB / 32 GB RAM** or **16 GB 4K** | 1440p or 4K FSR Quality, high shadows and grass, whole-VRAM geometry |

> **4 GB GPUs** (and handhelds without Ray Tracing Tier 1.1, such as the Steam Deck) are below the minimum. Ray tracing structures, sparse geometry, render targets and descriptor heaps need about `3.6 GB` of non-spillable VRAM.

---

## Launcher flags & hotkeys

```powershell
.\launch.exe                # Xbox Series X mode (-skipToIIS)
.\launch.exe --series-s     # Xbox Series S (keeps GI at medium or higher)
.\launch.exe --profile      # GPU/CPU pass telemetry in runner\logs\play.log
.\launch.exe --intro        # keep the intro video
```

| Key | Action |
| :-- | :-- |
| **`F9`** | Performance overlay: FPS, frame-time graph, RAM / VRAM pools, version |
| **`F10`** | Settings menu: upscaler, FSR `2x` frame generation, sharpening, shadows / GI, and the live **Controls** tab (right-stick keys `I/K/J/L`, `Mouse1`–`Mouse5`, Classic / Modern / Custom profiles saved to `runner\controls.ini`) |
| **`F6`** | Capture / release the 1:1 mouse camera (`[` / `]` change sensitivity) |
| **`F7`** | Toggle first-person view |

World-map mouse pan and zoom, keyboard driving, and auto-switching KB+M / PlayStation / Xbox button prompts are on by default.

---

## Benchmarks

**Setup:** Ryzen AI Max+ 392 · Radeon 8060S · `16 GB` BIOS UMA (`16,206 MB` dedicated `L1`) · Xbox Series X mode · **FSR 3.1.6 Quality** · GI Medium · VRR `tearing=true` · **frame generation off** unless stated. Results come from `runner\logs\play.log`, grouped by draw calls per frame so scenes of equal complexity are compared.

| Resolution | Internal → Output | Release tested |
| :-- | :-- | :-- |
| **1080p** | `1280×720 → 1920×1080` | `v2.11.3` |
| **1440p** | `1712×960 → 2560×1440` | `v2.12.0` (2 h 26 m endurance run, high shadows / grass) |
| **4K** | `2560×1440 → 3840×2160` | `v2.10.1` |

### Frame rate and 99th-percentile frame time (higher fps is better; lower p99 is better)

| Scene (draws / frame) | 1080p | 1440p | 4K |
| :-- | :--: | :--: | :--: |
| **Light** (3,000–5,500) | **42.2 fps** · 31.0 ms | **35.7 fps** · 32.2 ms | **24.0 fps** · 61.1 ms |
| **City driving** (5,500–7,500) | **38.1 fps** · 31.0 ms | **32.5 fps** · 34.8 ms | **21.0–21.6 fps** · n/a |
| **Dense city** (7,500–10,000) | **33.4 fps** · 34.6 ms | **29.6 fps** · 39.1 ms | **20.3 fps** · 95.7 ms |
| **Ultra-dense** (10,000+) | **30.6 fps** · 39.0 ms | **27.2 fps** · 40.8 ms | **18.1 fps** · 75.0 ms |
| **Frame generation `2x`** | **74.9–87.1 fps** | **57.5 fps** | n/a |

### Smoothness and memory

| | 1080p | 1440p | 4K |
| :-- | :--: | :--: | :--: |
| **Frame-time jitter**, median / p95 (light scene) | 1.08 / 4.16 ms | 1.00 / 3.50 ms | 2.34 ms median |
| **CPU draw prep**, ms per 1k draws | 0.23–0.29 | 0.31 | 0.16 |
| **Process RAM** | 8.2–9.4 GB | 5.5 GB median | 7.7–7.9 GB |
| **GPU memory in `L1`** | 8.5–9.1 GB | 12.1 GB median | 9.8–11.2 GB |
| **Spill into shared `L0`** | 0 MB | 0 MB | 0 MB |

Everything fits inside the `16.2 GB` dedicated pool, and a warm boot takes about 8.5 seconds. At 1440p, `84.1%` of 1-second windows stayed under 45 ms, with `1,993 MB` of mips kept resident.

### Improvement over earlier baselines

| Resolution | Light scene fps | p99 frame time |
| :-- | :--: | :--: |
| **1080p** (vs `amd-4.6`) | **+30.8%** (32.4 → 42.2) | `-12.6 ms` (light scene) |
| **1440p** (vs `v2.4.1`) | **+10.9%** (32.2 → 35.7) | `-10.8 ms` (light), `-8.5 ms` (dense) |
| **4K** (vs `v2.4.2`) | **+8.4%** (22.1 → 24.0) | `-9.1 ms` (city driving), `-49 ms` (ultra-dense) |

---

## BIOS UMA memory guide (32 GB Strix Halo)

TEQUILA works with `Auto` (512 MB), `8 GB` and `16 GB` BIOS UMA carveouts.

- **No BIOS change (`Auto`):** pick **UMA Auto** in `GameSetup.exe`. TEQUILA detects total unified RAM (32 GB → up to `15 GiB`, 64 GB+ → up to `20 GiB`) and unlocks the GPU budget, full Series X streaming, `1.5–2 GB` of kept mips, hot `.dxil` and whole-buffer geometry.
- **Dedicated 4K:** set UMA to **`16 GB`** so the whole `9.8–11.2 GB` working set stays inside dedicated `L1`. Close heavy browsers and IDEs, since Windows keeps only 16 GB of RAM.
- **1080p / 1440p with multitasking:** `Auto` or `8 GB` UMA leaves 24+ GB to Windows while `UMA Auto` keeps shaders and geometry resident.

---

## How it works

### Direct Strix Halo UMA memory engine
- **Parallel direct `GPU_UPLOAD` heap** (`TEQUILA_UMA_DIRECT_HEAP=1`): a persistently mapped `174 MB` fed heap written by all 12 Zen 5 cores removes about 11,457 `CopyBufferRegion` calls per frame and cuts copy-queue stalls by `92%`.
- **AVX-512 diff-copy on `WRITE_BACK L0`** (`TEQUILA_UMA_DIRECT_BUFOBJ=1`, `TEQUILA_UMA_DIRECT_TAKEN=1`): dirty-page tracking plus masked diff-copy shows `95–99.8%` of copy traffic was unchanged bytes (`7.79 → 0.10–0.40 MB` per frame).
- **Zero-slack pools:** sparse tiles in `8 MiB` card tiles, small copies packed into `256 KiB` copy heaps (about `1.1 GB` RAM saved), unused write-combined pages decommitted early (`274 MB` saved).

### RDNA 3.5 shader translator and 88 curated SM 6.6 overrides
- **Native fast lowering** (`TEQUILA_AMD_FAST_LOWER=1`): hardware `legacyF32ToF16` (1 op instead of 42), native `FMax` / `FMin` / `Frc`, NaN-safe constant `legacy_mul` across all 19,068 shaders, while `var × var` `legacy_mul` and `med3` stay exact (no night-sky square artifacts).
- **Entry hoisting and loop-preheader LICM:** uniform CBV and root-table reads move behind early-out branches, which removes VGPR bloat in all 688 culled mesh pipelines. Also: `dwordx4` load coalescing, 2-bit `t252` shift packing, AMD user-SGPR root signatures.
- **Hand-tuned 4K overrides** (`88` usable, `refused = 0`): DoF / post early-outs for zero-alpha skipping, a wave-size-64 auto-exposure histogram that does `1×` instead of `64×` redundant loads, a final-output pass with 243 values scalarized via `WaveReadLaneFirst`, and all 65 ray-tracing compute shaders upgraded to `float16_t` math and `Load4`.

### Submission, ray tracing and frame pacing
- **Fast dynamic BLAS and barrier coalescing** (`TEQUILA_OPT_RT_FAST_DYNAMIC_BLAS=1`): total RT builds take `0.58–1.05 ms`.
- **Submission coalescing** (`TEQUILA_OPT_COALESCE_PARTS=1`, `TEQUILA_OPT_COALESCE_EXEC=1`): queue-wait cuts of `38–68%`.
- **Warm PSO retention** (`DRAWN_CAP = 32,000`, `DRAWN_AGE = 512`): all character-bake pixel shaders and up to 32,000 graphics PSOs are built at startup, so visited districts stay hitch-free.
- **GPU-completion present pacing** (`TEQUILA_OPT_PACE_PRESENT=1`): frame `N` is submitted first, then `Present` waits on frame `N-1`, giving `-51%` median jitter and `6–9 ms` tighter p99.
- **Startup and memory:** tiered `.dxil` purge, `2,048 MB` kept-mip cache inside `16 GB` `L1`, about 100,000 skipped `CreateRootSignature` calls on warm boots, and compile workers trimmed from 16 to 5.
- **Overlay and input:** F9 telemetry renders off-present at 2 Hz (no frame spikes); F10 stays focused on AMD essentials plus live controls rebinding.

---

## Stability rules

Verified on Strix Halo (Radeon 8060S):

- Keep **`fsr_version = 3.1.6`** in `runner\options.ini` (FSR 4 falls back to slow FP8 on RDNA 3.5).
- Keep **`fg_proxy = off`** (alternating black frames with 2x FG) and **`antilag2 = off`** (`0x887A0006` hangs).
- Keep **`global_illumination_quality`** at `medium` or `high` (`low` makes RTGI objects flicker).
- Keep **`TEQUILA_ALIAS_SHARE=0`** (blue edge halos at night) and **`uma_zerocopy = off`**.
- Never enable **`vrs_enabled = on`** or bulk-enable untested settings in `settings.ini`.

---

## Build from source

**Prerequisites:** Windows 11 x64, the Rust toolchain from `rust-toolchain.toml`, Visual Studio 2022 C++ Build Tools (MSVC) and a Windows 10/11 SDK (`dxc.exe`).

```powershell
# 1. Runtime (portable x86-64-v3 + runtime AVX-512; compiles the 88 HLSL overrides via dxc)
cargo build --offline --locked --release -p tequila
Copy-Item target\release\tequila.exe ..\runner\bin\tequila.exe -Force
Copy-Item target\shader-replace\* ..\runner\bin\shader-replace\ -Recurse -Force

# 2. Launcher, configurator, uninstaller, installer
$flags = "--edition","2024","-C","opt-level=3","-C","target-cpu=x86-64-v3","-C","strip=symbols","-C","link-arg=/DEBUG:NONE","-D","warnings"
rustc @flags launcher\main.rs    -o ..\launch.exe
rustc @flags gamesetup\main.rs   -o ..\GameSetup.exe
rustc @flags uninstaller\main.rs -o ..\uninstall.exe
rustc @flags installer\main.rs   -o ..\TEQUILA-Setup.exe

# 3. Package the installer, portable ZIP and SHA-256 checksums
powershell -ExecutionPolicy Bypass -File .\tools\package-release.ps1 -Version v2.13.0
```

---

## Credits & license

- TEQUILA Strix Halo Direct-UMA engine, RDNA 3.5 shader overrides, pacing, launcher and installer: **[neon-agi/tequila](https://github.com/neon-agi/tequila)**.
- Inspired by compatibility layers such as [Proton](https://github.com/ValveSoftware/Proton) and [FEX](https://github.com/FEX-Emu/FEX).
- Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).
