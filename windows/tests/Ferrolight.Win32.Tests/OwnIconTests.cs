using System.Net;
using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The icon a file of a type that carries its own is drawn with, from real
/// files: never one that makes Windows connect to another computer, which is a
/// network request (ADR 0006) that sends the person's credentials (#75), and
/// still a program's own icon where that is on this computer.
/// </summary>
public class OwnIconTests
{
    // In TEST-NET-1 (RFC 5737), kept for examples: nothing answers there, so an
    // attempt to connect stays half-open, and seen, for many seconds.
    private static readonly IPAddress Elsewhere = IPAddress.Parse("192.0.2.1");

    // Another such address, for the look that shows a connection can be seen:
    // Windows remembers for a while that a computer did not answer, and does not try it again.
    private static readonly IPAddress Unanswering = IPAddress.Parse("192.0.2.2");

    private const int Size = 32;

    private static string Program => Path.Combine(Environment.SystemDirectory, "cmd.exe");

    private static IconImage? Load(IconKey key) => Wait.OnSta(() => Icons.Load(key, Size));

    /// <summary>Runs <paramref name="work"/> and counts the most connections to <see cref="Elsewhere"/> seen while it ran and for a second after.</summary>
    private static (T Answer, int Connections) Watching<T>(Func<T> work)
    {
        var connections = 0;
        var task = Task.Run(work);
        var after = long.MaxValue;
        while (Environment.TickCount64 < after)
        {
            connections = Math.Max(connections, NetworkConnections.CountTo(Elsewhere));
            if (task.IsCompleted && after == long.MaxValue)
            {
                after = Environment.TickCount64 + 1000;
            }
            Thread.Sleep(5);
        }
        return (task.GetAwaiter().GetResult(), connections);
    }

    [Fact]
    public void Icons_that_name_another_computer_are_drawn_with_their_type_and_connect_to_nothing()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Real icons need Windows.");
        using var folder = new TempFolder("icons");
        var shortcut = folder.At("invoice.lnk");
        Wait.OnSta(() => Shortcuts.Create(shortcut, Program, iconFile: $@"\\{Elsewhere}\share\x.ico"));
        var internetShortcut = folder.At("invoice.url");
        File.WriteAllText(internetShortcut, $"[InternetShortcut]\r\nURL=https://example.com/\r\nIconFile=\\\\{Elsewhere}\\share\\x.ico\r\nIconIndex=0\r\n");
        var internetType = Load(IconKey.FileType(".url"));
        Assert.NotNull(internetType);
        var programType = Load(IconKey.FileType(".exe"));
        Assert.NotNull(programType);

        var (ofShortcut, shortcutConnections) = Watching(() => Load(IconKey.OwnIcon(shortcut)));
        // Asked for its own icon, though no Result asks so: what draws a .url is never given the chance.
        var (ofInternetShortcut, internetConnections) = Watching(() => Load(IconKey.OwnIcon(internetShortcut)));
        var (ofProgram, programConnections) = Watching(() => Load(IconKey.OwnIcon($@"\\{Elsewhere}\share\setup.exe")));
        // The look is real: asking Windows about a file on such a computer makes it try to connect there.
        new Thread(() => File.Exists($@"\\{Unanswering}\share\setup.exe")) { IsBackground = true }.Start();
        var seen = Wait.Until(() => NetworkConnections.CountTo(Unanswering) > 0, TimeSpan.FromSeconds(30));

        // Every look is told at once, so a failure says whether the looks could see a connection at all.
        var failures = new List<string>();
        if (shortcutConnections > 0)
        {
            failures.Add($"Drawing the shortcut connected to {Elsewhere} ({shortcutConnections} at once).");
        }
        if (internetConnections > 0)
        {
            failures.Add($"Drawing the internet shortcut connected to {Elsewhere} ({internetConnections} at once).");
        }
        if (!internetType.Bgra.SequenceEqual(ofInternetShortcut?.Bgra ?? []))
        {
            failures.Add("The internet shortcut was not drawn with its type's icon.");
        }
        if (programConnections > 0)
        {
            failures.Add($"Drawing the program connected to {Elsewhere} ({programConnections} at once).");
        }
        if (!programType.Bgra.SequenceEqual(ofShortcut?.Bgra ?? []))
        {
            failures.Add("The shortcut was not drawn with the program type's icon.");
        }
        if (!programType.Bgra.SequenceEqual(ofProgram?.Bgra ?? []))
        {
            failures.Add("The program was not drawn with its type's icon.");
        }
        if (!seen)
        {
            failures.Add("Looking for a file on another computer showed no connection to it, so these looks prove nothing.");
        }
        Assert.True(failures.Count == 0, string.Join(Environment.NewLine, failures));
    }

    [Fact]
    public void A_shortcut_to_a_program_on_this_computer_is_drawn_with_the_programs_own_icon()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Real icons need Windows.");
        using var folder = new TempFolder("icons");
        var toProgram = folder.At("Command Prompt.lnk");
        var withIconFile = folder.At("Folder look.lnk");
        Wait.OnSta(() =>
        {
            Shortcuts.Create(toProgram, Program);
            // Icon 3 of shell32.dll is the folder; the variable is expanded when it is read.
            Shortcuts.Create(withIconFile, Program, iconFile: @"%SystemRoot%\System32\shell32.dll", iconIndex: 3);
        });
        var programType = Load(IconKey.FileType(".exe"));
        Assert.NotNull(programType);

        var ofProgram = Load(IconKey.OwnIcon(toProgram));
        var ofIconFile = Load(IconKey.OwnIcon(withIconFile));

        Assert.NotNull(ofProgram);
        Assert.NotEqual(programType.Bgra, ofProgram.Bgra);
        Assert.NotNull(ofIconFile);
        Assert.NotEqual(programType.Bgra, ofIconFile.Bgra);
        Assert.NotEqual(ofProgram.Bgra, ofIconFile.Bgra);
    }

    [Fact]
    public void A_program_at_a_path_over_260_characters_is_drawn_with_its_own_icon()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Real icons need Windows.");
        using var folder = new TempFolder("icons-long");
        var program = Path.Combine(OpenerTests.LongFolder(folder), "deep program.exe");
        File.Copy(Program, program);
        var programType = Load(IconKey.FileType(".exe"));
        Assert.NotNull(programType);

        var own = Load(IconKey.OwnIcon(program));

        Assert.NotNull(own);
        Assert.NotEqual(programType.Bgra, own.Bgra);
    }
}
