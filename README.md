# larp-strixhalo

A fork of **[larp-amd](https://github.com/iceboerg00/larp-amd)** (`amd-4.6.1`) optimized specifically for **AMD Strix Halo APUs** (RDNA 3.5 / `gfx1151`, unified LPDDR5X memory), built and tested on **AMD Ryzen AI Max+ 392 + Radeon 8060S (40 CUs, 32 GB Unified RAM, Windows 11, Adrenalin 26.11+)**.

> **Disclaimer:** **This repository and its releases contain no game files, code, or assets.** You must supply your own legally obtained files. `larp-strixhalo` is not affiliated with or endorsed by any game developer or publisher.

**[Download Release v1.0.0](https://github.com/neon-agi/larp-strixhalo/releases/tag/v1.0.0)** — ready-to-run Windows x64 package (`launch.exe` + `runner\bin\larp.exe` + tuned Strix Halo presets).

---

## Key Strix Halo Optimizations (`v1.0.0`)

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

Tested on Xbox Series X mode (`1920×1080`, `tearing=true` FreeSync VRR, FSR 3.1.6 Balanced `1120×624 → 1080p`, GI Medium, curated shadow/RT/volumetric trims, `90W` profile):

| Scene Complexity (Draws/Frame) | Base FPS (Peak) | Median / p99 Frame Time | Frame-to-Frame Jitter (Med / p95) | Notes |
| :--- | :--- | :--- | :--- | :--- |
| Light–Moderate (`3,000–5,500`) | **33.4 fps** (`41.8` peak) | `29.8 / 34.2 ms` | `0.53 / 2.38 ms` | `~66+ fps` with FSR 2x FG |
| Busy (`5,500–7,500`) | **30.6 fps** (`37.3` peak) | `32.4 / 36.3 ms` | `0.67 / 2.82 ms` | `~60+ fps` with FSR 2x FG |
| Dense City (`7,500–12,000`) | **27.2 fps** (`29.5` peak) | `35.4 / 48.2 ms` | `1.30 / 6.76 ms` | `~54+ fps` with FSR 2x FG; `0` stalls |

- **Warm boot time:** `7.8–11.0 s` (`107k+` pipelines preloaded, `compile_threads = 16`).
- **Memory usage:** `~9.4–11.1 GB` process RAM (`~68–73%` OS RAM), `~8.8–9.6 GB` unified VRAM (`0 MB/frame` paging).

---

## Quick Start (How to Install & Run `v1.0.0`)

### Requirements
- **OS:** Windows 11 x64
- **Hardware:** AMD Strix Halo APU (e.g., Ryzen AI Max / Max+ with Radeon 8060S / 8050S, 32 GB+ unified RAM recommended)
- **Driver:** AMD Software: Adrenalin Edition **26.11+**
- **BIOS / Adrenalin GPU Memory Setting:** Leave dedicated GPU memory at **`8 GB` (Auto / Medium)** on 32 GB systems. **Do not** raise the static carveout to `16 GB` on a 32 GB machine — Windows + CPU working set need `~15–16 GB`, and Strix Halo's shared `L0` memory already runs at full `L1` speed (`~185 GB/s`).

### Step-by-Step Setup
1. **Download** `larp-strixhalo-v1.0.0-windows-amd.zip` from the [Releases](https://github.com/neon-agi/larp-strixhalo/releases/tag/v1.0.0) page and extract it to a clean folder (for example, `D:\Games\MyTitle\`).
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

### Run Unit Tests
```powershell
cargo test -p larp-gpu --lib
```

Pre-tuned Strix Halo configuration templates are stored in `presets/` (`options.ini`, `bindings.ini`, `settings-series-x-1080p.ini`).

---

## Credits & License

- **[iceboerg00/larp-amd](https://github.com/iceboerg00/larp-amd)** — Upstream AMD fork (`amd-4.6.1`) this project is forked from.
- **[larpcity/larp](https://github.com/larpcity/larp)** and **[gamingwithhomie/larp](https://github.com/gamingwithhomie/larp)** — Upstream `larp` compatibility layer and contributors.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and contributors.
- **[Darner](https://github.com/tyr0nsur/Darner)** (mouse camera, DualSense, button prompts) and **MrEikka/jaxe** (AMD GPU fixes).

Licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE).
