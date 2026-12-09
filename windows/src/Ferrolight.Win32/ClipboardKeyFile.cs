using System.Text;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Security.Cryptography;

namespace Ferrolight.Win32;

/// <summary>
/// The clipboard history's key, kept in a file in Ferrolight's data folder
/// (ADR 0007), protected with DPAPI for the person signed in to Windows: only
/// they, on this computer, can read it back, as the Mac keeps it in the
/// person's keychain.
/// </summary>
public sealed unsafe class ClipboardKeyFile(string path) : IClipboardKeyStore
{
    /// <summary>The file's name in the data folder.</summary>
    public const string FileName = "clipboard-history.key";

    // Ties the protected key to this use, so another app's DPAPI data is not taken for it.
    private static readonly byte[] Entropy = Encoding.UTF8.GetBytes("io.github.dilipbk.ferrolight clipboard-history");

    /// <summary>The file the key is kept in.</summary>
    public string Path => path;

    public KeyRead TryRead(out byte[] key)
    {
        key = [];
        byte[] protectedKey;
        try
        {
            if (!File.Exists(path))
            {
                return KeyRead.Missing;
            }
            protectedKey = File.ReadAllBytes(path);
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            Log.Error($"the clipboard history's key could not be read from {path}: {exception.Message}");
            return KeyRead.Unreadable;
        }
        if (Unprotect(protectedKey) is not byte[] unprotected)
        {
            Log.Error($"the clipboard history's key in {path} could not be unprotected for this person.");
            return KeyRead.Unreadable;
        }
        key = unprotected;
        return KeyRead.Found;
    }

    public bool Save(ReadOnlySpan<byte> key)
    {
        if (Protect(key) is not byte[] protectedKey)
        {
            Log.Error("the clipboard history's key could not be protected.");
            return false;
        }
        // Written beside the file and moved over it, so a key half written never replaces a whole one.
        var written = path + ".new";
        try
        {
            Directory.CreateDirectory(System.IO.Path.GetDirectoryName(path)!);
            File.WriteAllBytes(written, protectedKey);
            File.Move(written, path, overwrite: true);
            return true;
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            Log.Error($"the clipboard history's key could not be saved in {path}: {exception.Message}");
            return false;
        }
    }

    /// <summary><paramref name="data"/> protected for the person signed in; null if DPAPI refused.</summary>
    private static byte[]? Protect(ReadOnlySpan<byte> data)
    {
        fixed (byte* start = data)
        fixed (byte* entropy = Entropy)
        fixed (char* description = "Ferrolight clipboard history")
        {
            var input = new CRYPT_INTEGER_BLOB { cbData = (uint)data.Length, pbData = start };
            var extra = new CRYPT_INTEGER_BLOB { cbData = (uint)Entropy.Length, pbData = entropy };
            CRYPT_INTEGER_BLOB output;
            if (!PInvoke.CryptProtectData(&input, description, &extra, null, null, PInvoke.CRYPTPROTECT_UI_FORBIDDEN, &output))
            {
                return null;
            }
            return Taken(output);
        }
    }

    /// <summary><paramref name="data"/>, protected for the person signed in, unprotected; null if it is not theirs or not DPAPI data.</summary>
    private static byte[]? Unprotect(ReadOnlySpan<byte> data)
    {
        fixed (byte* start = data)
        fixed (byte* entropy = Entropy)
        {
            var input = new CRYPT_INTEGER_BLOB { cbData = (uint)data.Length, pbData = start };
            var extra = new CRYPT_INTEGER_BLOB { cbData = (uint)Entropy.Length, pbData = entropy };
            CRYPT_INTEGER_BLOB output;
            if (!PInvoke.CryptUnprotectData(&input, null, &extra, null, null, PInvoke.CRYPTPROTECT_UI_FORBIDDEN, &output))
            {
                return null;
            }
            return Taken(output);
        }
    }

    /// <summary>The bytes DPAPI gave, copied out, its memory wiped and freed.</summary>
    private static byte[] Taken(CRYPT_INTEGER_BLOB output)
    {
        var bytes = new Span<byte>(output.pbData, (int)output.cbData);
        var copy = bytes.ToArray();
        bytes.Clear();
        PInvoke.LocalFree((HLOCAL)(nint)output.pbData);
        return copy;
    }
}
