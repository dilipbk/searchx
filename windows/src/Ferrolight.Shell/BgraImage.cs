namespace Ferrolight.Shell;

/// <summary>A picture as four bytes a pixel, blue, green, red and alpha, row by row from the top.</summary>
public readonly record struct BgraImage
{
    /// <exception cref="ArgumentException"><paramref name="pixels"/> is not <paramref name="width"/> by <paramref name="height"/> pixels.</exception>
    public BgraImage(byte[] pixels, int width, int height)
    {
        if (pixels.Length != width * height * 4)
        {
            throw new ArgumentException($"{pixels.Length} bytes is not a {width}×{height} BGRA image.", nameof(pixels));
        }
        Pixels = pixels;
        Width = width;
        Height = height;
    }

    public byte[] Pixels { get; }

    public int Width { get; }

    public int Height { get; }
}
