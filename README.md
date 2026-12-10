# larp-strixhalo

A fork of **[larp-amd](https://github.com/iceboerg00/larp-amd)** (`amd-4.6.1`) optimized specifically for **AMD Strix Halo APUs** (RDNA 3.5 / `gfx1151`, unified LPDDR5X memory), built and tested on **AMD Ryzen AI Max+ 392 + Radeon 8060S (40 CUs, 32 GB Unified RAM, Windows 11, Adrenalin 26.11+)**.

> **Disclaimer:** **This repository and its releases contain no game files, code, or assets.** You must supply your own legally obtained files. `larp-strixhalo` is not affiliated with or endorsed by any game developer or publisher.

**[Download Release v2.0.0](https://github.com/neon-agi/larp-strixhalo/releases/tag/v2.0.0)** — ready-to-run Windows x64 package (`launch.exe` + `runner\bin\larp.exe` + tuned Strix Halo presets). **100% compatible with existing `v1.0.0` shader caches (zero shader recompilation).**

---

## What's New in `v2.0.0` — Direct Strix Halo UMA Memory Architecture

Discrete-GPU compatibility layers stage CPU buffer writes into `UPLOAD` arenas and issue thousands of `CopyBufferRegion` DMA commands per frame on D3D12's `COPY` queue, stalling the `GRAPHICS` queue behind cross-queue fence waits. On AMD Strix Halo, CPU and GPU share the same 256-bit unified LPDDR5X bus — hardware-benchmarked on Radeon 8060S at **`195.9 GB/s` (`103.4%` of `DEFAULT`)** for `GPU_UPLOAD` and **`193.9 GB/s` (`102.3%` of `DEFAULT`) / `658.7 GB/s` MALL UAV** for `CUSTOM WRITE_BACK L0`.

`v2.0.0` eliminates discrete-GPU copy-queue staging across all three hot buffer paths on UMA hosts (**`-92%` copy-queue GPU stalls**, **`-37%` CPU `ExecuteCommandLists` & dense-city `preparing` time**, **zero shader-cache invalidation**):

- **Lock-Free Parallel Direct `GPU_UPLOAD` Fed Graphics Heap (`LARP_UMA_DIRECT_HEAP`, default ON on UMA):** Places the `174 MB` fed graphics heap (and its `on_element` views) in a persistently CPU-mapped `D3D12_HEAP_TYPE_GPU_UPLOAD` heap with an `RwLock` for per-frame `cards_own` ranges. All 12 CPU threads copy updates directly in parallel with x86-64 `_mm_sfence()` — eliminating **~11,457 `CopyBufferRegion`s/frame**, `Staging` upload arenas, and `1.7 ms/frame` of global mutex contention (`fed graphics heap = 0.0` on `copy_queue`).
- **Direct `CUSTOM WRITE_BACK L0` + AVX2 Diff-Copy for `bufobj` (`LARP_UMA_DIRECT_BUFOBJ`, default ON on UMA):** Packs small GPU-read-only buffer objects (`<= 192 KiB`) into `256 KiB` `WB L0` slabs and writes updates via 32-byte AVX2 `diff_copy_wb` that **never modifies unchanged bytes** (100% safe even for open-lock ring buffers while the GPU reads earlier slices). Live telemetry shows **99.84% of `bufobj` copy traffic was unchanged bytes** (`18.65 MB/frame` scanned → **`0.03 MB/frame` written**, `buffer objects = 0.0` on `copy_queue`).
- **Direct `GPU_UPLOAD` for Non-Readback `taken` Ring Buffers (`LARP_UMA_DIRECT_TAKEN`, default ON on UMA):** Allocates non-readback `taken` ring buffers via Enhanced Barriers (`CreatePlacedResource2` / `CreateCommittedResource3` with `D3D12_BARRIER_LAYOUT_UNDEFINED`) in `GPU_UPLOAD` and writes `taken_written()` updates directly (`taken buffers = 0.0` on `copy_queue`).
- **Expanded `--profile` Copy-Queue & UMA Telemetry:** `launch.exe --profile` (`LARP_CARD_TIMES=1`) logs per-class `copy_queue` counts/waits alongside direct UMA write statistics.

---

## Core Strix Halo Optimizations (Included Since `v1.0.0`)

### Unified Memory (UMA) & Stability
- **Combined `L1 + L0` UMA VRAM Budgeting:** Detects Strix Halo UMA (`D3D12_FEATURE_ARCHITECTURE1`) and pools dedicated carveout (`L1`) + shared LPDDR5X (`L0`, measured at full `L1` bandwidth on 256-bit Strix Halo) instead of shrinking pools to 8 GB discrete-card defaults.
- **Right-Sized UMA Slabs & Copy Packing:** Shrinks empty D3D12 heap slabs (`64 MiB` Card/Upload, `16 MiB` ReadBack/Shared), places small copies (`<= 192 KiB`) into `256 KiB` `copyheaps` first and medium copies (`256 KiB–1 MiB`) into `4 MiB` UMA `ownedslab` heaps with Enhanced Barriers (`CreatePlacedResource2` / `UNDEFINED`), saving ~1.8–2.0 GB of unified RAM with `0 MB/frame` paging.
- **Night-Time Blue Halo Fix (`LARP_ALIAS_SHARE=0`):** Keeps render-target pool aliasing off on RDNA 3.5 to eliminate neon-blue silhouette edge halos around water/coastlines/characters at night with zero RAM penalty.
- **Dead Shader Container Cleanup:** Frees raw Xbox shader containers after translation once persisted on disk and avoids cloning ~180 MB of already-cached containers on warm starts.
- **Upstream Stability Ports:** Includes `larp-amd 4.6.1` fixes (FSR 2x FG flicker fix, copy-vs-sparse tile race fix, SEH PSO compiler guard, atomic placement budget) plus cherry-picked `v1.3.0-amd` fixes (`mimalloc`, 30-min descriptor table crash guard `#4031`, vertex-range wrap guard `#3546`, 4× faster parallel SSD archive reads `#3951`, WDDM residency priorities).

### Display, GPU & CPU Performance
- **Native 1080p / 1440p Swap Chain & FreeSync / VRR Fix:** Clamps composite swap-chain dimensions so an oversized 4K HUD plane no longer forces a 4K DWM-downscaled swap chain (`tearing=false`) on 1080p/1440p displays — restoring `DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING`, DirectFlip, FreeSync VRR, and fast `CopyResource` presentation.
- **Zen 5 Native Codegen + CPU Recording/Submit Pipeline:** Compiled with `-C target-cpu=znver5`, striped descriptor locks (`LARP_DESCRIPTOR_STRIPES=1`), per-list shadow memo (`LARP_COPY_MEMO=1`), per-thread `texture_at` cache (`LARP_TEXTURE_AT_CACHE=1`), incremental descriptor-stage sweeping, fixed-state & dirty-span root-constant caching, sharded `subrender` tracking, early `signal_copies()`, O(N) `copy_stream`, and `heapfeed` adjacent/in-place upload coalescing.
- **RDNA 3.5 FSR 3.1.6 Tuning:** Forces `FSR 3.1.6` on Adrenalin 26.11+ (avoids slow FP8 fallback in FSR 4 on RDNA 3.5), disables double-TAA (`game_taa = auto`), sets `fg_proxy = off` (clean 2x Frame Gen with zero black-frame flicker at ~1.4 ms GPU cost), and keeps `antilag2 = off` (prevents `0x887A0006` hangs).
- **Zero-Dependency Native `launch.exe`:** Single double-click Windows executable (`launcher/main.rs`) with no console window flash, strict folder containment (`runner\cache`, `runner\data`, `runner\logs`), and full `options.ini` support.

---

## Verified Performance (Ryzen AI Max+ 392 · Radeon 8060S · 32 GB · 1080p)

Tested on Xbox Series X mode (`1920×1080`, `tearing=true` FreeSync VRR, FSR 3.1.6 Balanced `1120×624 → 1080p`, GI Medium, curated shadow/RT/volumetric trims, native FG Off, `100W/105W/110W` + `Efficient Aggressive` profile, `--profile` active):

| Metric | `v1.0.0` | **`v2.0.0` (Direct UMA)** | Improvement |
| :--- | :---: | :---: | :---: |
| **`heapfeed` / `bufobj` / `taken` on `copy_queue`** | `~11,535` copies/frame (`~50 MB/frame`) | **`0.0 / 0.0 / 0.0` (`0.00 MB`)** | **-100% copy-queue DMA** |
| **GPU stall behind `copy_queue`** | `0.83–1.05 ms` (`9.5` waits/frame) | **`0.078 ms` (`0.6` waits/frame)** | **-92% GPU stall** |
| **CPU `ExecuteCommandLists` time** | `5.92 ms/frame` | **`3.74 ms/frame`** | **-37%** |
| **Dense-city `preparing` (`7.5k–12k` draws)** | `4.43 ms` (`0.51 ms/1k`) | **`2.78 ms` (`0.32 ms/1k`; `1.5–1.6 ms` @ `10k`)** | **-37% CPU prep** |
| **Light–Moderate (`3,000–5,500` draws)** | `33.6 fps` (`38.0` peak) | **`35.4 fps` (`44.5` peak, med `28.7 ms`)** | **`+1.8 fps` (`+6.5` peak)** |
| **Busy (`5,500–7,500` draws)** | `33.8 fps` (`38.0` peak) | **`32.9 fps` (`37.3` peak, med `28.9 ms`)** | Matched, lower latency |
| **Dense City (`7,500–12,000` draws)** | `31.1 fps` (`32.5` peak) | **`33.5 fps` @ `8k` / `31.1 fps` @ `10.1k` (med `31.5 ms`)** | Higher peak, `-37%` CPU prep |

- **Warm boot time:** `~8–10 s` (`107k+` pipelines preloaded, `compile_threads = 16`).
- **Memory usage:** `~9.6–11.0 GB` process RAM (`0 MB` snapshots, `0` staging arenas for fed heap), `~8.8–9.6 GB` unified VRAM (`0 MB/frame` paging).
- **Double-clicking `launch.exe` without `--profile`** recovers an additional `~0.28 ms/frame` of GPU timestamp-readback overhead.

---

## Quick Start (How to Install & Run `v2.0.0`)

### Requirements
- **OS:** Windows 11 x64
- **Hardware:** AMD Strix Halo APU (e.g., Ryzen AI Max / Max+ with Radeon 8060S / 8050S, 32 GB+ unified RAM recommended)
- **Driver:** AMD Software: Adrenalin Edition **26.11+**
- **BIOS / Adrenalin GPU Memory Setting:** Leave dedicated GPU memory at **`8 GB` (Auto / Medium)** on 32 GB systems. **Do not** raise the static carveout to `16 GB` on a 32 GB machine — Windows + CPU working set need `~15–16 GB`, and Strix Halo's shared `L0` memory already runs at full `L1` speed (`~185 GB/s`).

### Step-by-Step Setup
1. **Download** `larp-strixhalo-v2.0.0-windows-amd.zip` from the [Releases](https://github.com/neon-agi/larp-strixhalo/releases/tag/v2.0.0) page and extract it to a clean folder (for example, `D:\Games\MyTitle\`).
   - Verify the folder layout looks like:
     ```text
     MyTitle\
     ├── launch.exe
     ├── game\                  <-- create this and place your own files here
     └── runner\
         ├── bin\larp.exe
         ├── bin\fsr\
         ├── bin\D3D12\
         ├── bin\shader-replace\
         ├── data\7952987A\settings.ini
         ├── options.ini
         └── bindings.ini
     ```
2. **Add your own files:** Copy your Xbox Series title files into the `game\` folder so `game\game_scarlett_master.exe` exists.
3. **Launch:** Double-click **`launch.exe`**.
   - **First launch:** Shaders and pipelines compile once for your GPU (~10–30 minutes; progress is shown in the top bar — let it finish). Every launch afterward boots in ~8–11 seconds.
   - **Updating later:** Keep your `runner\data\` (saves & settings) and `runner\cache\` folders; replace `launch.exe` and `runner\bin\`.

### Optional Command-Line Flags for `launch.exe`
Double-clicking `launch.exe` starts in **Xbox Series X** mode with `-skipToIIS` (skips intro video). From PowerShell or CMD you can also pass:

```powershell
.\launch.exe --series-s   # Launch as Xbox Series S (auto-keeps GI >= medium)
.\launch.exe --profile    # Enable LARP_CARD_TIMES=1 GPU/CPU pass profiling in runner\logs\play.log
.\launch.exe --intro      # Keep the intro video
```

### In-Game Controls & Overlays
- **`F10`** — Open graphics settings menu (live upscaler mode, FSR 2x Frame Gen, sharpening, etc.).
- **`F9`** — Toggle FPS, frame-time graph, RAM, and VRAM pool overlay.
- **`F6`** — Toggle native 1:1 mouse camera capture (`[` and `]` adjust sensitivity; keys in `runner\bindings.ini`).
- **Logs:** Written to `runner\logs\play.log` (everything stays self-contained inside `runner\`).

### Important Strix Halo Tuning Rules
- Keep **`fsr_version = 3.1.6`** in `runner\options.ini` (FSR 4 triggers slow FP8 fallback on RDNA 3.5).
- Keep **`fg_proxy = off`** and **`antilag2 = off`** (avoids alternating black frames with 2x FG and `0x887A0006` GPU hangs).
- Keep **`global_illumination_quality`** at **`medium`** or **`high`** (`low` causes RTGI object flickering).
- Do **not** enable `vrs_enabled` or bulk-enable untested engine flags (`transfer_queues_enabled`, `async_compute_enabled`, `map_msaa`, `tree_tessellation_enabled`) in `settings.ini`.
- Want higher dense-city FPS? Press **`F10`** in-game and switch **Upscaler mode** from `Balanced` (`1120×624`) to `Performance` (`960×544`).

---

## Building from Source

### Prerequisites
- Windows 11 x64
- Rust toolchain (pinned in `rust-toolchain.toml`)
- Visual Studio 2022 C++ Build Tools (MSVC) & Windows 10/11 SDK (`dxc.exe`)

### Build `larp.exe` (Zen 5 Release)
```powershell
cargo build --release -p larp
```
Copy `target\release\larp.exe` to `runner\bin\larp.exe`.

### Build `launch.exe`
```powershell
rustc --edition 2024 -C opt-level=3 -C target-cpu=znver5 -C strip=symbols -D warnings launcher\main.rs -o launch.exe
```

### Optional UMA Diagnostic Environment Switches
All three `v2.0.0` direct UMA paths are automatically enabled on UMA adapters (`D3D12_FEATURE_ARCHITECTURE1::UMA == true`) and stay disabled on discrete GPUs. For A/B testing on UMA you can disable any of them individually:
- `LARP_UMA_DIRECT_HEAP=0` — Revert fed graphics heap to `DEFAULT` + `copy_queue` staging.
- `LARP_UMA_DIRECT_BUFOBJ=0` — Revert `bufobj` copies to `DEFAULT` + `copy_queue` staging.
- `LARP_UMA_DIRECT_TAKEN=0` — Revert non-readback `taken` ring buffers to `DEFAULT` + `copy_queue` staging.

### Run Unit & Radeon UMA Hardware Tests
```powershell
cargo test -p larp-gpu --lib
cargo test -p larp-gpu --test uma_zerocopy -- --test-threads=1
```

Pre-tuned Strix Halo configuration templates are stored in `presets/` (`options.ini`, `bindings.ini`, `settings-series-x-1080p.ini`).

---

## Credits & License

- **[iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd)** — Upstream AMD fork (`amd-4.6.1`) this project is forked from.
- **[larpcity/larp](https://github.com/larpcity/larp)** and **[gamingwithhomie/larp](https://github.com/gamingwithhomie/larp)** — Upstream `larp` compatibility layer and contributors.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors.
- **[Darner](https://github.com/tyr0nsur/Darner)** (mouse camera, DualSense, button prompts) and **MrEikka/jaxe** (AMD GPU fixes).

Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).
