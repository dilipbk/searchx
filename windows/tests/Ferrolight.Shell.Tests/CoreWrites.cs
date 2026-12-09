namespace Ferrolight.Shell.Tests;

/// <summary>
/// How the core writes a setting on the machine running the tests: these run on
/// Windows and on Linux, and the core names the Windows key "Win", first, only
/// on Windows ("Win+Alt+Space"), and "Super", last, on Linux ("Alt+Super+Space").
/// </summary>
internal static class CoreWrites
{
    /// <summary>The hotkey <paramref name="keys"/> as the core here writes it.</summary>
    public static string Keys(string keys)
    {
        using var data = new TempFolder("core-writes");
        using var core = new Boundary.Core();
        if (!core.SetDataDirectory(data.Path) || core.SetSetting(SettingKeys.Hotkey, keys) != Boundary.SetSettingOutcome.Saved)
        {
            throw new InvalidOperationException($"The core does not take {keys} as the hotkey.");
        }
        return core.SettingText(SettingKeys.Hotkey)!;
    }
}
