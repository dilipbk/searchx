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

    /// <summary>
    /// The premultiplied BGRA of an icon Windows drew twice, once on black
    /// (<paramref name="onBlack"/>) and once on white (<paramref name="onWhite"/>):
    /// what shows through it says how transparent each pixel is, whatever kind
    /// of icon it was (with alpha, or only a mask), and what it drew on black is
    /// its colour already multiplied by that alpha.
    /// </summary>
    public static byte[] FromBlackAndWhite(ReadOnlySpan<byte> onBlack, ReadOnlySpan<byte> onWhite)
    {
        var pixels = new byte[onBlack.Length];
        for (var i = 0; i + 3 < onBlack.Length; i += 4)
        {
            // The most any channel let the white through.
            var through = 0;
            for (var c = 0; c < 3; c++)
            {
                through = Math.Max(through, onWhite[i + c] - onBlack[i + c]);
            }
            var alpha = (byte)(255 - through);
            for (var c = 0; c < 3; c++)
            {
                pixels[i + c] = Math.Min(onBlack[i + c], alpha);
            }
            pixels[i + 3] = alpha;
        }
        return pixels;
    }
}
