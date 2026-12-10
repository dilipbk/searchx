<#
.SYNOPSIS
Zips a published Windows app as the release publishes it, and writes its
SHA-256 checksum file beside it. Prints the zip's path.

.DESCRIPTION
    pwsh scripts/package-windows-app.ps1 -App <published app folder> -Version 0.1.0 -Arch x64 -Out <folder>

Writes <folder>/Ferrolight-<version>-Windows-<arch>.zip, holding one folder,
Ferrolight, with the app in it, so extracting it anywhere leaves the app in a
folder of its own (ADR 0007: unzip and run). Entries are written with "/", as the
zip format asks, so the zip also opens on a Mac or Linux PC.

Beside it, <zip>.sha256 is one line, "<sha256>  <zip name>" and a newline, as
`shasum -a 256` writes it, so `shasum -a 256 -c` checks it and
scripts/render-release-notes.sh reads it. scripts/check-windows-zip.ps1 checks
both, and scripts/test-windows-release-scripts.ps1 tests the two scripts.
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
$name = "Ferrolight-$Version-Windows-$Arch.zip"
$zip = Join-Path (Resolve-Path $Out) $name
Remove-Item $zip, "$zip.sha256" -ErrorAction SilentlyContinue

# The app, under the folder name the zip holds.
$staging = Join-Path ([System.IO.Path]::GetTempPath()) "ferrolight-package-$([guid]::NewGuid().ToString('N'))"
try {
    $folder = Join-Path $staging 'Ferrolight'
    New-Item -ItemType Directory $staging | Out-Null
    Copy-Item $App $folder -Recurse
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::CreateFromDirectory($folder, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $true)
}
finally {
    Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
}

$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
[System.IO.File]::WriteAllText("$zip.sha256", "$hash  $name`n", [System.Text.Encoding]::ASCII)
Write-Host ("{0}: {1:N1} MB, SHA-256 {2}" -f $name, ((Get-Item $zip).Length / 1MB), $hash)
$zip
