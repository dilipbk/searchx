using System.Runtime.Versioning;

// Ferrolight.Win32 is for Windows 11 22H2 and later. Most of these tests are
// plain arithmetic on message values and run on any machine; those that look
// at real files, icons and connections are skipped on any other system.
[assembly: SupportedOSPlatform("windows10.0.22621.0")]
