# TEQUILA

**Direct-UMA Xbox Series compatibility runtime engineered for AMD Strix Halo APUs (RDNA 3.5 / `gfx1151`, Zen 5, unified LPDDR5X memory) and AMD Radeon GPUs on Windows 11.**

Built on top of **[larp-amd](https://github.com/iceboerg00/larp-amd)** (`amd-4.6.1`) and **[larpcity/larp](https://git.larpcity.xyz/larpcity/larp)** (`amd-v1.3.1`), developed and benchmarked on **AMD Ryzen AI Max+ 392 + Radeon 8060S (40 CUs, 32 GB Unified LPDDR5X, Windows 11, Adrenalin 26.11+)**.

> **Disclaimer:** **This repository, its installer, and its releases contain zero game files, game code, or copyrighted assets.** You must supply your own legally obtained files. TEQUILA is an independent open-source project (`GPL-3.0-or-later`) and is not affiliated with or endorsed by any game developer or publisher.

**[Download TEQUILA Release](https://github.com/neon-agi/tequila/releases)** — includes the native **`TEQUILA-Setup.exe`** installer, zero-dependency **`launch.exe`**, **`runner\bin\larp.exe`** (`znver5`), 88 compiled SM 6.6 RDNA 3.5 HLSL overrides, and verified 4K / 1440p / 1080p presets.

---

## Quick Start (`TEQUILA-Setup.exe`)

### Requirements
- **OS:** Windows 11 x64
- **Hardware:** AMD Strix Halo APU (Ryzen AI Max / Max+ with Radeon 8060S / 8050S, 32 GB+ unified RAM) or AMD RDNA 3 / 3.5 / 4 GPU
- **Driver:** AMD Software: Adrenalin Edition **26.11+**

### Guided Install (Recommended)
1. Download and extract **`TEQUILA-v2.11.3-windows-amd.zip`** from [Releases](https://github.com/neon-agi/tequila/releases).
2. Double-click **`TEQUILA-Setup.exe`** (native zero-dependency Windows GUI wizard):
   - **Auto-detects your GPU, L1/L0 VRAM, and Strix Halo UMA carveout** via DXGI and recommends the optimal preset.
   - **Links your existing game folder without copying 100+ GB** (writes the path to `runner\game_dir.txt`, or automatically uses `game\game_scarlett_master.exe` if placed inside the install folder).
   - **Selects a verified preset:** `4K Quality (PortWatch Lab)`, `1440p Quality`, `1440p Performance`, `1080p Balanced`, or `Keep Existing settings.ini` (for upgrades).
   - **Upgrade-safe:** Never overwrites `runner\data\7952987A\storage` saves or your warm `runner\cache\` shader cache; backs up `settings.ini` to `settings.ini.bak` when switching presets.
   - Optionally creates Desktop and Start Menu shortcuts.
3. Launch via **`launch.exe`** (or your **TEQUILA** shortcut).
   - **First launch:** Shaders and pipelines compile once for your GPU (~10–25 min; progress is displayed on screen). Every launch afterward boots in **`~8.5 seconds`** (`107,594` warm pipelines).

### Unattended CLI Install (Power Users)
```powershell
# Probe hardware & recommended preset
.\TEQUILA-Setup.exe --probe

# Install with zero-copy game link & 4K Quality PortWatch preset
.\TEQUILA-Setup.exe --install-dir "D:\Games\TEQUILA" --game-dir "D:\Games\MyTitle\game" --preset 4k-quality
```

### Launcher Flags (`launch.exe`)
Double-clicking **`launch.exe`** starts **Xbox Series X** mode with `-skipToIIS` (no console window flash, strict self-contained `runner\` directory). Optional CLI flags:
```powershell
.\launch.exe --series-s   # Launch as Xbox Series S (auto-keeps GI >= medium)
.\launch.exe --profile    # Enable LARP_CARD_TIMES=1 GPU/CPU pass telemetry in runner\logs\play.log
.\launch.exe --intro      # Keep the intro video
```

### In-Game Hotkeys & Controls
- **`F9`** — Toggle **TEQUILA** performance overlay (FPS, frame-time graph, RAM, VRAM pools, version).
- **`F10`** — Open **TEQUILA Settings** menu (live upscaler mode, FSR 2x Frame Gen, sharpening, shadows/GI, and the live **Controls** tab with configurable **Right-Stick keyboard keys** `I/K/J/L`, `Mouse1`–`Mouse5` bindings, and `Classic` / `Modern` / `Custom` profiles saved to `runner\controls.ini`).
- **`F6`** — Toggle native 1:1 mouse camera capture (`[` / `]` adjust sensitivity; world-map cursor/drag/scroll zoom, keyboard driving, and live auto-switching KB+M / PlayStation / Xbox button prompts enabled out of the box).
- **`F7`** — Toggle first-person view.

---

## Verified Benchmarks (Ryzen AI Max+ 392 · Radeon 8060S · 32 GB Unified RAM)

All runs measured on Xbox Series X mode, **FSR 3.1.6**, **GI Medium**, curated Strix Halo trims, **`tearing=true` VRR**, **Frame Generation Off** (unless noted), across matched draw-count buckets from `runner\logs\play.log`:

### 1. PortWatch Lab 4K Quality (`2560×1440 → 3840×2160`, FG Off, 16 GB BIOS UMA `L1`)

| Draw Bucket | `v2.4.2` Baseline | `v2.9.1` | **`v2.10.1` (TEQUILA)** | Highlights |
| :--- | :---: | :---: | :---: | :--- |
| **`<3,000` draws** | `24.2 fps` (`25.4` pk) | `28.16 fps` (`30.9` pk) | **`25.4–30.9 fps`** *(scene-dep.)* | Up to **`30.3–32.2 fps`** sustained native 4K Quality (`1.3–2.0 ms` CPU prep) |
| **`3,000–5,500` draws** | `22.1 fps` (`45.0 ms` med) | `23.96 fps` (`41.1 ms` med, `4.79 ms` jit) | **`23.95 fps` (`26.8` pk, `39.0 ms` med)** | **`-6.0 ms` median vs `v2.4.2`**, **`-51%` median jitter** (`2.34 ms`), **`61.1 ms` p99** |
| **`5,500–7,500` City Driving** | `20.6 fps` (`61.9 ms` p99) | `20.52 fps` (`95.1 ms` p99) | **`21.02–21.61 fps` (`23.9` pk)** | **`-9.1 ms` tighter p99**, **`-24%` CPU prep** (`4.84 ms`) |
| **`7,500–10,000` Dense City** | `18.5–19.8 fps` | `20.01 fps` (`103.5 ms` p99) | **`20.28 fps` steady (`22.0` pk)** | **`95.7 ms` steady p99** (`0.6 / 2.7 ms` jitter @ `8k` warm) |
| **`10,000–11,744` Ultra-Dense** | `18.5 fps` | `16.03 fps` (`124.0 ms` p99, `18.7 ms` prep) | **`18.06 fps` (`19.6` pk, `75.0 ms` p99)** | **`+2.03 fps`**, **`-49.0 ms` p99**, **`-78%` CPU prep** (`0.16 ms/1k` steady!) |
| **Memory Footprint** | `7.5–9.4 GB` RAM / `11.3 GB` `L1` | `7.55 GB` RAM / `10.9 GB` `L1` | **`7.68–7.93 GB` settled RAM** / **`9.8–11.2 GB` `L1`** | **`100%` inside `16.2 GB` `L1`** (`L0 = 0 MB`, `5+ GB` headroom), `8.5 s` warm boot |

*Additional verified 4K modes (16 GB UMA):* **4K Performance** (`1920×1088 → 3840×2160`): **`26.1–26.8 fps` native** / **`45.4–45.9 fps` with FSR 3.1.6 `2x FG`**. **4K Ultra Performance** (`1280×720 → 3840×2160`): **`31.1–38.2 fps` native**.

### 2. 1440p & 1080p Benchmarks (Native FG Off / `2x FG`)
- **1440p FSR Quality (`1712×960 → 2560×1440`):** **`32.2–37.5 fps`** @ `3k–5.5k`, **`30.5–33.5 fps`** @ `5.5k–7.5k`, **`27.8–31.6 fps`** @ `7.5k–12.5k` ultra-dense downtown (`9.0–9.2 GB` `dxgi L1`); **`55+ fps` with `2x FG`**.
- **1440p FSR Performance (`1280×720 → 2560×1440`):** **`35.7–39.5+ fps`** (`8.0–8.1 GB` `dxgi L1`).
- **1080p FSR Balanced (`1120×624 → 1920×1080`):** **`35.4 fps`** (`44.5` pk) @ `3k–5.5k`, **`33.5 fps`** @ `8k` / **`31.1 fps`** @ `10.1k`.

---

## BIOS UMA Memory Guide (32 GB Strix Halo Systems)

TEQUILA automatically scales its memory caps and geometry placement (`cardmem::uma_budget_cap` + `sparse.rs`) for both **8 GB** and **16 GB** BIOS UMA carveouts:

- **Targeting 4K Quality (PortWatch Lab):** Set BIOS UMA Frame Buffer to **`16 GB`** (`16,206 MB` `L1` + `16 GB` Windows OS RAM).
  - Keeps the entire `9.8–11.2 GB` 4K working set **100% inside dedicated `L1` (`L0 = 0 MB`)**.
  - Unlocks whole-VRAM committed streamed geometry (`>= 14 GiB` threshold), eliminating sparse `UpdateTileMappings` queue stalls and dropping process RAM by **`-4.2 to -5.4 GB`** (`7.55–7.93 GB` settled).
  - *Tip:* Close heavy background browsers/IDEs when running on `16 GB` OS RAM.
- **Targeting 1080p / 1440p (Multitasking Friendly):** **`8 GB`** BIOS UMA (`8,014 MB` `L1` + `24 GB` OS RAM) works cleanly (`~8.0–9.2 GB` `L1` with `kept_mips_mb = 512`).

---

## TEQUILA Architecture & Optimizations (`v2.0.0` → `v2.11.0`)

### 1. Direct Strix Halo UMA Memory Engine
- **Lock-Free Parallel Direct `GPU_UPLOAD` Fed Graphics Heap (`LARP_UMA_DIRECT_HEAP=1`):** Maps the `174 MB` fed heap persistently for all 12 Zen 5 cores (`_mm_sfence()`), eliminating ~11,457 `CopyBufferRegion`s/frame and cutting copy-queue GPU stalls by **`-92%`**.
- **`CUSTOM WRITE_BACK L0` + Zen 5 AVX-512 Diff-Copy (`LARP_UMA_DIRECT_BUFOBJ=1`, `LARP_UMA_DIRECT_TAKEN=1`):** Scans `bufobj` and `taken` ring updates with `WriteWatch` dirty-page skip + 512-bit AVX-512 masked diff-copy, proving **95%–99.8% of copy traffic was unchanged bytes** (`7.79 → 0.10–0.40 MB/frame` written, `0` copy-queue transfers).
- **Zero-Slack UMA Pools & `wcheap` Decommit:** Segregates sparse tiles into `Kind::CardTiles` (`8 MiB`), packs small copies into `256 KiB` `copyheaps` (kept ON even at 16 GB `L1` for `~1.1 GB` RAM savings), and early-decommits unused `wcheap` CPU pages (`274 MB` saved, `0` faults).

### 2. Whole-Game RDNA 3.5 Shader Translator & 88 Curated SM 6.6 Overrides
- **AMD RDNA Native Fast Lowering (`LARP_AMD_FAST_LOWER=1`):** Emits hardware `legacyF32ToF16` (1 op vs 42), native `FMax`/`FMin`/`Frc`, and NaN-safe constant `legacy_mul` across all 19,068 shaders while preserving exact `var × var` `legacy_mul` and `med3` (zero night-sky square artifacts).
- **Post-Dominator Entry Hoist + Wave-Uniform Loop-Preheader LICM:** Hoists uniform CBVs, root-table reads, and `createHandleFromHeap` into loop preheaders *behind* early-out branches (`postdom_of_entry`), eliminating speculative VGPR bloat across all 688 dynamic-culled mesh pipelines (`SetMeshOutputCounts` + `if (out_v == 0) return;`), `dwordx4` load coalescing, 2-bit `t252` shift packing, and AMD user-SGPR root signatures.
- **Hand-Tuned 4K RDNA 3.5 SM 6.6 HLSL Overrides (`88` usable, `refused = 0`, `keep-translation-views`):**
  - `456f02b52910aabc` (4K DoF/post `#1` pass): pre-depth & post-CoC `return float4(0,0,0,0)` early-outs keeping `DB_SHADER_CONTROL.KILL_ENABLE = 0` for RDNA 3.5 RB+ hardware zero-alpha destination-read skip.
  - `fd46520032208bed` (Auto-exposure histogram CS): `[WaveSize(64)]`, hoists redundant `TextureLoad`s, 72 corner-matrix ops, and `raw_exp.Load` out of the `64×` (`8×8`) inner loop (`1×` vs `64×`).
  - `7c649c422f6208e4` (4K final output PS): drops `t253` root SRV (`1 → 0`), scalarizes 243 uniform values via `WaveReadLaneFirst`, cuts heap handles (`32 → 27`) and raw loads (`88 → 78`).
  - All 65 RT compute shaders upgraded with `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES`, `float16_t` math, and `Load4` vectorization.

### 3. Submission, RT, PSO Retention & Frame Pacing Pipeline
- **RT Fast Dynamic BLAS & Barrier Coalescing (`LARP_OPT_RT_FAST_DYNAMIC_BLAS=1`):** Upgrades dynamic non-compacted BLASes to `PREFER_FAST_BUILD` and coalesces pre-TLAS/transition barriers (`0.58–1.05 ms` total RT builds).
- **Graphics Submission Coalescing (`LARP_OPT_COALESCE_PARTS=1`, `LARP_OPT_COALESCE_EXEC=1`):** Merges cut submission parts and texture/mip pre-lists (`no wait put on the queue` cut `-38%` to `-68%`).
- **Multi-District Warm PSO Retention (`DRAWN_CAP = 12,000`, `DRAWN_AGE = 128` sessions):** Keeps visited city districts' graphics PSOs warm across launches instead of aging them out after 10 sessions (`-78%` dense-city CPU `preparing`).
- **GPU-Completion Present Pacing (`LARP_OPT_PACE_PRESENT=1`) & Blocking `FLIP` Even-Pacing:** Submits 100% of Frame `N` + backbuffer copy to D3D12 first (zero GPU bubble), then waits on `LINE_LANDED` for Frame `N-1`'s flight before flipping `Present` (`-51%` median jitter at `3k–5.5k`, `-6` to `-9 ms` tighter p99).

---

## Verified Strix Halo Stability Rules
- Keep **`fsr_version = 3.1.6`** in `runner\options.ini` (FSR 4 triggers slow FP8 fallback on RDNA 3.5).
- Keep **`fg_proxy = off`** and **`antilag2 = off`** (prevents alternating black frames with 2x FG and `0x887A0006` hangs).
- Keep **`global_illumination_quality`** at **`medium`** or **`high`** (`low` causes RTGI object flickering).
- Keep **`LARP_ALIAS_SHARE=0`** (prevents night-time neon-blue edge halos on RDNA 3.5) and **`uma_zerocopy = off`**.
- Never enable **`vrs_enabled = on`** or bulk-enable untested settings in `settings.ini`.

---

## Building & Packaging from Source

### Prerequisites
- Windows 11 x64, Rust toolchain (`rust-toolchain.toml`), Visual Studio 2022 C++ Build Tools (MSVC), Windows 10/11 SDK (`dxc.exe`).

### Build Commands (PowerShell)
```powershell
# 1. Build TEQUILA runtime (Zen 5 optimized, compiles all 88 HLSL overrides via dxc)
cargo build --offline --locked --release -p larp
Copy-Item target\release\larp.exe ..\runner\bin\larp.exe -Force
Copy-Item target\shader-replace\* ..\runner\bin\shader-replace\ -Recurse -Force

# 2. Build native launcher (launch.exe) & zero-dependency installer (TEQUILA-Setup.exe)
rustc --edition 2024 -C opt-level=3 -C target-cpu=znver5 -C strip=symbols -D warnings launcher\main.rs -o ..\launch.exe
rustc --edition 2024 -C opt-level=3 -C strip=symbols -D warnings installer\main.rs -o ..\TEQUILA-Setup.exe

# 3. Package clean distributable ZIP (zero game files, saves, logs, or caches)
powershell -ExecutionPolicy Bypass -File .\tools\package-release.ps1 -Version v2.10.1
```

---

## Credits & License
- Upstream compatibility layer: **[larpcity/larp](https://git.larpcity.xyz/larpcity/larp)** and **[iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd)**.
- TEQUILA Strix Halo Direct-UMA engine, RDNA 3.5 shader overrides, pacing, launcher, and native installer: **[neon-agi/tequila](https://github.com/neon-agi/tequila)**.
- Licensed under **GNU General Public License v3.0 or later (`GPL-3.0-or-later`)**. See [LICENSE](LICENSE).
