using System.Buffers.Binary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The bitmaps the clipboard history reads and writes: a DIB made a BMP file for
/// Windows' imaging to decode, a DIB made from pixels to paste, and a PNG's size
/// read from its header.
/// </summary>
public sealed class ClipboardImagesTests
{
    /// <summary>A DIB with a BITMAPINFOHEADER: <paramref name="bitCount"/> bits a pixel, <paramref name="colors"/> palette entries, <paramref name="compression"/> 3 for bit fields.</summary>
    private static byte[] Dib(int width, int height, ushort bitCount, uint compression = 0, uint colors = 0, int headerSize = 40)
    {
        var stride = (width * bitCount + 31) / 32 * 4;
        var masks = compression == 3 && headerSize == 40 ? 12 : 0;
        var paletteEntries = colors != 0 ? colors : bitCount <= 8 ? 1u << bitCount : 0;
        var dib = new byte[headerSize + masks + paletteEntries * 4 + stride * Math.Abs(height)];
        BinaryPrimitives.WriteInt32LittleEndian(dib, headerSize);
        BinaryPrimitives.WriteInt32LittleEndian(dib.AsSpan(4), width);
        BinaryPrimitives.WriteInt32LittleEndian(dib.AsSpan(8), height);
        BinaryPrimitives.WriteUInt16LittleEndian(dib.AsSpan(12), 1);
        BinaryPrimitives.WriteUInt16LittleEndian(dib.AsSpan(14), bitCount);
        BinaryPrimitives.WriteUInt32LittleEndian(dib.AsSpan(16), compression);
        BinaryPrimitives.WriteUInt32LittleEndian(dib.AsSpan(32), colors);
        return dib;
    }

    private static uint PixelsStart(byte[] bmp) => BinaryPrimitives.ReadUInt32LittleEndian(bmp.AsSpan(10));

    [Fact]
    public void A_DIB_becomes_a_BMP_file_whose_pixels_start_after_the_header()
    {
        var dib = Dib(2, 2, 24);

        var bmp = ClipboardImages.AsBmpFile(dib);

        Assert.NotNull(bmp);
        Assert.Equal("BM"u8.ToArray(), bmp[..2]);
        Assert.Equal((uint)bmp.Length, BinaryPrimitives.ReadUInt32LittleEndian(bmp.AsSpan(2)));
        Assert.Equal(14u + 40, PixelsStart(bmp));
        Assert.Equal(dib, bmp[14..]);
    }

    [Fact]
    public void Bit_field_masks_after_a_short_header_come_before_the_pixels()
    {
        Assert.Equal(14u + 40 + 12, PixelsStart(ClipboardImages.AsBmpFile(Dib(2, 2, 32, compression: 3))!));
    }

    [Fact]
    public void A_version_5_header_holds_its_masks_itself()
    {
        Assert.Equal(14u + 124, PixelsStart(ClipboardImages.AsBmpFile(Dib(2, 2, 32, compression: 3, headerSize: 124))!));
    }

    [Fact]
    public void A_palette_comes_before_the_pixels()
    {
        Assert.Equal(14u + 40 + 256 * 4, PixelsStart(ClipboardImages.AsBmpFile(Dib(4, 4, 8))!));
        Assert.Equal(14u + 40 + 16 * 4, PixelsStart(ClipboardImages.AsBmpFile(Dib(4, 4, 8, colors: 16))!));
    }

    [Fact]
    public void Something_too_short_to_be_a_DIB_is_none()
    {
        Assert.Null(ClipboardImages.AsBmpFile([]));
        Assert.Null(ClipboardImages.AsBmpFile(new byte[20]));
        var lying = Dib(2, 2, 24);
        BinaryPrimitives.WriteInt32LittleEndian(lying, 4000);
        Assert.Null(ClipboardImages.AsBmpFile(lying));
    }

    [Fact]
    public void Pixels_become_a_bottom_up_32_bit_DIB()
    {
        // Two by two, top-down BGRA: the top row red and green, the bottom row blue and white.
        byte[] bgra = [0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255];

        var dib = ClipboardImages.DibFromBgra(2, 2, bgra);

        Assert.Equal(40 + 16, dib.Length);
        Assert.Equal(40, BinaryPrimitives.ReadInt32LittleEndian(dib));
        Assert.Equal(2, BinaryPrimitives.ReadInt32LittleEndian(dib.AsSpan(4)));
        Assert.Equal(2, BinaryPrimitives.ReadInt32LittleEndian(dib.AsSpan(8)));
        Assert.Equal(32, BinaryPrimitives.ReadUInt16LittleEndian(dib.AsSpan(14)));
        Assert.Equal(0u, BinaryPrimitives.ReadUInt32LittleEndian(dib.AsSpan(16)));
        // Bottom-up: the bottom row comes first.
        Assert.Equal(bgra[8..16], dib[40..48]);
        Assert.Equal(bgra[0..8], dib[48..56]);
    }

    [Fact]
    public void A_PNGs_size_is_read_from_its_header()
    {
        byte[] png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, (byte)'I', (byte)'H', (byte)'D', (byte)'R', 0, 0, 2, 128, 0, 0, 1, 224];

        Assert.Equal((640u, 480u), ClipboardImages.PngSize(png));
    }

    [Fact]
    public void Something_that_is_not_a_PNG_has_no_size()
    {
        Assert.Null(ClipboardImages.PngSize([]));
        Assert.Null(ClipboardImages.PngSize(new byte[24]));
    }

    [Fact]
    public void A_thumbnail_fits_the_size_keeping_its_shape_and_averages_the_pixels_it_covers()
    {
        // Four by two: the left half black, the right half white, opaque.
        byte[] bgra = [.. Enumerable.Range(0, 8).SelectMany(i => i % 4 < 2 ? new byte[] { 0, 0, 0, 255 } : [255, 255, 255, 255])];

        var (width, height, pixels) = ClipboardImages.Thumbnail(4, 2, bgra, size: 2);

        Assert.Equal(2, width);
        Assert.Equal(1, height);
        Assert.Equal([0, 0, 0, 255, 255, 255, 255, 255], pixels);
    }

    [Fact]
    public void A_thumbnail_of_an_image_smaller_than_the_size_is_the_image_premultiplied()
    {
        // One half-transparent white pixel.
        var (width, height, pixels) = ClipboardImages.Thumbnail(1, 1, [255, 255, 255, 128], size: 32);

        Assert.Equal((1, 1), (width, height));
        Assert.Equal([128, 128, 128, 128], pixels);
    }
}
