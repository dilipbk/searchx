using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The label on each Result: the same words as on the Mac.</summary>
public class KindLabelTests
{
    [Theory]
    [InlineData(Kind.App, "App")]
    [InlineData(Kind.File, "File")]
    [InlineData(Kind.Folder, "Folder")]
    [InlineData(Kind.Answer, "Answer")]
    [InlineData(Kind.Clipboard, "Clipboard")]
    [InlineData(Kind.Settings, "Settings")]
    [InlineData(Kind.Suggestion, "Suggestion")]
    [InlineData(Kind.Scope, "Command")]
    [InlineData(Kind.Command, "Command")]
    [InlineData(Kind.WebSearch, "Web")]
    [InlineData(Kind.Quicklink, "Quicklink")]
    [InlineData(Kind.Snippet, "Snippet")]
    [InlineData(Kind.Window, "Window")]
    public void Each_kind_has_its_label(Kind kind, string label) => Assert.Equal(label, KindLabel.For(kind));
}
