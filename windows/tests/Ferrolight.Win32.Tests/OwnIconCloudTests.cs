using System.Diagnostics;
using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// A program in a cloud folder, not on the computer, and a shortcut on the
/// computer to it are drawn without Windows fetching the program (#79).
/// </summary>
public class OwnIconCloudTests
{
    private const string Root = "FERROLIGHT_CLOUD_ROOT";
    private const string Log = "FERROLIGHT_CLOUD_LOG";
    private const string FileName = "FERROLIGHT_CLOUD_FILE";

    /// <summary>
    /// Run by <see cref="A_cloud_program_and_a_shortcut_to_it_are_drawn_without_fetching_it"/>
    /// as a process of its own, as the sync app: makes a sync root at the folder
    /// <c>FERROLIGHT_CLOUD_ROOT</c> names, holding "Setup.exe", not on the computer,
    /// or the file <c>FERROLIGHT_CLOUD_FILE</c> names (the folder must not hold it already);
    /// writes "ready" (or why it could not) to the log <c>FERROLIGHT_CLOUD_LOG</c>
    /// names with ".ready" added; writes each fetch to the log; and ends once a
    /// file of that name with ".done" added appears.
    /// </summary>
    [Fact(Explicit = true)]
    public void Cloud_sync_app()
    {
        if (Environment.GetEnvironmentVariable(Root) is not string root || Environment.GetEnvironmentVariable(Log) is not string log)
        {
            return;
        }
        var ready = log + ".ready";
        using var syncRoot = CloudSyncRoot.Make(root, log, out var refused);
        if (syncRoot is null)
        {
            Tell(ready, $"refused: {refused}");
            return;
        }
        syncRoot.Placeholder(Environment.GetEnvironmentVariable(FileName) ?? "Setup.exe", 4_000_000);
        Tell(ready, "ready");
        Wait.Until(() => File.Exists(log + ".done"), TimeSpan.FromMinutes(5));
    }

    /// <summary>Writes <paramref name="text"/> to the file at <paramref name="path"/> whole: written under another name, then renamed, so the test never reads it half written.</summary>
    private static void Tell(string path, string text)
    {
        File.WriteAllText(path + ".writing", text);
        File.Move(path + ".writing", path);
    }

    /// <summary>What the sync app logged as fetched. Read while it may be appending, which File.ReadAllLines refuses.</summary>
    internal static string[] Fetches(string log)
    {
        if (!File.Exists(log))
        {
            return [];
        }
        using var reader = new StreamReader(new FileStream(log, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete));
        return reader.ReadToEnd().Split(Environment.NewLine, StringSplitOptions.RemoveEmptyEntries);
    }

    /// <summary>
    /// Starts <see cref="Cloud_sync_app"/> as a process of its own, keeping a file
    /// named <paramref name="name"/> in <paramref name="root"/> off the computer
    /// and writing each fetch to <paramref name="log"/>; skips the test if this
    /// computer refuses a sync root, unless CI requires one. Write
    /// <paramref name="log"/> with ".done" added to end it.
    /// </summary>
    internal static Process StartSyncApp(string root, string log, string name)
    {
        var start = new ProcessStartInfo(Environment.ProcessPath!)
        {
            ArgumentList = { "-method", $"{typeof(OwnIconCloudTests).FullName}.{nameof(Cloud_sync_app)}", "-explicit", "only" },
            UseShellExecute = false,
            RedirectStandardOutput = true,
        };
        start.Environment[Root] = root;
        start.Environment[Log] = log;
        start.Environment[FileName] = name;
        var syncApp = Process.Start(start)!;
        syncApp.OutputDataReceived += (_, _) => { };
        syncApp.BeginOutputReadLine();
        Assert.True(Wait.Until(() => File.Exists(log + ".ready"), TimeSpan.FromSeconds(60)), "The sync app did not start.");
        var answer = File.ReadAllText(log + ".ready");
        if (answer != "ready")
        {
            File.WriteAllText(log + ".done", "done");
            // CI sets this, so the test cannot pass there without running.
            Assert.Null(Environment.GetEnvironmentVariable("FERROLIGHT_REQUIRE_CLOUD_FILES"));
            Assert.Skip($"This computer refused a cloud sync root ({answer}).");
        }
        return syncApp;
    }

    /// <summary>Ends the sync app <see cref="StartSyncApp"/> started.</summary>
    internal static void EndSyncApp(Process syncApp, string log)
    {
        File.WriteAllText(log + ".done", "done");
        if (!syncApp.WaitForExit(TimeSpan.FromSeconds(30)))
        {
            syncApp.Kill();
        }
        syncApp.Dispose();
    }

    [Fact]
    public void A_cloud_program_and_a_shortcut_to_it_are_drawn_without_fetching_it()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Cloud files need Windows.");
        using var cloud = new TempFolder("cloud");
        using var local = new TempFolder("local");
        var log = local.At("fetches.log");
        var program = cloud.At("Setup.exe");
        var shortcut = local.At("Setup.lnk");
        // Made before the program is a placeholder: Windows reads a program's contents when a shortcut to it is made.
        Wait.OnSta(() => Shortcuts.Create(shortcut, program));
        var start = new ProcessStartInfo(Environment.ProcessPath!)
        {
            ArgumentList = { "-method", $"{typeof(OwnIconCloudTests).FullName}.{nameof(Cloud_sync_app)}", "-explicit", "only" },
            UseShellExecute = false,
            RedirectStandardOutput = true,
        };
        start.Environment[Root] = cloud.Path;
        start.Environment[Log] = log;
        using var syncApp = Process.Start(start)!;
        syncApp.OutputDataReceived += (_, _) => { };
        syncApp.BeginOutputReadLine();
        try
        {
            Assert.True(Wait.Until(() => File.Exists(log + ".ready"), TimeSpan.FromSeconds(60)), "The sync app did not start.");
            var answer = File.ReadAllText(log + ".ready");
            if (answer != "ready")
            {
                // CI sets this, so the test cannot pass there without running.
                Assert.Null(Environment.GetEnvironmentVariable("FERROLIGHT_REQUIRE_CLOUD_FILES"));
                Assert.Skip($"This computer refused a cloud sync root ({answer}).");
            }
            var programType = Wait.OnSta(() => Icons.Load(IconKey.FileType(".exe"), 32));
            Assert.NotNull(programType);

            var ofProgram = Wait.OnSta(() => Icons.Load(IconKey.OwnIcon(program), 32));
            Assert.True(Fetches(log).Length == 0, $"Drawing the program fetched: {string.Join("; ", Fetches(log))}");
            var ofShortcut = Wait.OnSta(() => Icons.Load(IconKey.OwnIcon(shortcut), 32));
            Assert.True(Fetches(log).Length == 0, $"Drawing the shortcut fetched: {string.Join("; ", Fetches(log))}");
            Assert.Equal(programType.Bgra, ofProgram?.Bgra);
            Assert.Equal(programType.Bgra, ofShortcut?.Bgra);

            // The log is real: reading the program makes Windows ask the sync app to fetch it.
            new Thread(() =>
            {
                try
                {
                    using var file = File.OpenRead(program);
                    file.ReadByte();
                }
                catch (IOException)
                {
                }
            })
            { IsBackground = true }.Start();
            Assert.True(Wait.Until(() => Fetches(log).Length > 0, TimeSpan.FromSeconds(30)), "Reading the cloud program fetched nothing, so the log proves nothing.");
        }
        finally
        {
            File.WriteAllText(log + ".done", "done");
            if (!syncApp.WaitForExit(TimeSpan.FromSeconds(30)))
            {
                syncApp.Kill();
            }
        }
    }
}
