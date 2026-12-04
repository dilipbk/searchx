<#
.SYNOPSIS
Builds the Ferrolight core's C-compatible boundary as a DLL for Windows and puts
it where the C# projects under windows/ load it from:
windows/native/win-<arch>/ferrolight_ffi.dll.

.DESCRIPTION
The Windows counterpart of scripts/build-core-xcframework.sh. Run from anywhere
on Windows with rustup and Visual Studio's C++ build tools installed:

    pwsh scripts/build-core-windows.ps1            # this PC's architecture
    pwsh scripts/build-core-windows.ps1 -Arch arm64

The crate's manifest lists `staticlib` and `lib` for the macOS app and the Rust
tests; here it is built as a `cdylib` only, which leaves those builds as they
are. The C runtime is linked in statically (`+crt-static`, for every crate,
including the C code SQLite is built from), so the DLL needs nothing beyond
Windows itself: the app is unzipped and run (ADR 0007).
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

$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]

# Install the toolchain rust-toolchain.toml pins, with the components it lists,
# instead of leaving rustup to install it on first use.
$toolchain = Get-Content rust-toolchain.toml -Raw
if ($toolchain -notmatch '(?m)^channel\s*=\s*"([^"]+)"') {
    throw 'rust-toolchain.toml names no channel'
}
$channel = $Matches[1]
$componentArgs = @()
if ($toolchain -match '(?m)^components\s*=\s*\[([^\]]*)\]') {
    foreach ($component in ($Matches[1] -split ',' | ForEach-Object { $_.Trim().Trim('"') } | Where-Object { $_ })) {
        $componentArgs += @('--component', $component)
    }
}
rustup toolchain install $channel --profile minimal --no-self-update @componentArgs
rustup target add --toolchain $channel $target
rustup show active-toolchain

# Cargo reads target-specific flags from CARGO_TARGET_<TRIPLE>_RUSTFLAGS; with
# --target given, they reach every crate built for Windows but not build scripts.
$flagsVariable = 'CARGO_TARGET_' + ($target.ToUpperInvariant() -replace '-', '_') + '_RUSTFLAGS'
Set-Item "Env:$flagsVariable" '-C target-feature=+crt-static'

cargo rustc --release --locked -p ferrolight-ffi --lib --crate-type cdylib --target $target

$built = Join-Path $root "target/$target/release"
$output = Join-Path $root "windows/native/win-$Arch"
New-Item -ItemType Directory -Force $output | Out-Null
Copy-Item (Join-Path $built 'ferrolight_ffi.dll') $output -Force
# Symbols for reading a crash, when the linker wrote them.
$symbols = Join-Path $built 'ferrolight_ffi.pdb'
if (Test-Path $symbols) {
    Copy-Item $symbols $output -Force
}

Write-Host "Built $output/ferrolight_ffi.dll"
