// Temporary (#267): how the windows of running apps can be told, brought to the front and minimised.
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using Ferrolight.Shell;
using Ferrolight.Win32;

static class Program
{
    [DllImport("user32.dll", SetLastError = true)] static extern bool RegisterHotKey(nint hwnd, int id, uint mods, uint vk);
    [DllImport("user32.dll")] static extern int GetMessageW(out Msg msg, nint hwnd, uint min, uint max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(nint hwnd, StringBuilder text, int most);
    [DllImport("user32.dll", SetLastError = true)] static extern bool PostMessageW(nint hwnd, uint message, nint w, nint l);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(nint process, uint access, out nint token);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool SetTokenInformation(nint token, int kind, ref Label label, int length);
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool ConvertStringSidToSidW(string text, out nint sid);
    [DllImport("kernel32.dll")] static extern nint GetCurrentProcess();
    [StructLayout(LayoutKind.Sequential)] struct Msg { public nint Hwnd; public uint Message; public nint W, L; public uint Time; public int X, Y; public uint Extra; }
    [StructLayout(LayoutKind.Sequential)] struct Label { public nint Sid; public uint Attributes; }

    [STAThread]
    static int Main(string[] args)
    {
        Console.OutputEncoding = Encoding.UTF8;
        if (args is ["listen", var aumid, var at])
        {
            Listen(aumid, at == "medium");
            return 0;
        }
        var entries = AppsFolder.Read();
        Console.WriteLine($"own integrity level: 0x{ForegroundApp.OwnIntegrityLevel:X}");
        foreach (var entry in entries)
        {
            Console.WriteLine($"entry {entry.Name} | {entry.Aumid} | {entry.Target} | {entry.Arguments}");
        }
        Console.WriteLine("windows at the start:");
        foreach (var window in AppWindows.All())
        {
            Console.WriteLine("  " + Describe(window, "", entries));
        }
        var other = Open(entries.First(e => e.Name == "Character Map"), entries).FirstOrDefault();
        string[] names = ["Notepad", "Calculator", "Settings", "File Explorer", "Command Prompt", "Windows PowerShell", "Terminal", "Paint", "Google Chrome", "Microsoft Edge", "Task Manager", "Control Panel", "Visual Studio 2022", "Windows Media Player", "Snipping Tool", "Registry Editor", "Services"];
        foreach (var name in names)
        {
            if (entries.FirstOrDefault(e => e.Name == name) is not ShellApp app)
            {
                Console.WriteLine($"== {name}: not in Start");
                continue;
            }
            Console.WriteLine($"== {name} | {app.Aumid} | {app.Target} | {app.Arguments}");
            var made = Open(app, entries);
            foreach (var level in new[] { "high", "medium" })
            {
                Try(app, level, other, entries);
            }
            foreach (var window in made)
            {
                TopWindows.Close(window);
            }
            Thread.Sleep(1500);
        }
        // Which of two windows minimised one after the other Windows lists first.
        var notepad = entries.First(e => e.Name == "Notepad");
        var first = Open(notepad, entries).FirstOrDefault();
        var second = Open(notepad, entries).FirstOrDefault();
        Console.WriteLine($"== order: opened {first}, then {second}: {string.Join(", ", AppWindows.All())}");
        AppWindows.Minimise(first);
        Thread.Sleep(1000);
        Console.WriteLine($"   after minimising {first}: {string.Join(", ", AppWindows.All())}");
        AppWindows.Minimise(second);
        Thread.Sleep(1000);
        Console.WriteLine($"   after minimising {second}: {string.Join(", ", AppWindows.All())}; front {AppWindows.Front}");
        return 0;
    }

    static List<nint> Open(ShellApp app, List<ShellApp> entries)
    {
        var before = AppWindows.All().ToHashSet();
        Console.WriteLine($"   opened: {Opener.OpenApp(app.Aumid)}");
        var until = DateTime.UtcNow.AddSeconds(12);
        List<nint> made = [];
        while (DateTime.UtcNow < until && made.Count == 0)
        {
            Thread.Sleep(500);
            made = AppWindows.All().Where(w => !before.Contains(w)).ToList();
        }
        Thread.Sleep(2500);
        made = AppWindows.All().Where(w => !before.Contains(w)).ToList();
        foreach (var window in made)
        {
            Console.WriteLine("   " + Describe(window, app.Aumid, entries));
        }
        if (made.Count == 0)
        {
            Console.WriteLine("   no new window");
        }
        return made;
    }

    static string Describe(nint window, string aumid, List<ShellApp> entries)
    {
        var name = new StringBuilder(256);
        GetClassNameW(window, name, 256);
        var owner = AppWindows.OwnerOf(window);
        return $"{window} [{name}] \"{TopWindows.Title(window)}\" window ID {owner.Aumid ?? "-"}; process ID {owner.ProcessAumid ?? "-"}; {owner.Program ?? "-"}"
            + $"{(AppWindows.IsMinimised(window) ? "; minimised" : "")}{(AppWindows.Front == window ? "; in front" : "")}; matches {AppWindowRules.IsOf(aumid, owner, entries)}";
    }

    static void Try(ShellApp app, string level, nint other, List<ShellApp> entries)
    {
        using var listener = Process.Start(new ProcessStartInfo(Environment.ProcessPath!, ["listen", app.Aumid, level])
        { RedirectStandardOutput = true, StandardOutputEncoding = Encoding.UTF8 })!;
        try
        {
            string? Read()
            {
                var line = listener.StandardOutput.ReadLineAsync();
                return line.Wait(15000) ? line.Result : "(nothing said)";
            }
            Console.WriteLine($"   {level}: {Read()}");
            void Press(string when)
            {
                Keyboard.Send([new KeyStroke(0x11, false), new KeyStroke(0x12, false), new KeyStroke(0x78, false), new KeyStroke(0x78, true), new KeyStroke(0x12, true), new KeyStroke(0x11, true)]);
                Console.WriteLine($"   {level}, {when}: {Read()}");
            }
            Press("as it is");
            Press("again");
            Press("a third time");
            Keyboard.NudgePointer();
            Console.WriteLine($"   the other app in front: {AppWindows.BringToFront(other)}");
            Thread.Sleep(700);
            Press("behind another");
        }
        finally
        {
            listener.Kill();
        }
    }

    static void Listen(string aumid, bool medium)
    {
        if (medium)
        {
            OpenProcessToken(GetCurrentProcess(), 0x80 | 0x8, out var token);
            ConvertStringSidToSidW("S-1-16-8192", out var sid);
            var label = new Label { Sid = sid, Attributes = 0x20 };
            if (!SetTokenInformation(token, 25, ref label, Marshal.SizeOf<Label>() + 12))
            {
                Console.WriteLine($"could not be lowered: {Marshal.GetLastPInvokeError()}");
            }
        }
        var entries = AppsFolder.Read();
        var registered = RegisterHotKey(0, 1, 0x1 | 0x2 | 0x4000, 0x78);
        IEnumerable<nint> Of() => AppWindows.All().Where(w => AppWindowRules.IsOf(aumid, AppWindows.OwnerOf(w), entries));
        var may = Of().FirstOrDefault() is var one and not 0 ? $"{ForegroundApp.CanTypeInto(one)}, a message to it: {PostMessageW(one, 0, 0, 0)}" : "no window";
        Console.WriteLine($"ready at 0x{ForegroundApp.OwnIntegrityLevel:X}, {entries.Count} entries, hotkey {registered}, may type into it: {may}");
        while (GetMessageW(out var message, 0, 0, 0) > 0)
        {
            if (message.Message != 0x312)
            {
                continue;
            }
            var watch = Stopwatch.StartNew();
            var windows = Of().ToList();
            var front = AppWindows.Front;
            string did;
            nint about = 0;
            if (windows.Contains(front))
            {
                about = front;
                did = $"minimise {AppWindows.Minimise(front)} (error {Marshal.GetLastPInvokeError()})";
            }
            else if (windows.Count > 0)
            {
                about = windows[0];
                did = $"{(AppWindows.IsMinimised(about) ? "restore" : "bring to front")} {AppWindows.BringToFront(about)} (error {Marshal.GetLastPInvokeError()})";
            }
            else
            {
                did = "no window found";
            }
            var took = watch.Elapsed.TotalMilliseconds;
            Thread.Sleep(1200);
            Console.WriteLine($"{windows.Count} windows, {did}, {took:0.0} ms; now {(about == 0 ? "-" : AppWindows.IsMinimised(about) ? "minimised" : AppWindows.Front == about ? "in front" : $"not in front, {KeyboardFocus.Describe(0)}")}");
        }
    }
}
