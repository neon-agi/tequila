<#
.SYNOPSIS
    Assembles a clean, self-contained TEQUILA portable folder from a source build,
    matching the exact layout and first-run auto-configuration experience of the
    official portable ZIP (excluding the installer-only golden save).

.EXAMPLE
    .\tools\make-portable.ps1
    .\tools\make-portable.ps1 -OutDir ..\dist\TEQUILA-source-portable -SkipBuild
#>
param(
    [string]$OutDir = "",
    [string]$RuntimeBinDir = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoDir = Split-Path -Parent $PSScriptRoot
$WorkspaceRoot = Split-Path -Parent $RepoDir
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $WorkspaceRoot "dist\TEQUILA-source-portable"
}
if ([string]::IsNullOrWhiteSpace($RuntimeBinDir)) {
    $candidate = Join-Path $WorkspaceRoot "installed\runner\bin"
    if (Test-Path $candidate) { $RuntimeBinDir = $candidate }
}

$flags = "--edition","2024","-C","opt-level=3","-C","target-cpu=x86-64-v3","-C","strip=symbols","-C","link-arg=/DEBUG:NONE","-D","warnings"
Push-Location $RepoDir
try {
    $ver = (git describe --tags --always --dirty).Trim()
    if (-not $SkipBuild) {
        cargo build --offline --locked --release -p tequila
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
        $toolsOut = Join-Path $RepoDir "target\tools"
        New-Item -ItemType Directory -Path $toolsOut -Force | Out-Null
        foreach ($pair in @(
            @("launcher\main.rs", "launch.exe"),
            @("benchmark\main.rs", "benchmark.exe"),
            @("gamesetup\main.rs", "GameSetup.exe"),
            @("uninstaller\main.rs", "uninstall.exe")
        )) {
            & rustc @flags $pair[0] -o (Join-Path $toolsOut $pair[1])
            if ($LASTEXITCODE -ne 0) { throw "rustc failed for $($pair[0])" }
        }
    }

    if (Test-Path $OutDir) { Remove-Item $OutDir -Recurse -Force }
    $runner = Join-Path $OutDir "runner"
    $bin = Join-Path $runner "bin"
    New-Item -ItemType Directory -Path $bin -Force | Out-Null

    $toolsOut = Join-Path $RepoDir "target\tools"
    $installedFallback = Join-Path $WorkspaceRoot "installed"
    foreach ($exe in @("launch.exe", "benchmark.exe", "GameSetup.exe", "uninstall.exe")) {
        $src = Join-Path $toolsOut $exe
        if (-not (Test-Path $src)) { $src = Join-Path $installedFallback $exe }
        if (Test-Path $src) { Copy-Item $src (Join-Path $OutDir $exe) -Force }
    }
    foreach ($doc in @("README.md", "CHANGELOG.md", "LICENSE")) {
        Copy-Item (Join-Path $RepoDir $doc) (Join-Path $OutDir $doc) -Force
    }

    # Optional external runtime DLLs (D3D12 Agility SDK, FSR, XeSS, SDL3, VC runtime)
    if ($RuntimeBinDir -and (Test-Path $RuntimeBinDir)) {
        Copy-Item (Join-Path $RuntimeBinDir "*") $bin -Recurse -Force
    }
    Copy-Item (Join-Path $RepoDir "target\release\tequila.exe") (Join-Path $bin "tequila.exe") -Force
    $srDst = Join-Path $bin "shader-replace"
    New-Item -ItemType Directory -Path $srDst -Force | Out-Null
    Copy-Item (Join-Path $RepoDir "target\shader-replace\*") $srDst -Force

    # Config templates (configured is intentionally unset so first launch auto-detects hardware)
    Copy-Item (Join-Path $RepoDir "presets\options.ini") (Join-Path $runner "options.ini") -Force
    Copy-Item (Join-Path $RepoDir "presets\controls.ini") (Join-Path $runner "controls.ini") -Force
    Copy-Item (Join-Path $RepoDir "presets\bindings.ini") (Join-Path $runner "bindings.ini") -Force

    $presetsDst = Join-Path $OutDir "presets"
    Copy-Item (Join-Path $RepoDir "presets") $presetsDst -Recurse -Force
    $golden = Join-Path $presetsDst "golden"
    if (Test-Path $golden) { Remove-Item $golden -Recurse -Force }

    $benchDst = Join-Path $runner "bench"
    New-Item -ItemType Directory -Path $benchDst -Force | Out-Null
    Copy-Item (Join-Path $RepoDir "presets\bench-fresh-boot.script") (Join-Path $benchDst "fresh-boot.script") -Force
    Copy-Item (Join-Path $RepoDir "presets\bench-fresh-boot-quick.script") (Join-Path $benchDst "fresh-boot-quick.script") -Force
    Copy-Item (Join-Path $RepoDir "presets\bench-golden-save.script") (Join-Path $benchDst "golden-save.script") -Force
    Copy-Item (Join-Path $RepoDir "presets\bench-golden-save-quick.script") (Join-Path $benchDst "golden-save-quick.script") -Force
    Copy-Item (Join-Path $RepoDir "presets\bench-suite-example.ini") (Join-Path $benchDst "suite-example.ini") -Force

    $today = (Get-Date).ToString("yyyy-MM-dd")
    @(
        "project: TEQUILA"
        "release: $ver"
        "build: TEQUILA-$ver (source-portable)"
        "date: $today"
        "license: GPL-3.0-or-later"
    ) | Set-Content -Path (Join-Path $runner "BUILD.txt") -Encoding ascii

    Write-Host "Assembled portable source build: $OutDir ($ver)"
    Write-Host "First launch of launch.exe auto-configures safe RAM/VRAM/Resolution presets."
} finally {
    Pop-Location
}
