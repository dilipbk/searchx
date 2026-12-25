using System.Buffers.Binary;

namespace Ferrolight.Shell;

/// <summary>
/// The bitmaps the clipboard history reads and writes. Windows keeps every image
/// as PNG: a bitmap copied with only a DIB, as Print Screen puts it, is made a
/// BMP file for Windows' imaging to decode and encode as PNG; to paste, a PNG
/// is decoded to pixels and offered as a DIB too, for apps that take only that.
/// </summary>
public static class ClipboardImages
{
    private const int FileHeaderSize = 14;
    private const int InfoHeaderSize = 40;
    private const uint BiBitFields = 3;
    private const uint BiAlphaBitFields = 6;

    /// <summary>
    /// <paramref name="dib"/>, a packed DIB as CF_DIB or CF_DIBV5 hold it, as a
    /// BMP file: the 14-byte file header put before it, saying where its pixels
    /// start, after its header, any bit-field masks after a short header, and
    /// its palette. Null if it is too short to be one.
    /// </summary>
    public static byte[]? AsBmpFile(ReadOnlySpan<byte> dib)
    {
        if (dib.Length < InfoHeaderSize)
        {
            return null;
        }
        var headerSize = BinaryPrimitives.ReadInt32LittleEndian(dib);
        if (headerSize < InfoHeaderSize || headerSize > dib.Length)
        {
            return null;
        }
        var bitCount = BinaryPrimitives.ReadUInt16LittleEndian(dib[14..]);
        var compression = BinaryPrimitives.ReadUInt32LittleEndian(dib[16..]);
        var colorsUsed = BinaryPrimitives.ReadUInt32LittleEndian(dib[32..]);
        // A BITMAPINFOHEADER keeps the masks after it; later headers hold them.
        long masks = headerSize == InfoHeaderSize ? compression switch
        {
            BiBitFields => 12,
            BiAlphaBitFields => 16,
            _ => 0,
        } : 0;
        long palette = colorsUsed != 0 ? colorsUsed : bitCount is > 0 and <= 8 ? 1L << bitCount : 0;
        var pixelsStart = FileHeaderSize + headerSize + masks + palette * 4;
        if (pixelsStart > FileHeaderSize + dib.Length)
        {
            return null;
        }
        var file = new byte[FileHeaderSize + dib.Length];
        file[0] = (byte)'B';
        file[1] = (byte)'M';
        BinaryPrimitives.WriteUInt32LittleEndian(file.AsSpan(2), (uint)file.Length);
        BinaryPrimitives.WriteUInt32LittleEndian(file.AsSpan(10), (uint)pixelsStart);
        dib.CopyTo(file.AsSpan(FileHeaderSize));
        return file;
    }

    /// <summary>
    /// A packed DIB, as CF_DIB holds it, of <paramref name="width"/> by
    /// <paramref name="height"/> pixels of top-down 32-bit BGRA: a
    /// BITMAPINFOHEADER, then the rows bottom-up, as every app reads them.
    /// </summary>
    public static byte[] DibFromBgra(int width, int height, ReadOnlySpan<byte> bgra)
    {
        var stride = width * 4;
        var dib = new byte[InfoHeaderSize + stride * height];
        BinaryPrimitives.WriteInt32LittleEndian(dib, InfoHeaderSize);
        BinaryPrimitives.WriteInt32LittleEndian(dib.AsSpan(4), width);
        BinaryPrimitives.WriteInt32LittleEndian(dib.AsSpan(8), height);
        BinaryPrimitives.WriteUInt16LittleEndian(dib.AsSpan(12), 1);
        BinaryPrimitives.WriteUInt16LittleEndian(dib.AsSpan(14), 32);
        BinaryPrimitives.WriteUInt32LittleEndian(dib.AsSpan(20), (uint)(stride * height));
        for (var row = 0; row < height; row++)
        {
            bgra.Slice(row * stride, stride).CopyTo(dib.AsSpan(InfoHeaderSize + (height - 1 - row) * stride));
        }
        return dib;
    }

    /// <summary>A PNG's size in pixels, from its header; null if <paramref name="png"/> is not one.</summary>
    public static (uint Width, uint Height)? PngSize(ReadOnlySpan<byte> png)
    {
        ReadOnlySpan<byte> start = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, (byte)'I', (byte)'H', (byte)'D', (byte)'R'];
        if (png.Length < 24 || !png.StartsWith(start))
        {
            return null;
        }
        return (BinaryPrimitives.ReadUInt32BigEndian(png[16..]), BinaryPrimitives.ReadUInt32BigEndian(png[20..]));
    }

    /// <summary>
    /// The longest side, in pixels, of an image of <paramref name="width"/> by
    /// <paramref name="height"/> pixels drawn as large as <paramref name="box"/>
    /// allows, never larger than it is: the size <see cref="Thumbnail"/> takes.
    /// </summary>
    public static int LongestSideIn((int Width, int Height) box, int width, int height)
    {
        var scale = Math.Min(1.0, Math.Min((double)box.Width / width, (double)box.Height / height));
        return Math.Max(1, (int)Math.Floor(Math.Max(width, height) * scale));
    }

    /// <summary>
    /// A clipboard image's thumbnail for its row: <paramref name="width"/> by
    /// <paramref name="height"/> pixels of top-down straight-alpha BGRA, fitted
    /// within <paramref name="size"/> pixels square keeping its shape, each pixel
    /// the average of those it covers, never made larger, and with its alpha
    /// premultiplied, as the rows draw icons.
    /// </summary>
    public static (int Width, int Height, byte[] Bgra) Thumbnail(int width, int height, ReadOnlySpan<byte> bgra, int size)
    {
        var scale = Math.Min(1.0, (double)size / Math.Max(width, height));
        var fitWidth = Math.Max(1, (int)Math.Round(width * scale));
        var fitHeight = Math.Max(1, (int)Math.Round(height * scale));
        var pixels = new byte[fitWidth * fitHeight * 4];
        for (var y = 0; y < fitHeight; y++)
        {
            int top = y * height / fitHeight, bottom = Math.Max(top + 1, (y + 1) * height / fitHeight);
            for (var x = 0; x < fitWidth; x++)
            {
                int left = x * width / fitWidth, right = Math.Max(left + 1, (x + 1) * width / fitWidth);
                long blue = 0, green = 0, red = 0, alpha = 0;
                for (var sy = top; sy < bottom; sy++)
                {
                    for (var sx = left; sx < right; sx++)
                    {
                        var at = (sy * width + sx) * 4;
                        int a = bgra[at + 3];
                        // Premultiplied as it is summed, so a transparent pixel adds no colour.
                        blue += bgra[at] * a;
                        green += bgra[at + 1] * a;
                        red += bgra[at + 2] * a;
                        alpha += a;
                    }
                }
                var count = (bottom - top) * (right - left);
                var to = (y * fitWidth + x) * 4;
                pixels[to] = (byte)((blue + 127 * count) / (255 * count));
                pixels[to + 1] = (byte)((green + 127 * count) / (255 * count));
                pixels[to + 2] = (byte)((red + 127 * count) / (255 * count));
                pixels[to + 3] = (byte)((alpha + count / 2) / count);
            }
        }
        return (fitWidth, fitHeight, pixels);
    }
}
