namespace Ferrolight.Shell;

/// <summary>
/// An icon's pixels, as Windows draws them into a 32-bit bitmap, made ready for
/// WinUI: BGRA with premultiplied alpha. Windows does not document the alpha
/// of the icon it hands back, so it is read from the pixels themselves.
/// </summary>
public static class IconPixels
{
    /// <summary>
    /// Makes <paramref name="bgra"/> premultiplied, in place. An icon with no alpha
    /// at all (all zero) is opaque; one with a colour above its pixel's alpha
    /// carries straight alpha and is premultiplied; otherwise it already is.
    /// </summary>
    public static void Normalise(byte[] bgra)
    {
        var anyAlpha = false;
        var straight = false;
        for (var i = 0; i < bgra.Length; i += 4)
        {
            var alpha = bgra[i + 3];
            anyAlpha |= alpha != 0;
            straight |= bgra[i] > alpha || bgra[i + 1] > alpha || bgra[i + 2] > alpha;
        }
        if (!anyAlpha)
        {
            for (var i = 3; i < bgra.Length; i += 4)
            {
                bgra[i] = 255;
            }
        }
        else if (straight)
        {
            for (var i = 0; i < bgra.Length; i += 4)
            {
                var alpha = bgra[i + 3];
                bgra[i] = (byte)((bgra[i] * alpha + 127) / 255);
                bgra[i + 1] = (byte)((bgra[i + 1] * alpha + 127) / 255);
                bgra[i + 2] = (byte)((bgra[i + 2] * alpha + 127) / 255);
            }
        }
    }

    /// <summary>Whether no pixel of <paramref name="bgra"/> is visible.</summary>
    public static bool IsBlank(ReadOnlySpan<byte> bgra)
    {
        for (var i = 3; i < bgra.Length; i += 4)
        {
            if (bgra[i] != 0)
            {
                return false;
            }
        }
        return true;
    }
}
