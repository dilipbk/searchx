<#
.SYNOPSIS
Measures Ferrolight's speed, memory and idle numbers on this PC and writes them,
beside their targets, as a Markdown table to paste into docs/PERFORMANCE.md.
See that page for what each number means. The Windows counterpart of
scripts/measure-macos.sh.

.DESCRIPTION
Run from anywhere on Windows 11, in PowerShell 7.4 or later, with rustup, Visual
Studio's C++ build tools and the .NET 11 SDK installed (see windows/README.md):

    pwsh scripts/measure-windows.ps1

It builds the core and the app in release mode, as they ship; runs the search
core's speed gate and crawl measurement; writes a tree of 500,000 empty files in
a new folder under the temporary folder; and runs the app with --measure over
it. The app indexes the tree (never your user folder), shows its panel 30 times
and types a Query into it each time, then sits hidden for two readings of three
minutes. Leave the PC alone meanwhile, unlocked. It keeps the PC and display
awake while the app measures, and if the app hangs it records what the app's
threads were doing in a ferrolight-hang file beside the report.

It needs no administrator and asks for nothing. It never reads or writes your
Ferrolight's index, settings or clipboard history, the clipboard, the Run key
or your hotkey: the app gets a data folder of its own in the temporary folder.
It makes no network request beyond what building downloads. It removes
everything it wrote except the report, however it ends; a tree left by a run
that could not clean up (the window closed, the PC lost power) is removed at
the next run's start.

.PARAMETER Quick
A check that it works: 20,000 files, 10 runs, 20-second idle readings, no crawl
measurement. Not for publishing.

.PARAMETER NoBuild
Use the app already published in windows/build/measure-app by an earlier run.

.PARAMETER NoCore
Skip the search core's speed gate and crawl measurement.

.PARAMETER Files
Files in the tree (default 500,000). The memory target is judged only with 500,000 or more.

.PARAMETER Runs
Times the panel is shown, each time with a Query typed into it (default 30).

.PARAMETER Idle
Seconds of each idle reading (default 180).

.PARAMETER Output
Where the report goes (default windows/build/performance).

.PARAMETER AppPath
A folder holding a published Ferrolight.exe to measure instead of building one, as CI passes.

.PARAMETER DryRun
Print what would be measured, and the lines naming this PC, then stop. For the script's tests.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [switch] $Quick,
    [switch] $NoBuild,
    [switch] $NoCore,
    [ValidateRange(1, [int]::MaxValue)] [int] $Files = 500000,
    [ValidateRange(1, [int]::MaxValue)] [int] $Runs = 30,
    [ValidateRange(1, [int]::MaxValue)] [int] $Idle = 180,
    [string] $Output,
    [string] $AppPath,
    [switch] $DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
if (-not $Output) { $Output = Join-Path $root 'windows/build/performance' }
$crawl = $true
$mode = 'full'
if ($Quick) {
    # Values given beside -Quick are kept, as on the Mac when they come after --quick.
    if (-not $PSBoundParameters.ContainsKey('Files')) { $Files = 20000 }
    if (-not $PSBoundParameters.ContainsKey('Runs')) { $Runs = 10 }
    if (-not $PSBoundParameters.ContainsKey('Idle')) { $Idle = 20 }
    $crawl = $false
    $mode = 'quick'
}
$arch = if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' }

# The PC, by maker, model, processor, memory, Windows version and architecture only:
# never its name, its serial number, the domain or the user's name.
function Get-MachineLines {
    $system = Get-CimInstance Win32_ComputerSystem
    # What boards that were never given a name say instead of one.
    $unnamed = '^(|System manufacturer|System Product Name|To be filled by O\.E\.M\.|Default string|O\.E\.M\.|None)$'
    $maker = "$($system.Manufacturer)".Trim()
    $model = "$($system.Model)".Trim()
    # Each value read by its name: reading the whole key fails where it holds a value PowerShell cannot convert.
    $processor = "$([Microsoft.Win32.Registry]::GetValue('HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0', 'ProcessorNameString', ''))".Trim() -replace '\s+', ' '
    $memory = '{0} GB' -f [math]::Round($system.TotalPhysicalMemory / 1GB)
    $version = @{}
    foreach ($name in 'CurrentBuild', 'UBR', 'DisplayVersion', 'InstallationType', 'EditionID', 'ProductName') {
        $version[$name] = "$([Microsoft.Win32.Registry]::GetValue('HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion', $name, ''))"
    }
    $build = "$($version.CurrentBuild).$($version.UBR)"
    $release = if ($version.DisplayVersion) { " $($version.DisplayVersion)" } else { '' }
    $windows = if ($version.InstallationType -eq 'Client') {
        # ProductName still says Windows 10 on Windows 11; the build tells them apart.
        $name = if ([int]$version.CurrentBuild -ge 22000) { 'Windows 11' } else { 'Windows 10' }
        $edition = switch ($version.EditionID) { 'Core' { 'Home' } 'Professional' { 'Pro' } default { $version.EditionID } }
        "$name $edition$release (build $build)"
    }
    else {
        "$($version.ProductName)$release (build $build)"
    }
    Push-Location $root
    try {
        $commit = (git rev-parse --short=12 HEAD 2>$null)
        if (-not $commit) { $commit = 'unknown' }
        $dirty = [bool](git status --porcelain --untracked-files=no 2>$null)
    }
    finally {
        Pop-Location
    }
    if ($maker -notmatch $unnamed) { "measure: machine.maker=$maker" }
    if ($model -notmatch $unnamed) { "measure: machine.model=$model" }
    "measure: machine.processor=$processor"
    "measure: machine.memory=$memory"
    "measure: machine.windows=$windows"
    "measure: machine.arch=$arch"
    "measure: run.commit=$commit"
    "measure: run.dirty=$($dirty.ToString().ToLowerInvariant())"
    "measure: run.date=$(Get-Date -Format 'yyyy-MM-dd')"
    "measure: run.mode=$mode"
}

if ($DryRun) {
    Write-Host "files: $Files"
    Write-Host "runs: $Runs"
    Write-Host "idle: $Idle"
    Write-Host "crawl: $(if ($crawl -and -not $NoCore) { 'yes' } else { 'no' })"
    Write-Host "core: $(if ($NoCore) { 'no' } else { 'yes' })"
    Write-Host "build: $(if ($NoBuild -or $AppPath) { 'no' } else { 'yes' })"
    Write-Host "output: $Output"
    Get-MachineLines | ForEach-Object { Write-Host $_ }
    return
}

if (-not $IsWindows) { throw 'this measures the Windows app; run it on Windows' }

$temp = [System.IO.Path]::GetTempPath()
# Trees left by a run that could not clean up, unless a Ferrolight still running was started over one.
$running = @(Get-CimInstance Win32_Process -Filter "Name = 'Ferrolight.exe'" -ErrorAction SilentlyContinue | ForEach-Object { "$($_.CommandLine)" })
foreach ($left in Get-ChildItem -LiteralPath $temp -Directory -Filter 'ferrolight-measure-*' -ErrorAction SilentlyContinue) {
    if ($running | Where-Object { $_.Contains($left.FullName, [StringComparison]::OrdinalIgnoreCase) }) { continue }
    Write-Host "Removing a tree left by an earlier run: $($left.FullName)"
    try { [System.IO.Directory]::Delete($left.FullName, $true) } catch { Write-Host "note: could not remove it all ($($_.Exception.Message))" }
}

# Everything is written in one new folder, removed however the script ends.
$scratch = Join-Path $temp "ferrolight-measure-$([guid]::NewGuid().ToString('N').Substring(0, 12))"
$workspace = Join-Path $scratch 'measure'
$inputs = Join-Path $scratch 'inputs'
try {
    New-Item -ItemType Directory $workspace, $inputs -Force | Out-Null
    New-Item -ItemType Directory $Output -Force | Out-Null
    # Marked so Windows Search leaves the tree alone, as .noindex keeps Spotlight from it on the Mac.
    $folder = Get-Item -LiteralPath $scratch
    $folder.Attributes = $folder.Attributes -bor [System.IO.FileAttributes]::NotContentIndexed

    if ($AppPath) {
        $app = $AppPath
    }
    else {
        $app = Join-Path $root 'windows/build/measure-app'
        if (-not $NoBuild) {
            & (Join-Path $PSScriptRoot 'build-core-windows.ps1') -Arch $arch
            Push-Location (Join-Path $root 'windows')
            try {
                $PSNativeCommandUseErrorActionPreference = $true
                dotnet publish src/Ferrolight.App -c Release -r "win-$arch" -o $app
            }
            finally {
                $PSNativeCommandUseErrorActionPreference = $false
                Pop-Location
            }
        }
    }
    $exe = Join-Path $app 'Ferrolight.exe'
    if (-not (Test-Path -LiteralPath $exe)) { throw "$exe is missing; run without -NoBuild" }

    $machine = Join-Path $inputs 'machine.txt'
    $lines = @(Get-MachineLines)
    [System.IO.File]::WriteAllLines($machine, [string[]]$lines)
    $lines | ForEach-Object { Write-Host $_ }
    $includes = @('--include', $machine)

    # The search core, measured by its own tests. A missed target is reported, not
    # fatal: the tests print their numbers before they check them.
    if (-not $NoCore) {
        $tests = @(@{ Name = 'speed_gate'; Title = 'Search core speed gate' })
        if ($crawl) { $tests += @{ Name = 'crawl'; Title = 'Crawl measurement' } }
        Push-Location $root
        try {
            foreach ($test in $tests) {
                Write-Host "== $($test.Title)"
                $file = Join-Path $inputs "$($test.Name).txt"
                cargo test --release -p ferrolight-core --test $test.Name -- --ignored --nocapture *> $file
                if ($LASTEXITCODE -ne 0) { Write-Host "note: the $($test.Name -replace '_', ' ') failed; see the report" }
                Select-String -LiteralPath $file -Pattern '^measure: ' | ForEach-Object { Write-Host $_.Line }
                $includes += '--include', $file
            }
        }
        finally {
            Pop-Location
        }
    }

    $watchdog = Join-Path $PSScriptRoot 'run-with-watchdog.ps1'
    $stamp = Get-Date -Format 'yyyy-MM-dd-HHmmss'

    # The tree is written by a process of its own, so that writing it leaves nothing
    # in the measured app's memory. Microsoft Defender looks at each file as it is
    # made, which can slow this step, but not what is measured after it.
    Write-Host "== Writing $Files files"
    & $watchdog -Limit 3600 -Report (Join-Path $Output "ferrolight-hang-$stamp.txt") -FilePath $exe `
        -ArgumentList '--measure', '--write-tree', '--workspace', $workspace, '--files', $Files
    if ($LASTEXITCODE -ne 0) { throw "the tree could not be written (exit code $LASTEXITCODE)" }

    $report = Join-Path $Output "ferrolight-performance-$stamp.md"
    Write-Host ("== Measuring the app (about {0} minutes; leave the PC alone)" -f [math]::Ceiling(($Idle * 2 + $Runs * 2 + 60) / 60))
    # Far longer than a run takes; past it the app is taken to be stuck, and what its
    # threads were doing is written beside the report.
    $limit = $Idle * 2 + $Runs * 15 + 420
    & $watchdog -Limit $limit -Report (Join-Path $Output "ferrolight-hang-$stamp.txt") -FilePath $exe `
        -ArgumentList (@('--measure', '--workspace', $workspace, '--files', $Files, '--runs', $Runs, '--idle', $Idle) + $includes + @('--report', $report))
    $status = $LASTEXITCODE
    if ($status -ne 0) { throw "the measurement failed (exit code $status)" }

    Write-Host ''
    Write-Host "Wrote $report"
}
finally {
    if (Test-Path -LiteralPath $scratch) {
        Write-Host 'Removing the tree…'
        try {
            [System.IO.Directory]::Delete($scratch, $true)
        }
        catch {
            Write-Host "note: some of $scratch could not be removed ($($_.Exception.Message)); the next run removes it"
        }
    }
}
