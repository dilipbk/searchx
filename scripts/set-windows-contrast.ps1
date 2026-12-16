<#
.SYNOPSIS
Turns a contrast theme on or off on a GitHub Actions Windows runner, so the
app's pictures can show the Panel under one (ADR 0010).

.DESCRIPTION
    pwsh scripts/set-windows-contrast.ps1 -On
    pwsh scripts/set-windows-contrast.ps1 -Off

Asks Windows itself, as Settings does, through SystemParametersInfo with
SPI_SETHIGHCONTRAST, then waits until Windows says the theme is on or off.
Meant for a runner, not a person's PC: it changes the whole desktop's colours.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory, ParameterSetName = 'On')] [switch] $On,
    [Parameter(Mandatory, ParameterSetName = 'Off')] [switch] $Off,
    # How long to wait for Windows to apply it.
    [int] $TimeoutSeconds = 60
)

$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Contrast {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct HIGHCONTRAST {
        public int cbSize;
        public int dwFlags;
        public IntPtr lpszDefaultScheme;
    }
    const int SPI_GETHIGHCONTRAST = 0x0042, SPI_SETHIGHCONTRAST = 0x0043;
    const int HCF_HIGHCONTRASTON = 0x1;
    const int SPIF_UPDATEINIFILE = 0x1, SPIF_SENDCHANGE = 0x2;
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool SystemParametersInfo(int action, int param, ref HIGHCONTRAST value, int winIni);

    public static bool IsOn() {
        var value = new HIGHCONTRAST { cbSize = Marshal.SizeOf<HIGHCONTRAST>() };
        if (!SystemParametersInfo(SPI_GETHIGHCONTRAST, value.cbSize, ref value, 0)) {
            throw new System.ComponentModel.Win32Exception();
        }
        return (value.dwFlags & HCF_HIGHCONTRASTON) != 0;
    }

    public static void Set(bool on) {
        // No scheme named: Windows uses its default contrast theme.
        var value = new HIGHCONTRAST { cbSize = Marshal.SizeOf<HIGHCONTRAST>(), dwFlags = on ? HCF_HIGHCONTRASTON : 0 };
        if (!SystemParametersInfo(SPI_SETHIGHCONTRAST, value.cbSize, ref value, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE)) {
            throw new System.ComponentModel.Win32Exception();
        }
    }
}
'@

$wanted = [bool]$On
Write-Host "Contrast theme: $(if ([Contrast]::IsOn()) { 'on' } else { 'off' }), turning it $(if ($wanted) { 'on' } else { 'off' })"
[Contrast]::Set($wanted)
$deadline = (Get-Date).AddSeconds($TimeoutSeconds)
while ([Contrast]::IsOn() -ne $wanted) {
    if ((Get-Date) -gt $deadline) { throw "the contrast theme did not turn $(if ($wanted) { 'on' } else { 'off' }) in $TimeoutSeconds seconds" }
    Start-Sleep -Milliseconds 500
}
# Windows repaints every window in the new colours after it says the theme changed.
Start-Sleep -Seconds 5
Write-Host "Contrast theme: $(if ([Contrast]::IsOn()) { 'on' } else { 'off' })"
