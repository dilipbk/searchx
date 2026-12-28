<#
.SYNOPSIS
Packs a published Windows app as the release publishes it: a .zip and a smaller
.7z, each with its SHA-256 checksum file beside it, and a zip of its debug
symbols. Prints the .zip's path.

.DESCRIPTION
    pwsh scripts/package-windows-app.ps1 -App <published app folder> -Version 0.1.0 -Arch x64 -Out <folder>

Writes <folder>/Ferrolight-<version>-Windows-<arch>.zip, holding one folder,
Ferrolight, with the app in it, so extracting it anywhere leaves the app in a
folder of its own (ADR 0007: unzip and run). Entries are written with "/", as the
zip format asks, so the zip also opens on a Mac or Linux PC. The .7z holds the
same folder, compressed with 7-Zip, which must be installed.

Beside each, <file>.sha256 is one line, "<sha256>  <file name>" and a newline, as
`shasum -a 256` writes it, so `shasum -a 256 -c` checks it and
scripts/render-release-notes.sh reads it. scripts/check-windows-zip.ps1 checks
them, and scripts/test-windows-release-scripts.ps1 tests the two scripts.

Debug symbols (.pdb) only help to read a crash, so people do not download them:
Ferrolight-<version>-Windows-<arch>-symbols.zip holds the app's and the core's.
The core's come from windows/native/win-<arch>, where
scripts/build-core-windows.ps1 puts them.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $App,
    [Parameter(Mandatory)] [ValidatePattern('^\d+\.\d+\.\d+$')] [string] $Version,
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch,
    [Parameter(Mandatory)] [string] $Out
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not (Test-Path (Join-Path $App 'Ferrolight.exe'))) { throw "$App holds no Ferrolight.exe" }
New-Item -ItemType Directory -Force $Out | Out-Null
$coreSymbols = Join-Path (Split-Path -Parent $PSScriptRoot) "windows/native/win-$Arch/ferrolight_ffi.pdb"
if (-not (Test-Path $coreSymbols)) { throw "$coreSymbols is missing; run scripts/build-core-windows.ps1 -Arch $Arch" }
$sevenZip = (Get-Command 7z -ErrorAction SilentlyContinue)?.Source ?? "$env:ProgramFiles\7-Zip\7z.exe"
if (-not (Test-Path $sevenZip)) { throw '7-Zip is not installed' }

$base = Join-Path (Resolve-Path $Out) "Ferrolight-$Version-Windows-$Arch"
$zip = "$base.zip"
$small = "$base.7z"
$symbolsZip = "$base-symbols.zip"
Remove-Item $zip, "$zip.sha256", $small, "$small.sha256", $symbolsZip -ErrorAction SilentlyContinue

# The app, under the folder name the downloads hold, and its symbols apart.
$staging = Join-Path ([System.IO.Path]::GetTempPath()) "ferrolight-package-$([guid]::NewGuid().ToString('N'))"
try {
    $folder = Join-Path $staging 'Ferrolight'
    $symbols = Join-Path $staging 'symbols'
    New-Item -ItemType Directory $staging, $symbols | Out-Null
    Copy-Item $App $folder -Recurse
    Get-ChildItem $folder -Recurse -Filter *.pdb | Move-Item -Destination $symbols
    Copy-Item $coreSymbols $symbols
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $smallest = [System.IO.Compression.CompressionLevel]::SmallestSize
    [System.IO.Compression.ZipFile]::CreateFromDirectory($folder, $zip, $smallest, $true)
    [System.IO.Compression.ZipFile]::CreateFromDirectory($symbols, $symbolsZip, $smallest, $false)

    # Only filters that every library reading .7z knows, as File Explorer has one of
    # its own: 7-Zip's newer ARM64 filter is left out, which costs about 2 MB there.
    $filter = @{ x64 = 'BCJ'; arm64 = 'off' }[$Arch]
    & $sevenZip a -t7z -mx=9 "-mf=$filter" -bso0 -bsp0 $small $folder
    if ($LASTEXITCODE -ne 0) { throw "7-Zip failed (exit code $LASTEXITCODE)" }
}
finally {
    Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
}

foreach ($file in $zip, $small) {
    $name = Split-Path -Leaf $file
    $hash = (Get-FileHash -Algorithm SHA256 $file).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText("$file.sha256", "$hash  $name`n", [System.Text.Encoding]::ASCII)
    Write-Host ("{0}: {1:N2} MB, SHA-256 {2}" -f $name, ((Get-Item $file).Length / 1e6), $hash)
}
Write-Host ("{0}: {1:N2} MB" -f (Split-Path -Leaf $symbolsZip), ((Get-Item $symbolsZip).Length / 1e6))
$zip
