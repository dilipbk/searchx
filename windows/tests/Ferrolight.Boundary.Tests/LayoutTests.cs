using System.Runtime.CompilerServices;
using Ferrolight.Boundary.Interop;
using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// The generated structs have the size and field offsets the core lays them out
/// with on 64-bit Windows (the numbers clang gives for the header; crates/ferrolight-ffi/tests/abi.rs
/// checks the header against Rust's layout), and C bool is one byte.
/// </summary>
public unsafe class LayoutTests
{
    private static int Offset<T>(ref T start, ref byte field) =>
        (int)Unsafe.ByteOffset(ref Unsafe.As<T, byte>(ref start), ref field);

    [Fact]
    public void Pointers_are_eight_bytes_as_on_x64_and_ARM64()
    {
        Assert.Equal(8, sizeof(nuint));
        Assert.Equal(8, sizeof(byte*));
    }

    [Fact]
    public void Bool_is_one_byte() => Assert.Equal(1, sizeof(bool));

    [Fact]
    public void Item() => Assert.Equal(32, sizeof(FerrolightItem));

    [Fact]
    public void Text() => Assert.Equal(16, sizeof(FerrolightText));

    [Fact]
    public void CodePart()
    {
        Assert.Equal(12, sizeof(FerrolightCodePart));
        var p = new FerrolightCodePart();
        Assert.Equal(4, Offset(ref p, ref Unsafe.As<uint, byte>(ref p.length)));
        Assert.Equal(8, Offset(ref p, ref Unsafe.As<uint, byte>(ref p.kind)));
    }

    [Fact]
    public void Result()
    {
        Assert.Equal(216, sizeof(FerrolightResult));
        var r = new FerrolightResult();
        Assert.Equal(32, Offset(ref r, ref Unsafe.As<uint, byte>(ref r.kind)));
        Assert.Equal(36, Offset(ref r, ref Unsafe.As<uint, byte>(ref r.tier)));
        Assert.Equal(152, Offset(ref r, ref Unsafe.As<long, byte>(ref r.entry_id)));
        Assert.Equal(160, Offset(ref r, ref Unsafe.As<long, byte>(ref r.copied_at_ms)));
        Assert.Equal(184, Offset(ref r, ref Unsafe.As<uint, byte>(ref r.content_kind)));
        Assert.Equal(188, Offset(ref r, ref Unsafe.As<uint, byte>(ref r.entry_type)));
        Assert.Equal(192, Offset(ref r, ref Unsafe.As<uint, byte>(ref r.colour)));
        Assert.Equal(196, Offset(ref r, ref Unsafe.As<bool, byte>(ref r.has_picture)));
        Assert.Equal(197, Offset(ref r, ref Unsafe.As<bool, byte>(ref r.pinned)));
        Assert.Equal(198, Offset(ref r, ref Unsafe.As<bool, byte>(ref r.forgettable)));
        Assert.Equal(199, Offset(ref r, ref Unsafe.As<bool, byte>(ref r.choosable)));
        Assert.Equal(200, Offset(ref r, ref Unsafe.As<bool, byte>(ref r.may_show_in_field)));
        Assert.Equal(208, Offset(ref r, ref Unsafe.As<ulong, byte>(ref r.window_id)));
    }

    [Fact]
    public void Window()
    {
        Assert.Equal(64, sizeof(FerrolightWindow));
        var w = new FerrolightWindow();
        Assert.Equal(56, Offset(ref w, ref Unsafe.As<uint, byte>(ref w.place)));
    }

    [Fact]
    public void IndexStatus()
    {
        Assert.Equal(40, sizeof(FerrolightIndexStatus));
        var s = new FerrolightIndexStatus();
        Assert.Equal(32, Offset(ref s, ref Unsafe.As<uint, byte>(ref s.state)));
        Assert.Equal(36, Offset(ref s, ref Unsafe.As<bool, byte>(ref s.loaded_saved_index)));
    }

    [Fact]
    public void ReleaseOutcome()
    {
        Assert.Equal(56, sizeof(FerrolightReleaseOutcome));
        var o = new FerrolightReleaseOutcome();
        Assert.Equal(48, Offset(ref o, ref Unsafe.As<uint, byte>(ref o.outcome)));
    }

    [Fact]
    public void PreviewContents()
    {
        Assert.Equal(40, sizeof(FerrolightPreviewContents));
        var p = new FerrolightPreviewContents();
        Assert.Equal(16, Offset(ref p, ref Unsafe.As<ulong, byte>(ref p.size)));
        Assert.Equal(32, Offset(ref p, ref Unsafe.As<uint, byte>(ref p.shows)));
        Assert.Equal(36, Offset(ref p, ref Unsafe.As<bool, byte>(ref p.has_size)));
        Assert.Equal(37, Offset(ref p, ref Unsafe.As<bool, byte>(ref p.has_modified)));
        Assert.Equal(38, Offset(ref p, ref Unsafe.As<bool, byte>(ref p.is_gone)));
    }

    [Fact]
    public void Quicklink() => Assert.Equal(64, sizeof(FerrolightQuicklink));

    [Fact]
    public void Snippet()
    {
        Assert.Equal(64, sizeof(FerrolightSnippet));
        Assert.Equal(64, sizeof(FerrolightFilling));
    }

    [Fact]
    public void ItemKeys()
    {
        Assert.Equal(72, sizeof(FerrolightItemKeys));
        var i = new FerrolightItemKeys();
        Assert.Equal(64, Offset(ref i, ref Unsafe.As<uint, byte>(ref i.kind)));
        Assert.Equal(68, Offset(ref i, ref Unsafe.As<bool, byte>(ref i.gone)));
    }

    [Fact]
    public void SettingsProblem()
    {
        Assert.Equal(40, sizeof(FerrolightSettingsProblem));
        var p = new FerrolightSettingsProblem();
        Assert.Equal(32, Offset(ref p, ref Unsafe.As<uint, byte>(ref p.line)));
    }

    [Fact]
    public void Copied()
    {
        Assert.Equal(152, sizeof(FerrolightCopied));
        var c = new FerrolightCopied();
        Assert.Equal(72, Offset(ref c, ref Unsafe.As<uint, byte>(ref c.image_format)));
        Assert.Equal(80, Offset(ref c, ref Unsafe.As<uint, byte>(ref c.image_height)));
        Assert.Equal(136, Offset(ref c, ref Unsafe.As<long, byte>(ref c.copied_at_ms)));
        Assert.Equal(144, Offset(ref c, ref Unsafe.As<bool, byte>(ref c.concealed)));
        Assert.Equal(145, Offset(ref c, ref Unsafe.As<bool, byte>(ref c.transient)));
    }
}
