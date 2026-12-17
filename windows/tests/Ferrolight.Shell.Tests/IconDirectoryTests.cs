using System.Buffers.Binary;
using System.Runtime.CompilerServices;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Reading an .ico file's directory, to hand Windows the one picture of the size
/// it draws: the app icon and the tray glyph brand/tools/draw.py writes (#156).
/// </summary>
public class IconDirectoryTests
{
    /// <summary>A file of brand/, found from this source file's place in the repository.</summary>
    internal static string Brand(string folder, string name, [CallerFilePath] string source = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(source)!, "..", "..", "..", "brand", folder, name));

    /// <summary>An .ico of square pictures of <paramref name="sizes"/>, each image <c>size</c> bytes of its own size's value.</summary>
    private static byte[] Ico(params int[] sizes)
    {
        var bytes = new List<byte>();
        var header = new byte[6 + 16 * sizes.Length];
        BinaryPrimitives.WriteUInt16LittleEndian(header.AsSpan(2), 1);
        BinaryPrimitives.WriteUInt16LittleEndian(header.AsSpan(4), (ushort)sizes.Length);
        var offset = header.Length;
        for (var i = 0; i < sizes.Length; i++)
        {
            var entry = header.AsSpan(6 + 16 * i);
            entry[0] = (byte)(sizes[i] % 256);
            entry[1] = (byte)(sizes[i] % 256);
            BinaryPrimitives.WriteUInt16LittleEndian(entry[4..], 1);
            BinaryPrimitives.WriteUInt16LittleEndian(entry[6..], 32);
            BinaryPrimitives.WriteUInt32LittleEndian(entry[8..], (uint)sizes[i]);
            BinaryPrimitives.WriteUInt32LittleEndian(entry[12..], (uint)offset);
            offset += sizes[i];
        }
        bytes.AddRange(header);
        foreach (var size in sizes)
        {
            bytes.AddRange(Enumerable.Repeat((byte)(size % 256), size));
        }
        return [.. bytes];
    }

    [Fact]
    public void Each_picture_is_read_with_its_size_and_place_and_256_is_written_as_0()
    {
        var ico = Ico(16, 32, 256);
        var entries = IconDirectory.Read(ico);
        Assert.Equal([(16, 16), (32, 32), (256, 256)], entries.Select(entry => (entry.Width, entry.Height)));
        Assert.Equal(6 + 16 * 3, entries[0].Offset);
        Assert.Equal([16, 32, 256], entries.Select(entry => entry.Length));
        Assert.All(IconDirectory.Image(ico, entries[1]).ToArray(), value => Assert.Equal(32, value));
    }

    [Theory]
    [InlineData(16, 16)]
    [InlineData(24, 32)] // none of 24: the smallest larger, which Windows scales down
    [InlineData(17, 32)]
    [InlineData(300, 256)] // larger than any: the largest
    public void The_picture_handed_to_Windows_is_the_size_asked_or_the_smallest_larger(int asked, int given)
    {
        Assert.Equal(given, IconDirectory.Nearest(IconDirectory.Read(Ico(16, 32, 256)), asked).Width);
    }

    [Fact]
    public void A_file_that_is_not_an_icon_or_is_cut_short_is_refused()
    {
        Assert.Throws<FormatException>(() => IconDirectory.Read([0x89, (byte)'P', (byte)'N', (byte)'G', 0, 0]));
        Assert.Throws<FormatException>(() => IconDirectory.Read(Ico(16, 32)[..40]));
        var ico = Ico(16);
        ico[6 + 12] = 0xFF; // the picture's place beyond the end
        Assert.Throws<FormatException>(() => IconDirectory.Read(ico));
        Assert.Throws<FormatException>(() => IconDirectory.Read(Ico()));
    }

    [Fact]
    public void The_app_icon_holds_every_size_the_shell_draws_at_100_to_200_percent()
    {
        var entries = IconDirectory.Read(File.ReadAllBytes(Brand("icon", "ferrolight.ico")));
        Assert.Equal([16, 20, 24, 32, 40, 48, 64, 256], entries.Select(entry => entry.Width));
        Assert.All(entries, entry => Assert.Equal(entry.Width, entry.Height));
    }
}
