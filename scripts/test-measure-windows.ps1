<#
.SYNOPSIS
Tests scripts/measure-windows.ps1 and scripts/run-with-watchdog.ps1 without
measuring anything: the options, -Quick and what overrides it, a refused value,
the lines naming the PC (and nothing personal in them), that a run which fails
removes its workspace and a tree an earlier run left, and the watchdog: what it
relays, the arguments it passes, the status it returns, and that a program that
never ends is stopped with a hang file that names no one.

.DESCRIPTION
    pwsh scripts/test-measure-windows.ps1

CI runs it on x64 and ARM64, before the quick measurement.
#>
#Requires -Version 7.4
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$measure = Join-Path $PSScriptRoot 'measure-windows.ps1'
$watchdog = Join-Path $PSScriptRoot 'run-with-watchdog.ps1'
$work = Join-Path ([System.IO.Path]::GetTempPath()) "ferrolight-test-measure-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory $work | Out-Null
$failures = 0

function Pass([string] $what) { Write-Host "ok    $what" }
function Fail([string] $what) { Write-Host "FAIL  $what"; $script:failures++ }
function Check([bool] $passed, [string] $what) { if ($passed) { Pass $what } else { Fail $what } }

# Runs a script in a new pwsh, as a person runs it; its output, one string, and its exit code.
function Invoke-Script([string] $script, [string[]] $arguments) {
    $output = & pwsh -NoProfile -NonInteractive -File $script @arguments 2>&1 | Out-String
    @{ Output = $output; Status = $LASTEXITCODE }
}

# Runs the watchdog here, as measure-windows.ps1 does; everything it printed, and its exit code.
function Invoke-Watchdog([int] $limit, [string] $report, [string] $file, [string[]] $arguments) {
    $global:LASTEXITCODE = 0
    $output = & $watchdog -Limit $limit -Report $report -FilePath $file -ArgumentList $arguments *>&1 | Out-String
    @{ Output = $output; Status = $LASTEXITCODE }
}

try {
    # Options.
    $full = Invoke-Script $measure @('-DryRun')
    Check ($full.Output -match 'files: 500000' -and $full.Output -match 'runs: 30' -and $full.Output -match 'idle: 180' -and $full.Output -match 'crawl: yes') `
        'by default: 500,000 files, 30 runs, 180 s idle readings, and the crawl measurement'
    $quick = Invoke-Script $measure @('-DryRun', '-Quick')
    Check ($quick.Output -match 'files: 20000' -and $quick.Output -match 'runs: 10' -and $quick.Output -match 'idle: 20' -and $quick.Output -match 'crawl: no') `
        '-Quick: 20,000 files, 10 runs, 20 s idle readings, no crawl measurement'
    $given = Invoke-Script $measure @('-DryRun', '-Quick', '-Files', '30000', '-Idle', '5')
    Check ($given.Output -match 'files: 30000' -and $given.Output -match 'idle: 5' -and $given.Output -match 'runs: 10') 'values given beside -Quick are kept'
    $noCore = Invoke-Script $measure @('-DryRun', '-NoCore', '-NoBuild')
    Check ($noCore.Output -match 'core: no' -and $noCore.Output -match 'crawl: no' -and $noCore.Output -match 'build: no') '-NoCore and -NoBuild skip the core tests and the build'
    $refused = Invoke-Script $measure @('-DryRun', '-Files', '0')
    Check ($refused.Status -ne 0 -and $refused.Output -match 'Files') '-Files 0 is refused'

    # The PC, named without anything personal.
    $named = $full.Output
    foreach ($key in 'processor', 'memory', 'windows', 'arch') {
        Check ($named -match "measure: machine\.$key=\S") "the PC's $key is given"
    }
    Check ($named -match 'measure: run\.commit=[0-9a-f]{12}') 'the commit measured is given'
    if ($named -notmatch 'measure: machine\.processor=\S' -or $named -notmatch 'measure: run\.commit=') {
        Write-Host "What -DryRun printed (exit code $($full.Status)):"
        Write-Host $named
    }
    $machineLines = @($named -split "`r?`n" | Where-Object { $_ -match '^measure: ' })
    foreach ($personal in @($env:COMPUTERNAME, $env:USERNAME, $env:USERDOMAIN) | Where-Object { $_ -and $_.Length -ge 3 }) {
        $naming = @($machineLines | Where-Object { $_ -match "(?i)\b$([regex]::Escape($personal))\b" })
        Check ($naming.Count -eq 0) "no line names this PC's or this person's names ($($naming -join '; '))"
    }

    # A run that fails takes its workspace with it, and a tree an earlier run left.
    $left = Join-Path ([System.IO.Path]::GetTempPath()) "ferrolight-measure-left$([guid]::NewGuid().ToString('N').Substring(0, 8))"
    New-Item -ItemType Directory (Join-Path $left 'measure/home/work 1') -Force | Out-Null
    Set-Content (Join-Path $left 'measure/home/work 1/report 1.pdf') ''
    $before = @(Get-ChildItem ([System.IO.Path]::GetTempPath()) -Directory -Filter 'ferrolight-measure-*' | ForEach-Object FullName | Where-Object { $_ -ne $left })
    $failed = Invoke-Script $measure @('-NoCore', '-AppPath', (Join-Path $work 'no app here'), '-Output', (Join-Path $work 'out'))
    Check ($failed.Status -ne 0 -and $failed.Output -match 'is missing') 'a run with no app to measure fails, saying so'
    Check (-not (Test-Path $left)) 'a tree an earlier run left is removed'
    $after = @(Get-ChildItem ([System.IO.Path]::GetTempPath()) -Directory -Filter 'ferrolight-measure-*' | ForEach-Object FullName | Where-Object { $_ -notin $before })
    Check (@($after).Count -eq 0) "the failed run removed its workspace ($(@($after) -join ', '))"
    Check (-not (Test-Path (Join-Path $work 'out/ferrolight-performance-*.md'))) 'a failed run writes no report'

    # The watchdog: what it relays, the arguments it passes, the status it returns.
    $echo = Join-Path $work 'echo.ps1'
    Set-Content $echo @'
foreach ($argument in $args) { Write-Output "argument: [$argument]" }
[Console]::Error.WriteLine('to standard error')
exit 3
'@
    $relayed = Invoke-Watchdog 60 (Join-Path $work 'unused.txt') 'pwsh' @('-NoProfile', '-File', $echo, 'a b', 'c"d', 'e\', '--measure')
    Check ($relayed.Status -eq 3) "the watchdog exits with the program's own status ($($relayed.Status))"
    Check ($relayed.Output.Contains('argument: [a b]') -and $relayed.Output.Contains('argument: [c"d]') -and $relayed.Output.Contains('argument: [e\]') -and $relayed.Output.Contains('argument: [--measure]')) `
        'the watchdog passes each argument whole, spaces, quotes and backslashes too'
    Check ($relayed.Output.Contains('to standard error')) 'the watchdog relays standard error too'
    Check (-not (Test-Path (Join-Path $work 'unused.txt'))) 'a program that ends in time leaves no hang file'

    # A program that never ends: stopped, with what its threads were doing, naming no one.
    $stuck = Join-Path $work 'stuck.ps1'
    Set-Content $stuck @'
Write-Output 'started, and now waiting forever'
while ($true) { Start-Sleep -Seconds 1 }
'@
    $hang = Join-Path $work 'hang.txt'
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $stopped = Invoke-Watchdog 5 $hang 'pwsh' @('-NoProfile', '-File', $stuck)
    Check ($stopped.Status -eq 124) "a program still running after the limit is stopped with status 124 ($($stopped.Status))"
    Check ($clock.Elapsed.TotalSeconds -lt 60) "it was stopped soon after the limit ($([int]$clock.Elapsed.TotalSeconds) s)"
    Check ($stopped.Output.Contains('started, and now waiting forever')) 'its output was relayed while it ran'
    $text = if (Test-Path $hang) { Get-Content -Raw $hang } else { '' }
    Check ($text.Contains('Threads:') -and $text -match '\d+ s') 'the hang file lists its threads and their processor time'
    Check ($text.Contains('Last line it printed: started, and now waiting forever')) 'the hang file gives the last line it printed'
    Check ($text.Contains('Libraries loaded:')) 'the hang file lists the libraries it loaded'
    Check (-not $text.Contains([Environment]::GetFolderPath('UserProfile'))) 'the hang file writes the user folder as ~'
    $left = @(Get-CimInstance Win32_Process -Filter "Name = 'pwsh.exe'" | Where-Object { "$($_.CommandLine)".Contains($stuck) })
    Check ($left.Count -eq 0) 'the stuck program is not left running'
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($failures -gt 0) {
    Write-Host "$failures failed"
    exit 1
}
Write-Host 'all passed'
exit 0
