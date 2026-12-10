<#
.SYNOPSIS
Runs a program and waits for it, printing each line it writes as it writes it.
If it is still running after -Limit seconds, records what its threads were doing
into -Report, stops it and exits 124. Otherwise exits with the program's own
status. The Windows counterpart of scripts/run-with-watchdog.sh.

.DESCRIPTION
    pwsh scripts/run-with-watchdog.ps1 -Limit 600 -Report hang.txt -FilePath Ferrolight.exe -ArgumentList '--measure', ...

Used by scripts/measure-windows.ps1, so that a measurement that hangs on
someone's PC ends with a file saying where, instead of waiting forever.

Windows has no tool like macOS's `sample` that records a program's call stacks
without an administrator, and a memory dump would hold whatever the program
had in memory. So the file holds no memory: the last line the program printed,
each thread's id, name, state, what it was waiting for and its processor time,
and the libraries it had loaded, with the user folder's path written as ~ so it
names no one.

The program's standard output and error are relayed as they are written, which
also works for an app with no console of its own, such as Ferrolight.exe.
Whatever ends this script, Ctrl+C included, ends the program with it.
#>
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateRange(1, [int]::MaxValue)] [int] $Limit,
    [Parameter(Mandatory)] [string] $Report,
    [Parameter(Mandatory)] [string] $FilePath,
    [string[]] $ArgumentList = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# One argument as Windows' own parsing reads it back (CommandLineToArgvW): quoted,
# with quotes and the backslashes before them escaped, so paths with spaces survive.
function ConvertTo-Argument([string] $argument) {
    if ($argument.Length -gt 0 -and $argument -notmatch '[\s"]') { return $argument }
    $quoted = [System.Text.StringBuilder]::new('"')
    $backslashes = 0
    foreach ($character in $argument.ToCharArray()) {
        if ($character -eq '\') { $backslashes++; continue }
        if ($character -eq '"') { [void]$quoted.Append('\', 2 * $backslashes + 1) }
        elseif ($backslashes -gt 0) { [void]$quoted.Append('\', $backslashes) }
        $backslashes = 0
        [void]$quoted.Append($character)
    }
    [void]$quoted.Append('\', 2 * $backslashes).Append('"')
    $quoted.ToString()
}

# The user folder written as ~, so the file names no one.
function Hide-Home([string] $text) {
    $profileFolder = [Environment]::GetFolderPath('UserProfile')
    if ($profileFolder) { $text = $text -ireplace [regex]::Escape($profileFolder), '~' }
    $text
}

# A thread's name, as the app's own threads and the core's carry them.
if (-not ('FerrolightWatchdog.ThreadNames' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace FerrolightWatchdog {
public static class ThreadNames {
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenThread(uint access, bool inherit, uint id);
    [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr thread, out IntPtr name);
    [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr memory);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    public static string Of(int id) {
        IntPtr thread = OpenThread(0x0800, false, (uint)id); // THREAD_QUERY_LIMITED_INFORMATION
        if (thread == IntPtr.Zero) return "";
        try {
            IntPtr name;
            if (GetThreadDescription(thread, out name) < 0) return "";
            try { return Marshal.PtrToStringUni(name) ?? ""; } finally { LocalFree(name); }
        } finally { CloseHandle(thread); }
    }
}
}
'@
}

# What the program's threads were doing, with nothing from its memory.
function Write-HangReport([System.Diagnostics.Process] $process, [string] $lastLine) {
    $lines = [System.Collections.Generic.List[string]]::new()
    $lines.Add("$(Split-Path -Leaf $FilePath) was still running after $Limit s; it looks stuck.")
    $lines.Add("Last line it printed: $(if ($lastLine) { $lastLine } else { '(none)' })")
    $lines.Add('')
    $lines.Add('Threads: id, name, state, what it waits for, processor time')
    try {
        $process.Refresh()
        foreach ($thread in $process.Threads) {
            try {
                $name = [FerrolightWatchdog.ThreadNames]::Of($thread.Id)
                $wait = if ($thread.ThreadState -eq 'Wait') { $thread.WaitReason } else { '' }
                $lines.Add(('  {0}  {1}  {2}  {3}  {4:0.000} s' -f $thread.Id, $(if ($name) { $name } else { '(unnamed)' }), $thread.ThreadState, $wait, $thread.TotalProcessorTime.TotalSeconds))
            }
            catch {
                $lines.Add("  $($thread.Id)  (ended while it was read)")
            }
        }
    }
    catch {
        $lines.Add("  could not be read: $($_.Exception.Message)")
    }
    $lines.Add('')
    $lines.Add('Libraries loaded:')
    try {
        foreach ($module in $process.Modules) { $lines.Add("  $($module.FileName)") }
    }
    catch {
        $lines.Add("  could not be read: $($_.Exception.Message)")
    }
    [System.IO.File]::WriteAllText($Report, (Hide-Home ($lines -join "`n")) + "`n")
}

$logs = Join-Path ([System.IO.Path]::GetTempPath()) "ferrolight-watchdog-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory $logs | Out-Null
$outFile = Join-Path $logs 'out.txt'
$errFile = Join-Path $logs 'err.txt'
# What has been relayed of each file so far, and the end of a line not yet finished.
$relayed = @{ $outFile = 0L; $errFile = 0L }
$partial = @{ $outFile = ''; $errFile = '' }
$script:lastLine = ''

function Read-NewLines([string] $file, [switch] $All) {
    if (-not (Test-Path $file)) { return }
    $stream = [System.IO.File]::Open($file, 'Open', 'Read', 'ReadWrite, Delete')
    try {
        $null = $stream.Seek($relayed[$file], 'Begin')
        $reader = [System.IO.StreamReader]::new($stream, [System.Text.Encoding]::UTF8, $false)
        $text = $reader.ReadToEnd()
        $relayed[$file] = $stream.Position
    }
    finally {
        $stream.Dispose()
    }
    $parts = @(($partial[$file] + $text) -split "`r?`n")
    # The last part is a line not finished yet, or empty after a finished one; at the end it is printed if it has anything.
    $partial[$file] = if ($All) { '' } else { $parts[-1] }
    $complete = @($parts | Select-Object -First ($parts.Count - 1))
    if ($All -and $parts[-1] -ne '') { $complete += $parts[-1] }
    foreach ($line in $complete) {
        Write-Host $line
        if ($line.Trim()) { $script:lastLine = $line }
    }
}

$process = $null
$status = 0
try {
    $arguments = ($ArgumentList | ForEach-Object { ConvertTo-Argument $_ }) -join ' '
    $start = @{ FilePath = $FilePath; PassThru = $true; NoNewWindow = $true; RedirectStandardOutput = $outFile; RedirectStandardError = $errFile }
    if ($arguments) { $start.ArgumentList = $arguments }
    $process = Start-Process @start
    # Held now, so the exit code can be read once it ends.
    $null = $process.Handle
    $deadline = [DateTime]::UtcNow.AddSeconds($Limit)
    while (-not $process.WaitForExit(500)) {
        Read-NewLines $outFile
        Read-NewLines $errFile
        if ([DateTime]::UtcNow -ge $deadline) {
            Write-Host "error: $(Split-Path -Leaf $FilePath) was still running after $Limit s; it looks stuck"
            try {
                Write-HangReport $process $script:lastLine
                Write-Host "What its threads were doing is in $Report; please send that file."
            }
            catch {
                Write-Host "note: could not record what it was doing ($($_.Exception.Message))"
            }
            $status = 124
            break
        }
    }
    if ($status -ne 124) {
        $process.WaitForExit()
        $status = $process.ExitCode
    }
}
finally {
    if ($process -and -not $process.HasExited) {
        try { $process.Kill($true) } catch { }
        $null = $process.WaitForExit(5000)
    }
    Read-NewLines $outFile -All
    Read-NewLines $errFile -All
    Remove-Item -Recurse -Force $logs -ErrorAction SilentlyContinue
}
exit $status
