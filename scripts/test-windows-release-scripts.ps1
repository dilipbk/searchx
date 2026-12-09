<#
.SYNOPSIS
Tests scripts/package-windows-app.ps1 and scripts/check-windows-zip.ps1 on a
published app: the zip and its checksum file are made as the release publishes
them, the check passes for them, and it refuses a zip for the other architecture
or another version, a checksum file that does not match, and a zip with the
core's DLL missing.

.DESCRIPTION
    pwsh scripts/test-windows-release-scripts.ps1 -App <published app folder> -Version 0.0.0 -Arch x64

CI runs it on the app it publishes, on x64 and ARM64. The version is the one the
app was published with.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $App,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$package = Join-Path $PSScriptRoot 'package-windows-app.ps1'
$check = Join-Path $PSScriptRoot 'check-windows-zip.ps1'
$work = Join-Path ([System.IO.Path]::GetTempPath()) "ferrolight-release-scripts-$([guid]::NewGuid().ToString('N'))"
$failures = 0

function Pass([string] $what) { Write-Host "ok    $what" }
function Fail([string] $what) { Write-Host "FAIL  $what"; $script:failures++ }

# Runs the check, and says whether it passed and, if not, why.
function Invoke-Check([string] $zip, [string] $version, [string] $arch) {
    try {
        $null = & $check -Zip $zip -Version $version -Arch $arch -Out (Join-Path $work "checked-$([guid]::NewGuid().ToString('N'))")
        return @{ Passed = $true; Reason = '' }
    }
    catch {
        return @{ Passed = $false; Reason = $_.Exception.Message }
    }
}

try {
    $out = Join-Path $work 'release'
    $zip = & $package -App $App -Version $Version -Arch $Arch -Out $out
    $name = "Ferrolight-$Version-Windows-$Arch.zip"
    if ((Split-Path -Leaf $zip) -eq $name -and (Test-Path $zip)) { Pass "the zip is named $name" } else { Fail "the zip is $zip, not $name" }

    $sumFile = "$zip.sha256"
    $expected = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
    $bytes = [System.IO.File]::ReadAllBytes($sumFile)
    $text = [System.Text.Encoding]::ASCII.GetString($bytes)
    if ($text -ceq "$expected  $name`n") { Pass 'the checksum file is one line, "<sha256>  <zip>", as shasum writes it' } else { Fail "the checksum file holds '$text'" }

    $entries = [System.IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $names = @($entries.Entries | ForEach-Object FullName)
    }
    finally {
        $entries.Dispose()
    }
    $outside = @($names | Where-Object { -not $_.StartsWith('Ferrolight/') })
    if ($outside.Count -eq 0) { Pass "every one of its $($names.Count) entries is in the Ferrolight folder, written with /" } else { Fail "entries outside the Ferrolight folder: $($outside[0..([Math]::Min(4, $outside.Count - 1))] -join ', ')" }

    $result = Invoke-Check $zip $Version $Arch
    if ($result.Passed) { Pass 'the check passes for the zip as it is made' } else { Fail "the check refused the zip as it is made: $($result.Reason)" }

    # Renamed, with a checksum file to match, so only what is inside it can give it away.
    function Copy-As([string] $version, [string] $arch) {
        $folder = Join-Path $work "as-$version-$arch"
        New-Item -ItemType Directory $folder | Out-Null
        $renamed = Join-Path $folder "Ferrolight-$version-Windows-$arch.zip"
        Copy-Item $zip $renamed
        [System.IO.File]::WriteAllText("$renamed.sha256", "$expected  $(Split-Path -Leaf $renamed)`n", [System.Text.Encoding]::ASCII)
        $renamed
    }

    $other = if ($Arch -eq 'x64') { 'arm64' } else { 'x64' }
    $result = Invoke-Check (Copy-As $Version $other) $Version $other
    if (-not $result.Passed -and $result.Reason -match "built for $Arch, not $other") { Pass "the check refuses it, renamed, as a $other zip ($($result.Reason))" } else { Fail "the check did not refuse the $Arch app as a $other one by its build: $($result.Reason)" }

    $result = Invoke-Check (Copy-As '9.8.7' $Arch) '9.8.7' $Arch
    if (-not $result.Passed -and $result.Reason -match 'version') { Pass "the check refuses it, renamed, as version 9.8.7 ($($result.Reason))" } else { Fail "the check did not refuse it as version 9.8.7 by its version: $($result.Reason)" }

    $result = Invoke-Check $zip $Version $other
    if (-not $result.Passed) { Pass "the check refuses a zip whose name is for $Arch as a $other one ($($result.Reason))" } else { Fail "the check passed a zip named for $Arch as a $other one" }

    $tampered = Join-Path $work 'tampered'
    New-Item -ItemType Directory $tampered | Out-Null
    Copy-Item $zip $tampered
    [System.IO.File]::WriteAllText((Join-Path $tampered "$name.sha256"), "$('0' * 64)  $name`n")
    $result = Invoke-Check (Join-Path $tampered $name) $Version $Arch
    if (-not $result.Passed) { Pass "the check refuses a checksum file that does not match ($($result.Reason))" } else { Fail 'the check passed a checksum file that does not match' }

    $withoutCore = Join-Path $work 'without-core'
    Copy-Item $App $withoutCore -Recurse
    Remove-Item (Join-Path $withoutCore 'ferrolight_ffi.dll')
    $broken = & $package -App $withoutCore -Version $Version -Arch $Arch -Out (Join-Path $work 'broken')
    $result = Invoke-Check $broken $Version $Arch
    if (-not $result.Passed) { Pass "the check refuses a zip without the core's DLL ($($result.Reason))" } else { Fail "the check passed a zip without the core's DLL" }
}
finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failures -gt 0) { throw "$failures checks failed" }
Write-Host 'All checks passed.'
