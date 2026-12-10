<#
.SYNOPSIS
Prepares a GitHub Actions Windows runner's desktop for the app's self-check and
pictures: a 1920x1080 display, and on ARM64, none of Windows' own first-run,
Start or Search windows in front, keeping the keys from the panel.

.DESCRIPTION
    pwsh scripts/prepare-windows-desktop.ps1 -Arch x64

Run by the CI and Release workflows before the app is started. Meant for a
runner, not a person's PC: it changes the display's resolution and, on ARM64,
a policy and Windows' shell processes.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch
)

$ErrorActionPreference = 'Stop'

if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
  Set-DisplayResolution -Width 1920 -Height 1080 -Force
} else {
  # Not on every image (the ARM64 one lacks it): ask Windows directly.
  Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
public static class Display {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra;
        public int dmFields, dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
        public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public short dmLogPixels;
        public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
        public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string device, int mode, ref DEVMODE devMode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettings(ref DEVMODE devMode, int flags);
    public static int Set(int width, int height) {
        var mode = new DEVMODE();
        mode.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
        EnumDisplaySettings(null, -1, ref mode);
        mode.dmPelsWidth = width;
        mode.dmPelsHeight = height;
        mode.dmFields = 0x80000 | 0x100000; // DM_PELSWIDTH | DM_PELSHEIGHT
        return ChangeDisplaySettings(ref mode, 0);
    }
}
'@
  $result = [Display]::Set(1920, 1080)
  Write-Host "ChangeDisplaySettings: $result (0 is done)"
  if ($result -ne 0) { throw "the display could not be set to 1920x1080 (ChangeDisplaySettings: $result)" }
}
Add-Type -AssemblyName System.Windows.Forms
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Write-Host "Display: $bounds"
# The pictures and the self-check's layout are of a 1920x1080 screen.
if ($bounds.Width -ne 1920 -or $bounds.Height -ne 1080) { throw "the display is $($bounds.Width)x$($bounds.Height), not 1920x1080" }
if ($Arch -eq 'arm64') {
  # First-run screens take the foreground on the ARM64 image (actions/runner-images#14069).
  reg add HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE /v DisablePrivacyExperience /t REG_DWORD /d 1 /f | Out-Null
  Stop-Process -Name WWAHost -ErrorAction SilentlyContinue
  # The Start menu has been found open over the panel there; restarting its process closes it.
  Stop-Process -Name StartMenuExperienceHost -ErrorAction SilentlyContinue
  # Windows Search has been found in front there from the start, keeping the keys from the panel; this closes it too.
  Stop-Process -Name SearchHost -ErrorAction SilentlyContinue
  # Windows can start them again at once: until none of them is in front, stop them again.
  Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Foreground {
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
    public static int ProcessId() {
        var window = GetForegroundWindow();
        if (window == IntPtr.Zero) return -1;
        uint id;
        GetWindowThreadProcessId(window, out id);
        return (int)id;
    }
}
'@
  $shell = 'SearchHost', 'StartMenuExperienceHost', 'WWAHost'
  $deadline = (Get-Date).AddSeconds(15)
  while ($true) {
    Start-Sleep -Seconds 1
    $id = [Foreground]::ProcessId()
    $name = if ($id -le 0) { $null } else { (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName }
    if ($name -notin $shell) { break }
    if ((Get-Date) -gt $deadline) { throw "$name keeps the foreground; the panel could not take the keys" }
    Write-Host "$name ($id) is in front; stopping it again"
    Stop-Process -Id $id -ErrorAction SilentlyContinue
  }
  $front = if ($id -lt 0) { 'no window' } elseif ($id -eq 0) { 'a window that has closed' } elseif ($name) { "$name ($id)" } else { "process $id" }
  Write-Host "In front before the self-check: $front"
}
