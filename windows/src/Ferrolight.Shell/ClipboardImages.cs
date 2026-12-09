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
}
