using System.Reflection;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// Nothing in the header is missed: every function it declares has a generated
/// declaration and is exported by the core, and every code has its constant.
/// Read from the files themselves, so this holds compiled ahead of time too.
/// </summary>
public partial class CoverageTests
{
    // crates/ferrolight-ffi/tests/abi.rs checks the same count from the Rust side.
    private const int FunctionCount = 100;

    private static string Header => File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "ferrolight.h")).ReplaceLineEndings("\n");

    private static string Generated => File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "Ferrolight.g.cs.txt")).ReplaceLineEndings("\n");

    /// <summary>The names of the functions the header declares, from each declaration's line.</summary>
    private static List<string> HeaderFunctions() =>
        HeaderFunctionPattern().Matches(Header).Select(m => m.Groups[1].Value).ToList();

    [GeneratedRegex(@"^[A-Za-z].*?\b(ferrolight_[a-z0-9_]+)\(", RegexOptions.Multiline)]
    private static partial Regex HeaderFunctionPattern();

    [GeneratedRegex(@"^#define (FERROLIGHT_[A-Z0-9_]+) (0x[0-9A-Fa-f]+|[0-9]+)u$", RegexOptions.Multiline)]
    private static partial Regex HeaderCodePattern();

    [Fact]
    public void The_header_declares_every_function_the_core_exports()
    {
        var functions = HeaderFunctions();
        Assert.Equal(FunctionCount, functions.Count);
        Assert.Equal(functions.Count, functions.Distinct().Count());
    }

    [Fact]
    public void Every_function_in_the_header_has_a_generated_declaration()
    {
        var generated = Generated;
        var missing = HeaderFunctions().Where(name => !generated.Contains($" {name}(")).ToList();
        Assert.Empty(missing);
        Assert.Equal(FunctionCount, Regex.Matches(generated, @"public static extern ").Count);
    }

    [Fact]
    public void Every_function_in_the_header_is_exported_by_the_core()
    {
        var library = NativeLibrary.Load("ferrolight_ffi", typeof(Core).Assembly, DllImportSearchPath.AssemblyDirectory);
        try
        {
            var missing = HeaderFunctions().Where(name => !NativeLibrary.TryGetExport(library, name, out _)).ToList();
            Assert.Empty(missing);
        }
        finally
        {
            NativeLibrary.Free(library);
        }
    }

    [Fact]
    public void The_core_is_looked_for_only_beside_the_app_and_in_System32()
    {
        // Never in the current folder or on PATH, where another file of its name could be planted.
        var searched = typeof(Core).Assembly.GetCustomAttribute<DefaultDllImportSearchPathsAttribute>();
        Assert.NotNull(searched);
        Assert.Equal(DllImportSearchPath.AssemblyDirectory | DllImportSearchPath.System32, searched.Paths);
    }

    [Fact]
    public void Every_code_in_the_header_has_a_generated_constant_with_its_value()
    {
        var codes = HeaderCodePattern().Matches(Header);
        Assert.NotEmpty(codes);
        var generated = Generated;
        foreach (Match code in codes)
        {
            var name = code.Groups[1].Value;
            var value = code.Groups[2].Value;
            Assert.Contains($"public const uint {name} = {value.ToUpperInvariant().Replace("0X", "0x")}U;", generated);
        }
    }

    [Fact]
    public void The_generated_constants_have_the_header_values()
    {
        Assert.Equal(0u, Interop.Native.FERROLIGHT_KIND_APP);
        Assert.Equal(8u, Interop.Native.FERROLIGHT_KIND_WEB_SEARCH);
        Assert.Equal(1u, Interop.Native.FERROLIGHT_TIER_NAME_PREFIX);
        Assert.Equal(0xFFFFFFFFu, Interop.Native.FERROLIGHT_TIER_NONE);
        Assert.Equal((uint)Kind.WebSearch, Interop.Native.FERROLIGHT_KIND_WEB_SEARCH);
        Assert.Equal((uint)Tier.None, Interop.Native.FERROLIGHT_TIER_NONE);
    }
}
