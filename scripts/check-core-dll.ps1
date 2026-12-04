<#
.SYNOPSIS
Checks the core's DLL built by scripts/build-core-windows.ps1: it exports the
functions crates/ferrolight-ffi/include/ferrolight.h declares, nothing else but
the one named below that a dependency exports on ARM64, and needs no
C runtime DLL, so it runs on a Windows PC that has never installed one.

.DESCRIPTION
    pwsh scripts/check-core-dll.ps1               # this PC's architecture
    pwsh scripts/check-core-dll.ps1 -Arch arm64

Reads the DLL with llvm-readobj from rustup's llvm-tools component, which is
installed for the pinned toolchain if it is missing.
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64')]
    [string] $Arch = $(if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' })
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$dll = Join-Path $root "windows/native/win-$Arch/ferrolight_ffi.dll"
if (-not (Test-Path $dll)) {
    throw "No DLL at $dll; build it first with scripts/build-core-windows.ps1"
}

rustup component add llvm-tools | Out-Null
$sysroot = (rustc --print sysroot).Trim()
$hostTriple = ((rustc -vV) | Where-Object { $_ -like 'host:*' }).Substring(5).Trim()
$readobj = Join-Path $sysroot "lib/rustlib/$hostTriple/bin/llvm-readobj.exe"

# The functions the header declares: each declaration's line names one.
$header = Get-Content crates/ferrolight-ffi/include/ferrolight.h -Raw
$declared = [regex]::Matches($header, '(?m)^[A-Za-z].*?\b(ferrolight_[a-z0-9_]+)\(') |
    ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique

$exported = & $readobj --coff-exports $dll |
    Select-String '^\s*Name: (\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object -Unique

$imported = & $readobj --coff-imports $dll |
    Select-String '^\s*Name: (\S+\.dll)' | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object -Unique

Write-Host "Declared in the header: $($declared.Count)"
Write-Host "Exported by the DLL:    $($exported.Count)"
Write-Host "DLLs it imports from:   $($imported -join ', ')"

$failed = $false
$missing = $declared | Where-Object { $exported -notcontains $_ }
if ($missing) {
    Write-Host "::error::Declared in the header but not exported: $($missing -join ', ')"
    $failed = $true
}
# Exported by a dependency, not by the boundary, and never called by the app:
# on AArch64 the blake3 crate builds its NEON code in C, and that C calls back
# into blake3's Rust compression function, which blake3 therefore declares
# #[no_mangle] extern "C" (its ffi_neon.rs); a DLL exports every such function.
$fromDependencies = @('blake3_compress_in_place_portable')
$extra = $exported | Where-Object { $declared -notcontains $_ -and $fromDependencies -notcontains $_ }
if ($extra) {
    Write-Host "::error::Exported but not declared in the header: $($extra -join ', ')"
    $failed = $true
}
# The Visual C++ runtime and the Universal CRT's API sets: none may be needed.
$runtime = $imported | Where-Object { $_ -match '^(vcruntime|msvcp|ucrtbase|api-ms-win-crt-)' }
if ($runtime) {
    Write-Host "::error::The DLL needs a C runtime DLL: $($runtime -join ', ')"
    $failed = $true
}
if ($failed) {
    exit 1
}
Write-Host 'The DLL exports the header''s functions, and nothing else but what is listed above, and needs no C runtime DLL.'
