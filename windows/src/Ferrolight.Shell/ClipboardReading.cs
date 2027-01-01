namespace Ferrolight.Shell;

/// <summary>
/// The names of the clipboard formats the clipboard history reads and writes.
/// A standard format, which Windows numbers but does not name, goes by the name
/// of its constant; a registered one by the name it was registered with.
/// </summary>
public static class ClipboardFormatNames
{
    public const string UnicodeText = "CF_UNICODETEXT";
    /// <summary>Copied files and folders.</summary>
    public const string Hdrop = "CF_HDROP";
    /// <summary>A bitmap, as a device-independent bitmap: what Print Screen puts.</summary>
    public const string Dib = "CF_DIB";
    /// <summary>A bitmap with a version 5 header, which Windows also offers whenever there is a <see cref="Dib"/>.</summary>
    public const string DibV5 = "CF_DIBV5";
    /// <summary>An image as a PNG file, as browsers and the Snipping Tool put it.</summary>
    public const string Png = "PNG";
    public const string Html = "HTML Format";
    public const string Rtf = "Rich Text Format";

    /// <summary>Set by password managers on what must not be kept by clipboard history and monitoring apps.</summary>
    public const string ExcludeFromMonitoring = "ExcludeClipboardContentFromMonitorProcessing";
    /// <summary>Windows' own clipboard history keeps a copy only when this is absent or a DWORD other than 0.</summary>
    public const string CanIncludeInHistory = "CanIncludeInClipboardHistory";
    /// <summary>Windows sends a copy to the person's other devices only when this is absent or a DWORD other than 0.</summary>
    public const string CanUploadToCloud = "CanUploadToCloudClipboard";
    /// <summary>The older mark, still set by some password managers, that clipboard viewers should leave a copy alone.</summary>
    public const string ViewerIgnore = "Clipboard Viewer Ignore";

    /// <summary>Marks what Ferrolight itself put on the clipboard to paste, so it is not recorded again.</summary>
    public const string Own = "io.github.dilipbk.ferrolight.own";
}

/// <summary>What one copy is to be recorded as.</summary>
public enum CopyReading
{
    /// <summary>Nothing the clipboard history keeps, or nothing at all.</summary>
    Nothing,
    /// <summary>What Ferrolight put there itself to paste: left alone.</summary>
    Own,
    /// <summary>Marked as not to be kept, as password managers mark passwords: recorded as concealed, with nothing read.</summary>
    Concealed,
    Files,
    /// <summary>An image, read from its PNG form.</summary>
    Png,
    /// <summary>An image with only a bitmap, read from its DIB and made a PNG.</summary>
    Dib,
    RichText,
    Text,
}

/// <summary>
/// Decides what one copy is recorded as, from the names of the formats on the
/// clipboard, as the Mac's ClipboardWatcher does from the pasteboard's types.
/// Only what is needed is read afterwards, and nothing of a concealed copy.
/// The core decides whether it is kept (ADR 0004).
/// </summary>
public static class ClipboardReading
{
    /// <summary>
    /// What a copy with <paramref name="formats"/> is: never what Ferrolight put
    /// there; concealed when a password manager marked it, or when
    /// <see cref="ClipboardFormatNames.CanIncludeInHistory"/> is there and
    /// <paramref name="canIncludeInHistory"/>, its value, is 0 or could not be
    /// read; then copied files; then text, rich when an HTML or RTF form comes
    /// with it; then an image. Text comes before an image, unlike on the Mac,
    /// because Windows apps put a picture of what was copied beside its text, as
    /// a spreadsheet does with cells.
    /// </summary>
    public static CopyReading Read(IReadOnlyCollection<string> formats, uint? canIncludeInHistory)
    {
        bool Has(string format) => formats.Contains(format);

        if (Has(ClipboardFormatNames.Own))
        {
            return CopyReading.Own;
        }
        if (Has(ClipboardFormatNames.ExcludeFromMonitoring)
            || Has(ClipboardFormatNames.ViewerIgnore)
            || Has(ClipboardFormatNames.CanIncludeInHistory) && canIncludeInHistory is null or 0)
        {
            return CopyReading.Concealed;
        }
        if (Has(ClipboardFormatNames.Hdrop))
        {
            return CopyReading.Files;
        }
        if (Has(ClipboardFormatNames.UnicodeText))
        {
            return Has(ClipboardFormatNames.Html) || Has(ClipboardFormatNames.Rtf) ? CopyReading.RichText : CopyReading.Text;
        }
        if (Has(ClipboardFormatNames.Png))
        {
            return CopyReading.Png;
        }
        return Has(ClipboardFormatNames.Dib) || Has(ClipboardFormatNames.DibV5) ? CopyReading.Dib : CopyReading.Nothing;
    }
}
