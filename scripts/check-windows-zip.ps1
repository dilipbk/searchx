<#
.SYNOPSIS
Checks a Windows download, the .zip or the .7z, as people get it: its checksum
file matches, it is within the size limits, it holds the Ferrolight folder and
nothing else, the app in it is compiled ahead of time with the core's DLL and
resources beside it, both built for the architecture named, and Ferrolight.exe
carries the version named. Extracts the app and prints the path of its
Ferrolight folder, so it can then be run.

.DESCRIPTION
    pwsh scripts/check-windows-zip.ps1 -Zip <folder>/Ferrolight-0.1.0-Windows-x64.zip -Version 0.1.0 -Arch x64 -Out <folder>

Fails, saying why, at the first check that does not hold. The version is read
from Ferrolight.exe's version resource, which only Windows reads, so the script
runs on Windows. A .7z is extracted with the tar.exe that Windows comes with,
whose library File Explorer uses too, so one that Windows cannot open fails here.
scripts/test-windows-release-scripts.ps1 tests it.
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

# The most each download and the unzipped app may take, in MB of 1,000,000 bytes, a
# little over what they take now (docs/research/notes/app_size.md). Raise one only
# for something worth its size, and say so in the pull request.
$limits = @{
    x64   = @{ '.zip' = 32; '.7z' = 19.5; Unzipped = 82 }
    arm64 = @{ '.zip' = 32; '.7z' = 19.5; Unzipped = 90 }
}[$Arch]
function Assert-Size([string] $what, [long] $bytes, [double] $limit) {
    if ($bytes -gt $limit * 1e6) { throw ("{0} takes {1:N2} MB, over its size limit of {2} MB" -f $what, ($bytes / 1e6), $limit) }
}

$name = Split-Path -Leaf $Zip
$kind = [System.IO.Path]::GetExtension($name)
if ($kind -cnotin '.zip', '.7z') { throw "$name is neither a .zip nor a .7z" }
if ($name -cne "Ferrolight-$Version-Windows-$Arch$kind") { throw "the download is named $name, not Ferrolight-$Version-Windows-$Arch$kind" }

# The checksum file, as shasum writes it, matching the zip.
$sumFile = "$Zip.sha256"
if (-not (Test-Path $sumFile)) { throw "$name.sha256 is missing" }
$line = ([System.IO.File]::ReadAllText($sumFile)).TrimEnd("`n")
$parts = [regex]::Match($line, '^([0-9a-f]{64})  (.+)$')
if (-not $parts.Success) { throw "$name.sha256 is not one line, `"<sha256>  <file>`"" }
if ($parts.Groups[2].Value -cne $name) { throw "$name.sha256 is for $($parts.Groups[2].Value)" }
$actual = (Get-FileHash -Algorithm SHA256 $Zip).Hash.ToLowerInvariant()
if ($parts.Groups[1].Value -cne $actual) { throw "$name's SHA-256 is $actual, not $($parts.Groups[1].Value) as $name.sha256 says" }

# One folder, Ferrolight, written with "/" in the zip.
if ($kind -eq '.zip') {
    $archive = [System.IO.Compression.ZipFile]::OpenRead($Zip)
    try {
        $outside = @($archive.Entries | Where-Object { -not $_.FullName.StartsWith('Ferrolight/') } | ForEach-Object FullName)
    }
    finally {
        $archive.Dispose()
    }
    if ($outside.Count -gt 0) { throw "the zip holds $($outside[0]) outside the Ferrolight folder" }
}

if (Test-Path $Out) { Remove-Item $Out -Recurse -Force }
if ($kind -eq '.zip') {
    [System.IO.Compression.ZipFile]::ExtractToDirectory($Zip, $Out)
}
else {
    New-Item -ItemType Directory $Out | Out-Null
    & "$env:SystemRoot\System32\tar.exe" -xf $Zip -C $Out
    if ($LASTEXITCODE -ne 0) { throw "Windows cannot extract $name (tar's exit code $LASTEXITCODE)" }
}
$outside = @(Get-ChildItem $Out -Force | Where-Object Name -cne 'Ferrolight')
if ($outside.Count -gt 0) { throw "$name holds $($outside[0].Name) outside the Ferrolight folder" }
$app = Join-Path $Out 'Ferrolight'
$files = @(Get-ChildItem $app -Recurse -File)
$symbols = @($files | Where-Object Extension -eq '.pdb')
if ($symbols.Count -gt 0) { throw "$name holds the debug symbols $($symbols[0].Name), which belong in the symbols zip" }

foreach ($file in 'Ferrolight.exe', 'ferrolight_ffi.dll', 'Ferrolight.pri') {
    if (-not (Test-Path (Join-Path $app $file))) { throw "$file is missing from $name" }
}
# Compiled ahead of time: no managed copy of the app beside the exe.
if (Test-Path (Join-Path $app 'Ferrolight.dll')) { throw "the app in $name is not compiled ahead of time" }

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

# Last, as the limits are for the right app: another architecture's differ.
$unzipped = ($files | Measure-Object -Property Length -Sum).Sum
Assert-Size $name (Get-Item $Zip).Length $limits[$kind]
Assert-Size 'the unzipped app' $unzipped $limits.Unzipped

Write-Host ("{0}: {6:N2} MB, checksum matches; {1} files, {2:N2} MB unzipped; Ferrolight.exe and ferrolight_ffi.dll for {3}; version {4} ({5})" -f `
    $name, $files.Count, ($unzipped / 1e6), $Arch, $Version, $info.FileVersion, ((Get-Item $Zip).Length / 1e6))
$app
