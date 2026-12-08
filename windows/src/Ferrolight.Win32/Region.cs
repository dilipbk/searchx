using System.Runtime.InteropServices;
using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>The country or region Windows is set to, in Settings, Time &amp; language, Language &amp; region.</summary>
public static unsafe class Region
{
    /// <summary>The section Windows names in <see cref="Messages.SettingChange"/> when Language &amp; region changes.</summary>
    private const string Section = "intl";

    /// <summary>
    /// Its ISO 3166 code, such as "NP", or a UN M.49 number, such as "419", for a
    /// region made of several countries; empty if Windows does not say. The core
    /// takes only two letters, and refuses the rest.
    /// </summary>
    public static string Code()
    {
        const int Size = 16;
        var name = stackalloc char[Size];
        var length = PInvoke.GetUserDefaultGeoName(name, Size);
        // The length counts the NUL at its end; 0 when it failed.
        return length > 1 ? new string(name, 0, length - 1) : "";
    }

    /// <summary>
    /// Whether a top-level window's <paramref name="message"/> says Language &amp;
    /// region changed, and with it perhaps the region: <see cref="Messages.SettingChange"/>
    /// with <paramref name="lParam"/> pointing at the section's name, "intl".
    /// </summary>
    public static bool ChangedBy(uint message, nint lParam) =>
        message == Messages.SettingChange
        && lParam != 0
        && MemoryMarshal.CreateReadOnlySpanFromNullTerminated((char*)lParam).SequenceEqual(Section);
}
