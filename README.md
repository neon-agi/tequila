# TEQUILA

**Direct-UMA compatibility runtime for AMD Strix Halo, RDNA handhelds and Radeon GPUs on Windows 11.**

> **Disclaimer:** no third-party application files or assets are included; bring your own legally obtained files. Independent open-source project (`GPL-3.0-or-later`), not affiliated with any developer or publisher.

**[⬇ Download v2.13.0](https://github.com/neon-agi/tequila/releases)** — installer (`TEQUILA-v2.13.0-Setup.exe`) or portable ZIP.

---

## Quick start

- **Requires:** Windows 11 x64, AVX2 CPU, DirectX 12 Ultimate GPU (`6 GB+` VRAM or `16 GB+` unified memory), AMD Adrenalin 26.11+.
- **Install:** run the Setup exe; it detects your hardware, picks a preset and links your application folder (no copying).
- **Play:** start `launch.exe`; change presets any time in `GameSetup.exe`.
- **First launch** compiles shaders once (~10–25 min); later boots take ~8 s.
- **Portable ZIP:** extract, run `GameSetup.exe`, then `launch.exe`.
- **Unattended:** `TEQUILA-v2.13.0-Setup.exe --probe` or `--install-dir <dir> --game-dir <dir> --preset uma-auto`.

## Presets

| Hardware | Preset |
| :-- | :-- |
| Strix Halo (Ryzen AI Max / Max+) | **UMA Auto**, or `16 GB 4K` |
| ROG Ally, Legion Go (16 GB) | **UMA Auto**, or `6 GB` |
| ROG Ally X, Z2 Extreme, HX 370 | **UMA Auto**, or `8 GB` |
| 6 GB Radeon | `6 GB / 12 GB RAM` |
| 8 GB Radeon | `8 GB / 16 GB RAM` |
| 12 GB Radeon | `12 GB / 16 GB RAM` |
| 16 GB+ Radeon | `16 GB / 32 GB RAM` or `16 GB 4K` |

GPUs with 4 GB VRAM or without Ray Tracing Tier 1.1 are not supported.

## Hotkeys

`F9` performance overlay · `F10` settings and controls · `F6` mouse camera capture. Launch with `--profile` for telemetry in `runner\logs\play.log`.

## Benchmarks

Ryzen AI Max+ 392 · Radeon 8060S · 32 GB unified RAM · FSR 3.1.6 Quality · frame generation off.

| Scene (draws / frame) | 1080p | 1440p | 4K |
| :-- | :--: | :--: | :--: |
| Light (3,000–5,500) | **42.2 fps** | **35.7 fps** | **24.0 fps** |
| Medium (5,500–7,500) | **38.1 fps** | **32.5 fps** | **21.0 fps** |
| Heavy (7,500–10,000) | **33.4 fps** | **29.6 fps** | **20.3 fps** |
| Very heavy (10,000+) | **30.6 fps** | **27.2 fps** | **18.1 fps** |
| With `2x` frame generation | **75–87 fps** | **57.5 fps** | n/a |

Up to **+31%** faster than the `v0.0.1` baseline, with all GPU data held in dedicated memory (no spill into shared memory).

## BIOS UMA tip (32 GB Strix Halo)

Leave BIOS VRAM on `Auto` and pick **UMA Auto**; for dedicated 4K set UMA to `16 GB`.

## Stability rules

- `fsr_version = 3.1.6`, `fg_proxy = off`, `antilag2 = off`, `uma_zerocopy = off`, `TEQUILA_ALIAS_SHARE=0`.
- Keep `global_illumination_quality` at `medium` or `high`; never enable `vrs_enabled`.

## Build from source

Needs Rust (`rust-toolchain.toml`), VS 2022 C++ Build Tools and a Windows SDK.

```powershell
cargo build --offline --locked --release -p tequila
powershell -ExecutionPolicy Bypass -File .\tools\package-release.ps1 -Version v2.13.0
```

## Credits & license

Built by **[neon-agi](https://github.com/neon-agi/tequila)**, inspired by [Proton](https://github.com/ValveSoftware/Proton) and [FEX](https://github.com/FEX-Emu/FEX). Licensed under **GPL-3.0-or-later** ([LICENSE](LICENSE)).
