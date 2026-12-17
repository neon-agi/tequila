<#
.SYNOPSIS
    Packages clean, zero-game-files TEQUILA release artifacts for Windows x64:
      1. TEQUILA-<Version>-Setup.exe                (standalone self-contained installer)
      2. TEQUILA-<Version>-portable-windows-amd.zip (extract-and-run portable archive)
      3. TEQUILA-<Version>-SHA256SUMS.txt           (SHA-256 checksums for GitHub Releases)

.DESCRIPTION
    Stages launch.exe, runner\bin\* (tequila.exe, FSR, D3D12 Agility SDK, shader-replace,
    SDL3, VC runtime DLLs), presets\*, runner\options.ini, runner\controls.ini,
    runner\bindings.ini, runner\BUILD.txt, README.md, CHANGELOG.md, and LICENSE.
    Strictly excludes game files, user saves, logs, and local shader caches.

.EXAMPLE
    .\tools\package-release.ps1 -Version v2.12.0
#>
param(
    [string]$Version = "",
    [string]$WorkspaceRoot = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrWhiteSpace($WorkspaceRoot)) {
    $WorkspaceRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
}
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $WorkspaceRoot "dist"
}
$RepoDir = Join-Path $WorkspaceRoot "tequila"
$RunnerDir = Join-Path $WorkspaceRoot "runner"
$StubExe = Join-Path $WorkspaceRoot "TEQUILA-Setup.exe"

if ([string]::IsNullOrWhiteSpace($Version)) {
    Push-Location $RepoDir
    try {
        $Version = (git describe --tags --always --dirty).Trim()
    } finally {
        Pop-Location
    }
}

$PortableName = "TEQUILA-$Version-portable-windows-amd"
$StageDir = Join-Path $OutDir $PortableName
$PortableZip = Join-Path $OutDir "$PortableName.zip"
$StandaloneExe = Join-Path $OutDir "TEQUILA-$Version-Setup.exe"
$ChecksumsPath = Join-Path $OutDir "TEQUILA-$Version-SHA256SUMS.txt"

if (-not (Test-Path $StubExe)) {
    throw "Required installer stub missing: $StubExe (build installer\main.rs first)"
}

if (Test-Path $StageDir) { Remove-Item $StageDir -Recurse -Force }
if (Test-Path $PortableZip) { Remove-Item $PortableZip -Force }
if (Test-Path $StandaloneExe) { Remove-Item $StandaloneExe -Force }
if (Test-Path $ChecksumsPath) { Remove-Item $ChecksumsPath -Force }
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

# 1. Top-level portable files & docs (note: no stub TEQUILA-Setup.exe inside the portable ZIP)
$topFiles = @(
    @{ Src = (Join-Path $WorkspaceRoot "launch.exe"); Dst = (Join-Path $StageDir "launch.exe") },
    @{ Src = (Join-Path $WorkspaceRoot "GameSetup.exe"); Dst = (Join-Path $StageDir "GameSetup.exe") },
    @{ Src = (Join-Path $WorkspaceRoot "uninstall.exe"); Dst = (Join-Path $StageDir "uninstall.exe") },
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

# Strip any stray .pdb debug files and enforce zero-PDB policy
Get-ChildItem -Path $StageDir -Recurse -Filter "*.pdb" -ErrorAction SilentlyContinue | Remove-Item -Force
$leftoverPdbs = @(Get-ChildItem -Path $StageDir -Recurse -Filter "*.pdb" -ErrorAction SilentlyContinue)
if ($leftoverPdbs.Count -gt 0) {
    throw "Safety violation: .pdb files found in release staging folder!"
}

# Safety check: guarantee zero game files, saves, logs, or caches slipped into the package
$forbidden = @("game", "runner\cache", "runner\data", "runner\logs")
foreach ($rel in $forbidden) {
    if (Test-Path (Join-Path $StageDir $rel)) {
        throw "Safety violation: forbidden path '$rel' found in release staging folder!"
    }
}

# 4. Build clean Portable ZIP archive
Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $StageDir,
    $PortableZip,
    [System.IO.Compression.CompressionLevel]::Optimal,
    $false
)

# 5. Build Standalone self-contained TEQUILA-<Version>-Setup.exe:
#    [TEQUILA-Setup.exe stub] + [Portable ZIP payload] + [8B magic "TQLAPKG1" | u64 offset | u64 length]
$stubBytes = [System.IO.File]::ReadAllBytes($StubExe)
$zipBytes = [System.IO.File]::ReadAllBytes($PortableZip)
$payloadOffset = [uint64]$stubBytes.LongLength
$payloadLen = [uint64]$zipBytes.LongLength

$fs = [System.IO.File]::Create($StandaloneExe)
try {
    $fs.Write($stubBytes, 0, $stubBytes.Length)
    $fs.Write($zipBytes, 0, $zipBytes.Length)
    $magic = [System.Text.Encoding]::ASCII.GetBytes("TQLAPKG1")
    $offBytes = [System.BitConverter]::GetBytes($payloadOffset)
    $lenBytes = [System.BitConverter]::GetBytes($payloadLen)
    $fs.Write($magic, 0, 8)
    $fs.Write($offBytes, 0, 8)
    $fs.Write($lenBytes, 0, 8)
} finally {
    $fs.Dispose()
}

# 6. Emit SHA-256 checksums for GitHub Releases
$exeHash = (Get-FileHash -Algorithm SHA256 -Path $StandaloneExe).Hash.ToLowerInvariant()
$zipHash = (Get-FileHash -Algorithm SHA256 -Path $PortableZip).Hash.ToLowerInvariant()
@(
    "$exeHash  $(Split-Path -Leaf $StandaloneExe)"
    "$zipHash  $(Split-Path -Leaf $PortableZip)"
) | Set-Content -Path $ChecksumsPath -Encoding ascii

$exeMb = [math]::Round((Get-Item $StandaloneExe).Length / 1MB, 2)
$zipMb = [math]::Round((Get-Item $PortableZip).Length / 1MB, 2)
Write-Host "Packaged standalone installer: $StandaloneExe ($exeMb MB)"
Write-Host "Packaged portable archive:     $PortableZip ($zipMb MB)"
Write-Host "Wrote SHA-256 checksums:       $ChecksumsPath"
