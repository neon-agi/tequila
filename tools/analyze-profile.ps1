<#
.SYNOPSIS
  Summarises a TEQUILA play.log (ideally from `launch.exe --profile`) and, optionally, a
  PresentMon CSV capture of the same session.

.DESCRIPTION
  - Splits the run by upscaler mode (F10 switches are followed) and by the matched
    draw-count buckets used in the benchmark docs (<3k, 3k-5.5k, 5.5k-7.5k, 7.5k-10k, 10k+).
  - Per bucket: fps, median / p99 frame time, frame-to-frame jitter, CPU "preparing" ms.
  - With --profile (TEQUILA_CARD_TIMES=1): GPU graphics / compute queue ms per frame and the
    heaviest GPU kinds (passes, shader programs, layer work) averaged over the bucket.
  - When two or more upscaler modes share a bucket: compares each GPU kind across modes and
    tags it "fixed" (cost tied to the OUTPUT resolution: FSR upscale, post, UI, present) or
    "scales" (cost tied to the internal render resolution).
  - PresentMon (2.x or 1.x CSV): fps, frame-time percentiles, 1% low, GPU busy vs frame
    time (how GPU-bound the run was), CPU busy, plus a 30 s timeline.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\analyze-profile.ps1
  powershell -ExecutionPolicy Bypass -File tools\analyze-profile.ps1 -PresentMon D:\caps\pmcap-tequila.exe.csv -Out D:\Games\GTA6\docs\run.md
#>
[CmdletBinding()]
param(
    [string]$Log = '',
    [int]$Run = 0,
    [string]$PresentMon = '',
    [int]$Top = 25,
    [int]$MinDraws = 500,
    [string]$Out = ''
)

$ErrorActionPreference = 'Stop'
$here = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
$repoParent = Split-Path -Parent (Split-Path -Parent $here)
if ($Run -gt 0 -and -not $Log) {
    $runPad = '{0:D3}' -f $Run
    $searchDirs = @(
        (Join-Path $repoParent 'installed\runner\logs'),
        (Join-Path $repoParent 'runner\logs'),
        (Join-Path $repoParent 'docs\runs')
    )
    foreach ($dir in $searchDirs) {
        if (-not (Test-Path $dir)) { continue }
        $hit = Get-ChildItem -Path $dir -File -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match "^run($runPad|$Run)-.*\.log$" } |
            Sort-Object LastWriteTime -Descending |
            Select-Object -First 1
        if ($hit) { $Log = $hit.FullName; break }
    }
    if (-not $Log) { throw "No log file found for Run #$Run" }
}
if (-not $Log) {
    $logDirs = @(
        (Join-Path $repoParent 'installed\runner\logs'),
        (Join-Path $repoParent 'runner\logs')
    )
    foreach ($ld in $logDirs) {
        $latest = Join-Path $ld 'latest.txt'
        if (Test-Path $latest) {
            $name = (Get-Content $latest -TotalCount 1 -ErrorAction SilentlyContinue)
            if ($name) {
                $cand = Join-Path $ld $name.Trim()
                if (Test-Path $cand) { $Log = $cand; break }
            }
        }
        $play = Join-Path $ld 'play.log'
        if (Test-Path $play) { $Log = $play; break }
    }
    if (-not $Log) {
        $Log = Join-Path $repoParent 'runner\logs\play.log'
    }
}
$inv = [Globalization.CultureInfo]::InvariantCulture
$lines = New-Object System.Collections.Generic.List[string]
function Say([string]$s = '') { $lines.Add($s); Write-Host $s }
function F([double]$v, [int]$d = 1) { $v.ToString("N$d", $inv) }
function Median([double[]]$a) { if (-not $a -or $a.Count -eq 0) { return 0 }; $s = $a | Sort-Object; $n = $s.Count; if ($n % 2) { $s[[int][math]::Floor($n / 2)] } else { ($s[$n / 2 - 1] + $s[$n / 2]) / 2 } }
function Pct([double[]]$a, [double]$p) { if (-not $a -or $a.Count -eq 0) { return 0 }; $s = $a | Sort-Object; $i = [math]::Min($s.Count - 1, [math]::Max(0, [int][math]::Ceiling($p / 100 * $s.Count) - 1)); $s[$i] }
function Avg($a) { if (-not $a -or @($a).Count -eq 0) { return 0 }; ($a | Measure-Object -Average).Average }
function Bucket([int]$d) {
    if ($d -lt 3000) { '<3k' } elseif ($d -lt 5500) { '3k-5.5k' } elseif ($d -lt 7500) { '5.5k-7.5k' } elseif ($d -lt 10000) { '7.5k-10k' } else { '10k+' }
}
$bucketOrder = @('<3k', '3k-5.5k', '5.5k-7.5k', '7.5k-10k', '10k+')

# ---------------------------------------------------------------- play.log
if (-not (Test-Path $Log)) { throw "play.log not found: $Log" }
$ansi = [regex]'\x1b\[[0-9;]*m'
$raw = [IO.File]::ReadAllLines($Log) | ForEach-Object { $ansi.Replace($_, '') }

$reTimes = [regex]'times between presents over (\d+) frames: shortest ([\d.]+) ms, median ([\d.]+), 95th percentile ([\d.]+), 99th ([\d.]+), longest ([\d.]+); change from one to the next: median ([\d.]+) ms, 95th percentile ([\d.]+), largest ([\d.]+)'
$reFps = [regex]'([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) ms preparing.*?\), (\d+) draws/frame'
$reCard = [regex]'graphics queue ([\d.]+) ms in (\d+) kinds, compute queue ([\d.]+) ms in (\d+) kinds'
$reItem = [regex]'^(.*) ([\d.]+) \(([\d.]+), ([\d.]+)\)$'
$reDrawItem = [regex]'^(.*) ([\d.]+)$'

$mode = 'unknown'; $res = ''; $render = ''
$runId = ''; $runTag = ''; $runFlags = ''
$markers = New-Object System.Collections.Generic.List[string]
$windows = New-Object System.Collections.Generic.List[object]
$pendingTimes = $null
$profileSeen = $false
foreach ($l in $raw) {
    if ($l -match '^run\s+#(\d+)\s+\(([^)]*)\)') { $runId = $matches[1]; $runTag = $matches[2]; continue }
    if ($l -match '^run_flags\s+(.*)$') { $runFlags = $matches[1]; continue }
    if ($l -match '=== BENCHMARK MARKER #(\d+)') { $markers.Add($matches[1]); continue }
    if ($l -match '^settings\s+.*options set: (.*)$') {
        $opts = $matches[1]
        if ($opts -match 'resolution=(\d+x\d+)') { $res = $matches[1] }
        $up = if ($opts -match 'upscaler=(\w+)') { $matches[1] } else { 'default' }
        $um = if ($opts -match 'upscaler_mode=([a-z ]+?),') { $matches[1] } else { 'default' }
        $mode = if ($up -eq 'off') { 'off (title upscaler)' } else { $um }
        continue
    }
    if ($l -match 'menu: upscaler_mode (.+?) -> (.+?), at the') { $mode = $matches[2]; continue }
    if ($l -match 'menu: upscaler (\w+) -> (\w+),') { if ($matches[2] -eq 'off') { $mode = 'off (title upscaler)' }; continue }
    # The menu lines are written early (buffered), so the FSR context the title makes is what tells
    # when a mode really took effect: classify it by render height / output height.
    if ($l -match 'max_render=(\d+)x(\d+) .*?max_upscale=(\d+)x(\d+)') {
        $render = "$($matches[1])x$($matches[2])"; if (-not $res) { $res = "$($matches[3])x$($matches[4])" }
        $r = [double]$matches[2] / [double]$matches[4]
        $mode = if ($r -ge 0.95) { 'native' } elseif ($r -ge 0.70) { 'ultra quality' } elseif ($r -ge 0.62) { 'quality' } elseif ($r -ge 0.54) { 'balanced' } elseif ($r -ge 0.42) { 'performance' } else { 'ultra performance' }
        continue
    }
    $m = $reTimes.Match($l)
    if ($m.Success) { $pendingTimes = $m; continue }
    $m = $reFps.Match($l)
    if ($m.Success) {
        $w = [pscustomobject]@{
            Mode = $mode; Render = $render; Fps = [double]::Parse($m.Groups[1].Value, $inv); Prep = [double]::Parse($m.Groups[3].Value, $inv)
            Draws = [int]$m.Groups[4].Value; Med = 0.0; P99 = 0.0; JMed = 0.0; JP95 = 0.0; Gfx = $null; Cmp = $null; Kinds = $null; Draw = $null
        }
        if ($pendingTimes) {
            $w.Med = [double]::Parse($pendingTimes.Groups[3].Value, $inv); $w.P99 = [double]::Parse($pendingTimes.Groups[5].Value, $inv)
            $w.JMed = [double]::Parse($pendingTimes.Groups[7].Value, $inv); $w.JP95 = [double]::Parse($pendingTimes.Groups[8].Value, $inv)
            $pendingTimes = $null
        }
        $windows.Add($w); continue
    }
    if ($l -like "*the card's time by what ran (TEQUILA_CARD_TIMES)*" -and $windows.Count -gt 0) {
        $profileSeen = $true
        $w = $windows[$windows.Count - 1]
        $m = $reCard.Match($l)
        if ($m.Success) { $w.Gfx = [double]::Parse($m.Groups[1].Value, $inv); $w.Cmp = [double]::Parse($m.Groups[3].Value, $inv) }
        $kinds = @{}; $draw = @{}
        $hi = $l.IndexOf('the longest stretch in ms): ')
        $dr = $l.IndexOf("; the draws of all pipelines by their last stage")
        if ($hi -ge 0 -and $dr -gt $hi) {
            $heavy = $l.Substring($hi + 28, $dr - $hi - 28)
            foreach ($it in ($heavy -split '; ')) {
                $im = $reItem.Match($it.Trim())
                if ($im.Success) {
                    $name = $im.Groups[1].Value
                    if ($name -like 'between lists*') { continue }   # gaps are reported apart, not GPU work
                    $kinds[$name] = [double]::Parse($im.Groups[2].Value, $inv)
                }
            }
            $dpos = $l.IndexOf(' as ms a frame: ', $dr)
            if ($dpos -ge 0) {
                foreach ($it in ($l.Substring($dpos + 16) -split '; ')) {
                    $im = $reDrawItem.Match($it.Trim())
                    if ($im.Success) { $draw[$im.Groups[1].Value] = [double]::Parse($im.Groups[2].Value, $inv) }
                }
            }
        }
        $w.Kinds = $kinds; $w.Draw = $draw
    }
}

$world = @($windows | Where-Object { $_.Draws -ge $MinDraws })
Say "# TEQUILA profile summary"
Say ""
if ($runId) {
    $tagPart = if ($runTag) { " ($runTag)" } else { '' }
    Say "- Run: **#$runId**$tagPart"
}
if ($runFlags) { Say "- Flags: ``$runFlags``" }
if ($markers.Count -gt 0) { Say "- Markers: $(($markers | ForEach-Object { "#$_" }) -join ', ')" }
Say "- Log: ``$Log`` ($((Get-Item $Log).LastWriteTime.ToString('yyyy-MM-dd HH:mm')))"
Say "- Output resolution: $res; windows: $($windows.Count) (in-world >= $MinDraws draws: $($world.Count)); GPU card times (--profile): $(if ($profileSeen) { 'yes' } else { 'NO - run launch.exe --profile for per-pass GPU times' })"
Say ""

Say "## Frame time by upscaler mode and draw bucket"
Say ""
Say "| Mode (render) | Bucket | n | fps avg (peak) | med / p99 ms | jitter med / p95 ms | CPU prep ms (per 1k) | GPU gfx / compute ms |"
Say "|---|---|---:|---|---|---|---|---|"
$groups = $world | Group-Object { "$($_.Mode)|$(Bucket $_.Draws)" }
$sorted = $groups | Sort-Object { $_.Group[0].Mode }, { [array]::IndexOf($bucketOrder, (Bucket $_.Group[0].Draws)) }
foreach ($g in $sorted) {
    $s = $g.Group; $b = Bucket $s[0].Draws
    $renders = ($s | ForEach-Object { $_.Render } | Where-Object { $_ } | Sort-Object -Unique) -join '/'
    $prep = Avg ($s | ForEach-Object { $_.Prep }); $dr = Avg ($s | ForEach-Object { $_.Draws })
    $gfxv = @($s | Where-Object { $null -ne $_.Gfx }); $gpu = if ($gfxv.Count) { "$(F (Avg ($gfxv | ForEach-Object { $_.Gfx })) 2) / $(F (Avg ($gfxv | ForEach-Object { $_.Cmp })) 2)" } else { '-' }
    Say ("| {0} ({1}) | {2} | {3} | {4} ({5}) | {6} / {7} | {8} / {9} | {10} ({11}) | {12} |" -f $s[0].Mode, $renders, $b, $s.Count,
        (F (Avg ($s | ForEach-Object { $_.Fps }))), (F (($s | Measure-Object Fps -Maximum).Maximum)),
        (F (Avg ($s | ForEach-Object { $_.Med }))), (F (Avg ($s | ForEach-Object { $_.P99 }))),
        (F (Avg ($s | ForEach-Object { $_.JMed })) 2), (F (Avg ($s | ForEach-Object { $_.JP95 })) 2),
        (F $prep 2), (F ($(if ($dr) { $prep / ($dr / 1000) } else { 0 })) 2), $gpu)
}
Say ""

function KindTable($set, [string]$prop) {
    $sum = @{}
    foreach ($w in $set) { if ($w.$prop) { foreach ($k in $w.$prop.Keys) { $sum[$k] = $sum[$k] + $w.$prop[$k] } } }
    $n = [math]::Max(1, @($set | Where-Object { $_.$prop }).Count)
    $sum.GetEnumerator() | ForEach-Object { [pscustomobject]@{ Name = $_.Key; Ms = $_.Value / $n } } | Sort-Object Ms -Descending
}

if ($profileSeen) {
    Say "## Heaviest GPU work per mode and bucket (ms per frame, averaged over windows)"
    Say ""
    Say "> Kinds come from the per-window top-40 list, so a kind missing from a window counts as 0 there: light kinds are slightly under-stated."
    Say ""
    foreach ($g in $sorted) {
        $s = @($g.Group | Where-Object { $_.Kinds }); if ($s.Count -eq 0) { continue }
        Say "### $($s[0].Mode) / $(Bucket $s[0].Draws) (n=$($s.Count), GPU graphics queue $(F (Avg ($s | ForEach-Object { $_.Gfx })) 2) ms)"
        Say ""
        Say "| # | GPU kind | ms/frame |"
        Say "|---:|---|---:|"
        $i = 0
        foreach ($k in (KindTable $s 'Kinds' | Select-Object -First $Top)) { $i++; Say "| $i | ``$($k.Name)`` | $(F $k.Ms 3) |" }
        Say ""
        $d = @(KindTable $s 'Draw' | Select-Object -First 10)
        if ($d.Count) {
            Say ("Draws summed by last-stage (pixel) program, top 10: " + (($d | ForEach-Object { "``$($_.Name)`` $(F $_.Ms 3)" }) -join '; '))
            Say ""
        }
    }

    # Output-resolution fixed cost vs render-resolution scaling, across modes sharing a bucket.
    $byBucket = $world | Where-Object { $_.Kinds } | Group-Object { Bucket $_.Draws }
    foreach ($bg in $byBucket) {
        $modes = @($bg.Group | Group-Object Mode | Where-Object { $_.Count -ge 2 })
        if ($modes.Count -lt 2) { continue }
        Say "## Output-resolution (fixed) vs render-resolution (scaling) cost - bucket $($bg.Name)"
        Say ""
        $tables = @{}; foreach ($mg in $modes) { $tables[$mg.Name] = @{}; foreach ($k in (KindTable $mg.Group 'Kinds')) { $tables[$mg.Name][$k.Name] = $k.Ms } }
        $names = @($modes | ForEach-Object { $_.Name })
        $allKinds = @{}; foreach ($mn in $names) { foreach ($k in $tables[$mn].Keys) { $allKinds[$k] = [math]::Max([double]$allKinds[$k], $tables[$mn][$k]) } }
        Say ("| GPU kind | " + (($names | ForEach-Object { "$_ ms" }) -join ' | ') + " | low/high | tag |")
        Say ("|---|" + (($names | ForEach-Object { '---:' }) -join '|') + "|---:|---|")
        $fixedSum = @{}; foreach ($mn in $names) { $fixedSum[$mn] = 0.0 }
        foreach ($k in ($allKinds.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First $Top)) {
            $vals = $names | ForEach-Object { [double]$tables[$_][$k.Key] }
            $lo = ($vals | Measure-Object -Minimum).Minimum; $hiV = ($vals | Measure-Object -Maximum).Maximum
            $ratio = if ($hiV -gt 0) { $lo / $hiV } else { 1 }
            $tag = if ($hiV -lt 0.15) { 'tiny' } elseif ($ratio -ge 0.85) { 'fixed (output res)' } elseif ($ratio -le 0.65) { 'scales (render res)' } else { 'partly' }
            if ($tag -like 'fixed*') { for ($i = 0; $i -lt $names.Count; $i++) { $fixedSum[$names[$i]] += $vals[$i] } }
            Say ("| ``{0}`` | {1} | {2} | {3} |" -f $k.Key, (($vals | ForEach-Object { F $_ 3 }) -join ' | '), (F $ratio 2), $tag)
        }
        Say ""
        Say ("Fixed (output-resolution) cost among these kinds: " + (($names | ForEach-Object { "$_ $(F $fixedSum[$_] 2) ms" }) -join ', '))
        Say ""
    }
}

# ---------------------------------------------------------------- PresentMon
if ($PresentMon) {
    if (-not (Test-Path $PresentMon)) { throw "PresentMon CSV not found: $PresentMon" }
    $csv = Import-Csv $PresentMon
    $cols = $csv[0].PSObject.Properties.Name
    function Col([string[]]$cands) { foreach ($c in $cands) { if ($cols -contains $c) { return $c } }; return $null }
    $cApp = Col @('Application', 'ProcessName')
    if ($cApp) { $csv = @($csv | Where-Object { $_.$cApp -like 'tequila*' -or $_.$cApp -like 'game_scarlett*' }) }
    $cFt = Col @('MsBetweenPresents', 'FrameTime', 'MsBetweenAppStart')
    $cGb = Col @('MsGPUBusy', 'GPUBusy', 'MsGPUActive')
    $cGw = Col @('MsGPUWait', 'GPUWait')
    $cCb = Col @('MsCPUBusy', 'CPUBusy')
    $cT = Col @('CPUStartTime', 'TimeInSeconds', 'CPUStartQPCTime')
    $cDrop = Col @('Dropped')
    $num = { param($v) $d = 0.0; if ([double]::TryParse([string]$v, [Globalization.NumberStyles]::Float, $inv, [ref]$d)) { $d } else { [double]::NaN } }
    $ft = @($csv | ForEach-Object { & $num $_.$cFt } | Where-Object { -not [double]::IsNaN($_) -and $_ -gt 0 })
    Say "## PresentMon ($([IO.Path]::GetFileName($PresentMon)))"
    Say ""
    if ($ft.Count -eq 0) { Say "No usable frame-time column found (columns: $($cols -join ', '))." }
    else {
        $total = ($ft | Measure-Object -Sum).Sum
        $low1 = Avg (@($ft | Sort-Object -Descending | Select-Object -First ([math]::Max(1, [int]($ft.Count / 100)))))
        $jit = @(); for ($i = 1; $i -lt $ft.Count; $i++) { $jit += [math]::Abs($ft[$i] - $ft[$i - 1]) }
        Say "- Frames: $($ft.Count) over $(F ($total / 1000) 1) s; **$(F (1000 * $ft.Count / $total) 2) fps avg**; frame time median $(F (Median $ft) 2) ms, p95 $(F (Pct $ft 95) 2), p99 $(F (Pct $ft 99) 2), max $(F (($ft | Measure-Object -Maximum).Maximum) 1) ms; 1% low $(F (1000 / $low1) 2) fps"
        Say "- Frame-to-frame jitter: median $(F (Median $jit) 2) ms, p95 $(F (Pct $jit 95) 2) ms; frames > 50 ms: $(@($ft | Where-Object { $_ -gt 50 }).Count), > 100 ms: $(@($ft | Where-Object { $_ -gt 100 }).Count)"
        if ($cGb) {
            $pairs = @($csv | ForEach-Object { [pscustomobject]@{ Ft = (& $num $_.$cFt); Gb = (& $num $_.$cGb); Cb = $(if ($cCb) { & $num $_.$cCb } else { [double]::NaN }) } } | Where-Object { $_.Ft -gt 0 -and -not [double]::IsNaN($_.Gb) })
            $gb = @($pairs | ForEach-Object { $_.Gb })
            $bound = @($pairs | Where-Object { $_.Gb -ge 0.9 * $_.Ft }).Count
            Say "- **GPU busy ($cGb)**: median $(F (Median $gb) 2) ms vs frame $(F (Median $ft) 2) ms; **GPU-bound frames (busy >= 90% of frame): $(F (100 * $bound / [math]::Max(1, $pairs.Count)) 1)%**"
            if ($cCb) { Say "- CPU busy ($cCb): median $(F (Median @($pairs | Where-Object { -not [double]::IsNaN($_.Cb) } | ForEach-Object { $_.Cb })) 2) ms (CPU time per frame spent working; low vs frame time = CPU has slack)" }
        }
        if ($cGw) { Say "- GPU wait ($cGw): median $(F (Median @($csv | ForEach-Object { & $num $_.$cGw } | Where-Object { -not [double]::IsNaN($_) })) 2) ms" }
        if ($cDrop) { Say "- Dropped presents: $(@($csv | Where-Object { $_.$cDrop -eq '1' }).Count)" }
        if ($cT) {
            # Timeline in 30 s slices (column may be seconds or ms; detect by comparing with summed frame time).
            $t = @($csv | ForEach-Object { & $num $_.$cT })
            $span = ($t | Measure-Object -Maximum).Maximum - ($t | Measure-Object -Minimum).Minimum
            $scale = if ([math]::Abs($span - $total) -lt [math]::Abs($span - $total / 1000)) { 0.001 } else { 1.0 }
            $t0 = ($t | Measure-Object -Minimum).Minimum
            Say ""
            Say "| Slice (s) | fps | median ms | p99 ms | GPU busy median ms |"
            Say "|---|---:|---:|---:|---:|"
            $rows = for ($i = 0; $i -lt $csv.Count; $i++) { [pscustomobject]@{ S = [int][math]::Floor(($t[$i] - $t0) * $scale / 30); Ft = (& $num $csv[$i].$cFt); Gb = $(if ($cGb) { & $num $csv[$i].$cGb } else { [double]::NaN }) } }
            foreach ($sg in ($rows | Where-Object { $_.Ft -gt 0 } | Group-Object S | Sort-Object { [int]$_.Name })) {
                $f = @($sg.Group | ForEach-Object { $_.Ft }); $g = @($sg.Group | ForEach-Object { $_.Gb } | Where-Object { -not [double]::IsNaN($_) })
                Say ("| {0}-{1} | {2} | {3} | {4} | {5} |" -f ([int]$sg.Name * 30), ([int]$sg.Name * 30 + 30), (F (1000 * $f.Count / ($f | Measure-Object -Sum).Sum)), (F (Median $f) 1), (F (Pct $f 99) 1), $(if ($g.Count) { F (Median $g) 1 } else { '-' }))
            }
        }
    }
    Say ""
}

if ($Out) { [IO.File]::WriteAllLines($Out, $lines, (New-Object Text.UTF8Encoding($false))); Write-Host "`nWritten: $Out" }
