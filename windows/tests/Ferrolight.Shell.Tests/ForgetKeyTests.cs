using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Delete with Ctrl and Shift held, and nothing else, is the key that forgets
/// what was learned, as Shift-Command-Delete with nothing else is on the Mac.
/// Held down, only its first press forgets.
/// </summary>
public class ForgetKeyTests
{
    [Fact]
    public void Ctrl_and_shift_with_delete_forget()
    {
        Assert.Equal(ForgetPress.Forget, ForgetKey.Read(Modifiers.Control | Modifiers.Shift, repeated: false));
    }

    [Theory]
    [InlineData(Modifiers.None)]
    [InlineData(Modifiers.Control)]
    [InlineData(Modifiers.Shift)]
    [InlineData(Modifiers.Control | Modifiers.Shift | Modifiers.Alt)]
    [InlineData(Modifiers.Control | Modifiers.Shift | Modifiers.Windows)]
    public void Any_other_keys_with_delete_are_the_search_fields(Modifiers held)
    {
        Assert.Equal(ForgetPress.NotForget, ForgetKey.Read(held, repeated: false));
        Assert.Equal(ForgetPress.NotForget, ForgetKey.Read(held, repeated: true));
    }

    [Fact]
    public void Held_down_its_repeats_forget_nothing_more()
    {
        Assert.Equal(ForgetPress.Repeat, ForgetKey.Read(Modifiers.Control | Modifiers.Shift, repeated: true));
    }
}
