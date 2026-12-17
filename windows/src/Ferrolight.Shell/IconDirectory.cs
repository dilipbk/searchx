using System.Buffers.Binary;

namespace Ferrolight.Shell;

/// <summary>
/// An .ico file's directory: which pictures it holds, of what size, and where.
/// Ferrolight's own icons, drawn by brand/tools/draw.py (#156), are read with it
/// to hand Windows the one picture of the size it draws.
/// </summary>
public static class IconDirectory
{
    /// <summary>One picture: its size in pixels, and where its bytes (a bitmap or a PNG) are in the file.</summary>
    public readonly record struct Entry(int Width, int Height, int Offset, int Length);

    /// <summary>The pictures <paramref name="ico"/> holds, in its order.</summary>
    /// <exception cref="FormatException">It is not an .ico file, holds no picture, or is cut short.</exception>
    public static IReadOnlyList<Entry> Read(ReadOnlySpan<byte> ico)
    {
        if (ico.Length < 6 || BinaryPrimitives.ReadUInt16LittleEndian(ico) != 0 || BinaryPrimitives.ReadUInt16LittleEndian(ico[2..]) != 1)
        {
            throw new FormatException("This is not an .ico file.");
        }
        var count = BinaryPrimitives.ReadUInt16LittleEndian(ico[4..]);
        if (count == 0 || ico.Length < 6 + 16 * count)
        {
            throw new FormatException("The .ico file holds no picture, or its directory is cut short.");
        }
        var entries = new Entry[count];
        for (var i = 0; i < count; i++)
        {
            var entry = ico[(6 + 16 * i)..];
            var length = BinaryPrimitives.ReadUInt32LittleEndian(entry[8..]);
            var offset = BinaryPrimitives.ReadUInt32LittleEndian(entry[12..]);
            if ((ulong)offset + length > (ulong)ico.Length)
            {
                throw new FormatException($"The .ico file's picture {i + 1} lies past its end.");
            }
            // A side of 256 is written as 0.
            entries[i] = new Entry(entry[0] == 0 ? 256 : entry[0], entry[1] == 0 ? 256 : entry[1], (int)offset, (int)length);
        }
        return entries;
    }

    /// <summary>
    /// The picture to draw at <paramref name="size"/> pixels: that size, or else
    /// the smallest larger, which Windows scales down well, or else the largest.
    /// </summary>
    public static Entry Nearest(IReadOnlyList<Entry> entries, int size)
    {
        var fits = entries.Where(entry => entry.Width >= size).ToList();
        return fits.Count > 0 ? fits.MinBy(entry => entry.Width) : entries.MaxBy(entry => entry.Width);
    }

    /// <summary>The bytes of <paramref name="entry"/>'s picture in <paramref name="ico"/>.</summary>
    public static ReadOnlySpan<byte> Image(ReadOnlySpan<byte> ico, Entry entry) => ico.Slice(entry.Offset, entry.Length);
}
