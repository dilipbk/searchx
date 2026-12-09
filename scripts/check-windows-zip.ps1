<#
.SYNOPSIS
Checks a Windows zip as people get it: its checksum file matches, it holds the
Ferrolight folder and nothing else, the app in it is compiled ahead of time with
the core's DLL and resources beside it, both built for the architecture named,
and Ferrolight.exe carries the version named. Extracts the app and prints the
path of its Ferrolight folder, so it can then be run.

.DESCRIPTION
    pwsh scripts/check-windows-zip.ps1 -Zip <folder>/Ferrolight-0.1.0-Windows-x64.zip -Version 0.1.0 -Arch x64 -Out <folder>

Fails, saying why, at the first check that does not hold. The version is read
from Ferrolight.exe's version resource, which only Windows reads, so the script
runs on Windows. scripts/test-windows-release-scripts.ps1 tests it.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Zip,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch,
    [Parameter(Mandatory)] [string] $Out
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$name = Split-Path -Leaf $Zip
if ($name -cne "Ferrolight-$Version-Windows-$Arch.zip") { throw "the zip is named $name, not Ferrolight-$Version-Windows-$Arch.zip" }

# The checksum file, as shasum writes it, matching the zip.
$sumFile = "$Zip.sha256"
if (-not (Test-Path $sumFile)) { throw "$name.sha256 is missing" }
$line = ([System.IO.File]::ReadAllText($sumFile)).TrimEnd("`n")
$parts = [regex]::Match($line, '^([0-9a-f]{64})  (.+)$')
if (-not $parts.Success) { throw "$name.sha256 is not one line, `"<sha256>  <zip>`"" }
if ($parts.Groups[2].Value -cne $name) { throw "$name.sha256 is for $($parts.Groups[2].Value)" }
$actual = (Get-FileHash -Algorithm SHA256 $Zip).Hash.ToLowerInvariant()
if ($parts.Groups[1].Value -cne $actual) { throw "$name's SHA-256 is $actual, not $($parts.Groups[1].Value) as $name.sha256 says" }

# One folder, Ferrolight, written with "/".
$archive = [System.IO.Compression.ZipFile]::OpenRead($Zip)
try {
    $outside = @($archive.Entries | Where-Object { -not $_.FullName.StartsWith('Ferrolight/') } | ForEach-Object FullName)
}
finally {
    $archive.Dispose()
}
if ($outside.Count -gt 0) { throw "the zip holds $($outside[0]) outside the Ferrolight folder" }

if (Test-Path $Out) { Remove-Item $Out -Recurse -Force }
[System.IO.Compression.ZipFile]::ExtractToDirectory($Zip, $Out)
$app = Join-Path $Out 'Ferrolight'

foreach ($file in 'Ferrolight.exe', 'ferrolight_ffi.dll', 'Ferrolight.pri') {
    if (-not (Test-Path (Join-Path $app $file))) { throw "$file is missing from the zip" }
}
# Compiled ahead of time: no managed copy of the app beside the exe.
if (Test-Path (Join-Path $app 'Ferrolight.dll')) { throw 'the app in the zip is not compiled ahead of time' }

# The machine a PE file is built for, from its COFF header.
function Get-Machine([string] $path) {
    $stream = [System.IO.File]::OpenRead($path)
    try {
        $reader = [System.IO.BinaryReader]::new($stream)
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "$(Split-Path -Leaf $path) is not a Windows program" }
        $stream.Position = 0x3C
        $stream.Position = $reader.ReadInt32()
        if ($reader.ReadUInt32() -ne 0x00004550) { throw "$(Split-Path -Leaf $path) has no PE header" }
        $machine = $reader.ReadUInt16()
    }
    finally {
        $stream.Dispose()
    }
    switch ($machine) {
        0x8664 { 'x64' }
        0xAA64 { 'arm64' }
        0x014C { 'x86' }
        default { '0x{0:X4}' -f $machine }
    }
}
foreach ($file in 'Ferrolight.exe', 'ferrolight_ffi.dll') {
    $machine = Get-Machine (Join-Path $app $file)
    if ($machine -ne $Arch) { throw "$file is built for $machine, not $Arch" }
}

# The version, as Windows shows it in the file's properties and as the app reads it.
$info = (Get-Item (Join-Path $app 'Ferrolight.exe')).VersionInfo
$product = "$($info.ProductVersion)".Split('+')[0]
if ($product -cne $Version) { throw "Ferrolight.exe's product version is '$($info.ProductVersion)', not $Version" }
if ("$($info.FileVersion)" -cne "$Version.0") { throw "Ferrolight.exe's file version is '$($info.FileVersion)', not $Version.0" }

$files = @(Get-ChildItem $app -Recurse -File)
Write-Host ("{0}: checksum matches; {1} files, {2:N1} MB unzipped; Ferrolight.exe and ferrolight_ffi.dll for {3}; version {4} ({5})" -f `
    $name, $files.Count, (($files | Measure-Object -Property Length -Sum).Sum / 1MB), $Arch, $Version, $info.FileVersion)
$app
