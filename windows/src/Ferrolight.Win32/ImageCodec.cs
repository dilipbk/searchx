using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Imaging;
using Windows.Win32.System.Com;
using Windows.Win32.System.Com.StructuredStorage;
using Windows.Win32.System.Memory;

namespace Ferrolight.Win32;

/// <summary>An image decoded: <see cref="Width"/> by <see cref="Height"/> pixels of top-down 32-bit BGRA.</summary>
public sealed record DecodedImage(int Width, int Height, byte[] Bgra);

/// <summary>
/// Images decoded and encoded with Windows' own imaging (WIC), which reads every
/// format Windows knows: a bitmap copied as a DIB, made a BMP file, is kept as
/// PNG, and a PNG is decoded to paste it as a DIB too. Any thread.
/// </summary>
public static unsafe class ImageCodec
{
    /// <summary>The most pixels decoded, past the 20 MiB a PNG is kept to: 100 million, a 10,000 by 10,000 image.</summary>
    public const long MaxPixels = 100_000_000;

    /// <summary>The image in <paramref name="encoded"/>, a file in any format Windows reads; null if it reads none, or it is too large.</summary>
    public static DecodedImage? Decode(ReadOnlySpan<byte> encoded)
    {
        if (encoded.IsEmpty)
        {
            return null;
        }
        using var imaging = new Imaging();
        if (imaging.Factory == null)
        {
            return null;
        }
        var factory = imaging.Factory;
        {
            IWICStream* stream = null;
            IWICBitmapDecoder* decoder = null;
            IWICBitmapFrameDecode* frame = null;
            IWICBitmapSource* converted = null;
            try
            {
                factory->CreateStream(&stream);
                fixed (byte* start = encoded)
                {
                    // The stream reads the bytes where they are, so all of the decoding happens while they are fixed.
                    stream->InitializeFromMemory(start, (uint)encoded.Length);
                    decoder = factory->CreateDecoderFromStream((IStream*)stream, null, WICDecodeOptions.WICDecodeMetadataCacheOnDemand);
                    decoder->GetFrame(0, &frame);
                    var bgra = PInvoke.GUID_WICPixelFormat32bppBGRA;
                    PInvoke.WICConvertBitmapSource(&bgra, (IWICBitmapSource*)frame, &converted).ThrowOnFailure();
                    uint width, height;
                    converted->GetSize(&width, &height);
                    if (width == 0 || height == 0 || (long)width * height > MaxPixels)
                    {
                        return null;
                    }
                    var pixels = new byte[checked((int)(width * height * 4))];
                    fixed (byte* target = pixels)
                    {
                        converted->CopyPixels(null, width * 4, (uint)pixels.Length, target);
                    }
                    return new DecodedImage((int)width, (int)height, pixels);
                }
            }
            catch (Exception exception)
            {
                Log.Error($"an image could not be read: {exception.Message}");
                return null;
            }
            finally
            {
                Release(converted);
                Release(frame);
                Release(decoder);
                Release(stream);
            }
        }
    }

    /// <summary><paramref name="image"/> encoded as a PNG file; null if Windows could not.</summary>
    public static byte[]? EncodePng(DecodedImage image)
    {
        using var imaging = new Imaging();
        if (imaging.Factory == null)
        {
            return null;
        }
        var factory = imaging.Factory;
        IStream* output = null;
        IWICBitmapEncoder* encoder = null;
        IWICBitmapFrameEncode* frame = null;
        IPropertyBag2* options = null;
        try
        {
            PInvoke.CreateStreamOnHGlobal(HGLOBAL.Null, true, &output).ThrowOnFailure();
            var png = PInvoke.GUID_ContainerFormatPng;
            encoder = factory->CreateEncoder(&png, null);
            encoder->Initialize(output, WICBitmapEncoderCacheOption.WICBitmapEncoderNoCache);
            encoder->CreateNewFrame(&frame, &options);
            frame->Initialize(options);
            frame->SetSize((uint)image.Width, (uint)image.Height);
            var format = PInvoke.GUID_WICPixelFormat32bppBGRA;
            frame->SetPixelFormat(&format);
            if (format != PInvoke.GUID_WICPixelFormat32bppBGRA)
            {
                // PNG takes BGRA as it is; anything else would need converting first.
                return null;
            }
            fixed (byte* pixels = image.Bgra)
            {
                frame->WritePixels((uint)image.Height, (uint)image.Width * 4, (uint)image.Bgra.Length, pixels);
            }
            frame->Commit();
            encoder->Commit();
            return StreamBytes(output);
        }
        catch (Exception exception)
        {
            Log.Error($"an image could not be written: {exception.Message}");
            return null;
        }
        finally
        {
            Release(options);
            Release(frame);
            Release(encoder);
            Release(output);
        }
    }

    /// <summary>
    /// A packed DIB, as CF_DIB holds it, kept as a PNG file, with its size in
    /// pixels; null if Windows could not read it.
    /// </summary>
    public static (byte[] Png, int Width, int Height)? DibToPng(ReadOnlySpan<byte> dib) =>
        Shell.ClipboardImages.AsBmpFile(dib) is byte[] bmp && Decode(bmp) is { } image && EncodePng(image) is byte[] png
            ? (png, image.Width, image.Height)
            : null;

    /// <summary>The bytes written to <paramref name="stream"/>, a stream on memory.</summary>
    private static byte[] StreamBytes(IStream* stream)
    {
        STATSTG stat;
        // STATFLAG_NONAME: the stream's name is not wanted.
        stream->Stat(&stat, 1);
        HGLOBAL memory;
        PInvoke.GetHGlobalFromStream(stream, &memory).ThrowOnFailure();
        var start = (byte*)PInvoke.GlobalLock(memory);
        try
        {
            return new ReadOnlySpan<byte>(start, checked((int)stat.cbSize)).ToArray();
        }
        finally
        {
            PInvoke.GlobalUnlock(memory);
        }
    }

    /// <summary>
    /// Windows' imaging factory for one call, with COM set up on this thread for
    /// it if it was not; <see cref="Factory"/> is null if it could not be made.
    /// </summary>
    private readonly ref struct Imaging
    {
        // S_OK or S_FALSE is undone after; a thread COM was set up on otherwise, as the interface's, is used as it is.
        private readonly bool _initialized;

        public Imaging()
        {
            _initialized = PInvoke.CoInitializeEx(null, COINIT.COINIT_MULTITHREADED).Succeeded;
            IWICImagingFactory* factory = null;
            var clsid = PInvoke.CLSID_WICImagingFactory;
            var iid = IWICImagingFactory.IID_Guid;
            Factory = PInvoke.CoCreateInstance(&clsid, null, CLSCTX.CLSCTX_INPROC_SERVER, &iid, (void**)&factory).Succeeded ? factory : null;
        }

        public IWICImagingFactory* Factory { get; }

        public void Dispose()
        {
            Release(Factory);
            if (_initialized)
            {
                PInvoke.CoUninitialize();
            }
        }
    }

    private static void Release<T>(T* pointer) where T : unmanaged
    {
        if (pointer != null)
        {
            ((IUnknown*)pointer)->Release();
        }
    }
}
