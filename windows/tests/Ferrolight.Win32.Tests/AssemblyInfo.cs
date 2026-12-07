using System.Runtime.Versioning;

// Ferrolight.Win32 is for Windows 11 22H2 and later; what these tests call of it
// is plain arithmetic on message values, so they run on any machine.
[assembly: SupportedOSPlatform("windows10.0.22621.0")]
