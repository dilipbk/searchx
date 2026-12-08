using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>A line too long for its room is cut in its middle, as the Mac cuts an answer's row, so its unit or ISO code stays in sight.</summary>
public class MiddleCutTests
{
    /// <summary>Every character 10 wide, as a fixed-width font would draw it.</summary>
    private static double Fixed(string text) => text.Length * 10;

    [Fact]
    public void A_line_that_fits_is_kept_whole()
    {
        Assert.Equal("138", MiddleCut.Cut("138", 30, Fixed));
        Assert.Equal("", MiddleCut.Cut("", 0, Fixed));
    }

    [Fact]
    public void A_line_too_long_keeps_its_start_and_its_end_with_an_ellipsis_between()
    {
        // 20 characters in room for 11: five from the start, the ellipsis, five from the end.
        Assert.Equal("12345…ABCDE", MiddleCut.Cut("1234567890XYZWVABCDE", 110, Fixed));
    }

    [Fact]
    public void An_answer_cut_in_its_middle_keeps_its_iso_code()
    {
        var cut = MiddleCut.Cut("1,234,567,890,123.45 EUR", 150, Fixed);

        Assert.EndsWith("EUR", cut);
        Assert.Contains(MiddleCut.Ellipsis, cut);
        Assert.True(Fixed(cut) <= 150, $"\"{cut}\" is {Fixed(cut)} wide");
    }

    [Fact]
    public void An_odd_character_left_over_goes_to_the_end()
    {
        // Room for 12: five from the start, six from the end.
        Assert.Equal("12345…VABCDE", MiddleCut.Cut("1234567890XYZWVABCDE", 120, Fixed));
    }

    [Fact]
    public void Spaces_beside_the_ellipsis_are_dropped()
    {
        // "1.3888 … metres per second" would show a gap on each side of the ellipsis.
        var cut = MiddleCut.Cut("1.388888888888888889 metres per second", 250, Fixed);

        Assert.DoesNotContain(" " + MiddleCut.Ellipsis, cut);
        Assert.DoesNotContain(MiddleCut.Ellipsis + " ", cut);
        Assert.EndsWith("per second", cut);
    }

    [Fact]
    public void With_room_for_nothing_but_the_ellipsis_only_it_is_left()
    {
        Assert.Equal(MiddleCut.Ellipsis, MiddleCut.Cut("1234567890", 10, Fixed));
        Assert.Equal(MiddleCut.Ellipsis, MiddleCut.Cut("1234567890", 0, Fixed));
    }

    [Fact]
    public void A_character_made_of_two_code_units_is_never_split()
    {
        // Each emoji is two UTF-16 code units: a cut between them would draw a broken character.
        var cut = MiddleCut.Cut("😀😀😀😀😀😀😀😀😀😀", 50, Fixed);

        Assert.True(cut.Replace(MiddleCut.Ellipsis, "").Length % 2 == 0, cut);
        Assert.True(char.IsSurrogatePair(cut, 0) && char.IsSurrogatePair(cut, cut.Length - 2), cut);
    }

    [Fact]
    public void The_cut_line_is_the_longest_that_fits()
    {
        // In a proportional font: wide "W"s and narrow "i"s.
        static double Proportional(string text) => text.Sum(c => c switch { 'W' => 18.0, 'i' => 4.0, _ => 9.0 });
        const string line = "WWWWWiiiiiWWWWWiiiiiWWWWW EUR";
        var longest = Enumerable.Range(0, line.Length).Reverse().First(kept => Proportional(MiddleCut.Keeping(line, kept)) <= 200);

        Assert.Equal(MiddleCut.Keeping(line, longest), MiddleCut.Cut(line, 200, Proportional));
    }

    [Fact]
    public void Keeping_some_characters_takes_half_from_each_end()
    {
        Assert.Equal("12…90", MiddleCut.Keeping("1234567890", 4));
        Assert.Equal("12…890", MiddleCut.Keeping("1234567890", 5));
        Assert.Equal(MiddleCut.Ellipsis, MiddleCut.Keeping("1234567890", 0));
    }
}
