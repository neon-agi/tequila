<#
.SYNOPSIS
    Packages a clean, zero-game-files TEQUILA release archive (ZIP) for Windows x64.

.DESCRIPTION
    Stages launch.exe, TEQUILA-Setup.exe, runner\bin\* (larp.exe, FSR, D3D12 Agility SDK,
    shader-replace, SDL3, VC runtime DLLs), presets\*, runner\options.ini, runner\bindings.ini,
    runner\BUILD.txt, README.md, CHANGELOG.md, and LICENSE into a clean ZIP archive.
    Strictly excludes game files, user saves, logs, and local shader caches.

.EXAMPLE
    .\tools\package-release.ps1 -Version v2.10.1
#>
param(
    [string]$Version = "",
    [string]$WorkspaceRoot = "D:\Games\GTA6",
    [string]$OutDir = "D:\Games\GTA6\dist"
)

$ErrorActionPreference = "Stop"
$RepoDir = Join-Path $WorkspaceRoot "larp-strixhalo"
$RunnerDir = Join-Path $WorkspaceRoot "runner"

if ([string]::IsNullOrWhiteSpace($Version)) {
    Push-Location $RepoDir
    try {
        $Version = (git describe --tags --always --dirty).Trim()
    } finally {
        Pop-Location
    }
}

$PkgName = "TEQUILA-$Version-windows-amd"
$StageDir = Join-Path $OutDir $PkgName
$ZipPath = Join-Path $OutDir "$PkgName.zip"

if (Test-Path $StageDir) { Remove-Item $StageDir -Recurse -Force }
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

# 1. Top-level executables & docs
$topFiles = @(
    @{ Src = (Join-Path $WorkspaceRoot "launch.exe"); Dst = (Join-Path $StageDir "launch.exe") },
    @{ Src = (Join-Path $WorkspaceRoot "TEQUILA-Setup.exe"); Dst = (Join-Path $StageDir "TEQUILA-Setup.exe") },
    @{ Src = (Join-Path $RepoDir "README.md"); Dst = (Join-Path $StageDir "README.md") },
    @{ Src = (Join-Path $RepoDir "CHANGELOG.md"); Dst = (Join-Path $StageDir "CHANGELOG.md") },
    @{ Src = (Join-Path $RepoDir "LICENSE"); Dst = (Join-Path $StageDir "LICENSE") }
)
foreach ($f in $topFiles) {
    if (-not (Test-Path $f.Src)) {
        throw "Required release file missing: $($f.Src)"
    }
    Copy-Item $f.Src $f.Dst -Force
}

# 2. Runtime payload (runner\bin + config templates; NEVER cache/, data/, or logs/)
$StageRunner = Join-Path $StageDir "runner"
New-Item -ItemType Directory -Path $StageRunner -Force | Out-Null
Copy-Item (Join-Path $RunnerDir "bin") (Join-Path $StageRunner "bin") -Recurse -Force
Copy-Item (Join-Path $RepoDir "presets\options.ini") (Join-Path $StageRunner "options.ini") -Force
Copy-Item (Join-Path $RepoDir "presets\controls.ini") (Join-Path $StageRunner "controls.ini") -Force
Copy-Item (Join-Path $RepoDir "presets\bindings.ini") (Join-Path $StageRunner "bindings.ini") -Force
Copy-Item (Join-Path $RunnerDir "BUILD.txt") (Join-Path $StageRunner "BUILD.txt") -Force

# 3. Verified Strix Halo presets
Copy-Item (Join-Path $RepoDir "presets") (Join-Path $StageDir "presets") -Recurse -Force

# Safety check: guarantee zero game files, saves, logs, or caches slipped into the package
$forbidden = @("game", "runner\cache", "runner\data", "runner\logs")
foreach ($rel in $forbidden) {
    if (Test-Path (Join-Path $StageDir $rel)) {
        throw "Safety violation: forbidden path '$rel' found in release staging folder!"
    }
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $StageDir,
    $ZipPath,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false
)
$sizeMb = [math]::Round((Get-Item $ZipPath).Length / 1MB, 2)
Write-Host "Packaged $ZipPath ($sizeMb MB)"
