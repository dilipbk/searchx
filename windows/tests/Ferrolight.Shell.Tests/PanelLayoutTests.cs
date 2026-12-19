using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Where the panel goes and how tall it is: the Mac's sizes, in device-independent pixels.</summary>
public class PanelLayoutTests
{
    [Fact]
    public void With_nothing_listed_the_panel_is_just_the_field() =>
        Assert.Equal(56, PanelLayout.Height(resultCount: 0));

    [Fact]
    public void Each_result_adds_a_row_up_to_eight()
    {
        Assert.Equal(56 + 1 + 44 + 12, PanelLayout.Height(1));
        Assert.Equal(56 + 1 + 8 * 44 + 12, PanelLayout.Height(8));
        Assert.Equal(PanelLayout.Height(8), PanelLayout.Height(50));
    }

    [Fact]
    public void The_line_naming_a_correction_adds_its_height_above_the_rows()
    {
        var workArea = new PixelRect(0, 0, 1920, 1080);

        Assert.Equal(
            PanelLayout.Place(workArea, scale: 1.0, resultCount: 2).Height + 32,
            PanelLayout.Place(workArea, scale: 1.0, resultCount: 2, textScale: 1.0, correcting: true).Height);
        Assert.Equal(
            PanelLayout.Place(workArea, scale: 1.5, resultCount: 2, textScale: 2.0).Height + 96,
            PanelLayout.Place(workArea, scale: 1.5, resultCount: 2, textScale: 2.0, correcting: true).Height);
        // With no rows there is no line.
        Assert.Equal(
            PanelLayout.Place(workArea, scale: 1.0, resultCount: 0).Height,
            PanelLayout.Place(workArea, scale: 1.0, resultCount: 0, textScale: 1.0, correcting: true).Height);
    }

    // The rulebook's geometry (docs/design/RULEBOOK.md, section 3.4), from the design tokens (ADR 0014).

    [Fact]
    public void Typed_text_and_the_names_under_it_share_one_column()
    {
        // L1: the field's glyph sits in a box the size of a row's icon, and the field has no inset of its own.
        Assert.Equal(56, PanelLayout.TextColumn);
        Assert.Equal(PanelLayout.TextColumn, PanelLayout.FieldLeading + Tokens.Panel.IconSide + Tokens.Panel.IconTextGap);
        Assert.Equal(
            PanelLayout.TextColumn,
            Tokens.Panel.Inset + Tokens.Panel.RowPadding + Tokens.Panel.IconSide + Tokens.Panel.IconTextGap);
    }

    [Fact]
    public void The_fields_glyph_and_the_icons_share_a_centre()
    {
        // L2
        Assert.Equal(30, PanelLayout.FieldLeading + Tokens.Panel.IconSide / 2);
        Assert.Equal(30, Tokens.Panel.Inset + Tokens.Panel.RowPadding + Tokens.Panel.IconSide / 2);
    }

    [Fact]
    public void The_drop_sits_as_far_from_the_separator_as_from_the_sides()
    {
        // S3: a 40 high drop in a 44 row, 8 from the Panel's sides and from the separator.
        Assert.Equal(2, PanelLayout.DropInset);
        Assert.Equal(Tokens.Panel.Inset, PanelLayout.ListPadding + PanelLayout.DropInset);
        Assert.Equal(Tokens.Panel.DropHeight, PanelLayout.RowHeight - 2 * PanelLayout.DropInset);
    }

    [Fact]
    public void The_correction_line_is_as_tall_as_a_heading() =>
        Assert.Equal(32, PanelLayout.CorrectionHeight);

    [Fact]
    public void The_panel_is_centred_with_its_top_a_fifth_of_the_way_down()
    {
        var workArea = new PixelRect(0, 0, 1920, 1040);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 0);
        Assert.Equal(new PixelRect((1920 - 680) / 2, 208, 680, 56), rect);
    }

    [Fact]
    public void On_a_scaled_monitor_the_sizes_are_scaled_to_physical_pixels()
    {
        var workArea = new PixelRect(0, 0, 3840, 2100);
        var rect = PanelLayout.Place(workArea, scale: 1.5, resultCount: 8);
        Assert.Equal(1020, rect.Width);
        Assert.Equal((int)Math.Round(PanelLayout.Height(8) * 1.5), rect.Height);
        Assert.Equal((3840 - 1020) / 2, rect.X);
        Assert.Equal(420, rect.Y);
    }

    [Fact]
    public void On_a_second_monitor_the_panel_stays_inside_it()
    {
        // A monitor to the left of the main one, with its taskbar at the top.
        var workArea = new PixelRect(-2560, 48, 2560, 1392);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 3);
        Assert.Equal(-2560 + (2560 - 680) / 2, rect.X);
        Assert.Equal(48 + (int)Math.Round(1392 * 0.2), rect.Y);
    }

    [Fact]
    public void On_a_short_screen_the_panel_lists_fewer_rows_and_ends_inside_its_work_area()
    {
        // A 1366×768 laptop at 150%, its taskbar 72 pixels high: eight rows would run past the screen.
        var workArea = new PixelRect(0, 0, 1366, 696);
        var rect = PanelLayout.Place(workArea, scale: 1.5, resultCount: 50);
        Assert.True(rect.Y + rect.Height <= 696, $"the panel ends at {rect.Y + rect.Height}");
        Assert.Equal((int)Math.Round(PanelLayout.Height(6) * 1.5), rect.Height);
    }

    [Fact]
    public void However_short_the_screen_one_row_is_still_listed()
    {
        var workArea = new PixelRect(0, 0, 800, 100);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 5);
        Assert.Equal((int)Math.Round(PanelLayout.Height(1)), rect.Height);
    }

    [Fact]
    public void Larger_text_makes_the_field_and_each_row_taller()
    {
        Assert.Equal(2 * 56, PanelLayout.Height(0, textScale: 2.0));
        Assert.Equal(2 * 56 + 1 + 2 * 44 + 12, PanelLayout.Height(1, textScale: 2.0));
        Assert.Equal(2 * 44, PanelLayout.RowHeightAt(2.0));
        Assert.Equal(PanelLayout.Height(3), PanelLayout.Height(3, textScale: 0.5));
    }

    [Fact]
    public void With_larger_text_the_panel_is_placed_at_its_taller_height()
    {
        var workArea = new PixelRect(0, 0, 1920, 1032);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 2, textScale: 1.5);
        Assert.Equal((int)Math.Round(PanelLayout.Height(2, textScale: 1.5)), rect.Height);
    }

    [Fact]
    public void A_monitor_narrower_than_the_panel_still_shows_all_of_its_width()
    {
        var workArea = new PixelRect(100, 0, 600, 800);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 0);
        Assert.Equal(600, rect.Width);
        Assert.Equal(100, rect.X);
    }

    [Fact]
    public void The_room_for_an_answer_ends_before_the_button_that_empties_the_field_even_while_it_is_hidden()
    {
        // The field shows its button only while it has the keyboard: room is kept for it whenever text is typed,
        // so the answer is placed the same before and after the field takes the keyboard.
        Assert.Equal(560, PanelLayout.AnswerRoomEnd(fieldRight: 600, clearButtonWidth: 40, clearButtonLeft: null));
        Assert.Equal(560, PanelLayout.AnswerRoomEnd(fieldRight: 600, clearButtonWidth: 40, clearButtonLeft: 560));
    }

    [Fact]
    public void A_button_drawn_further_left_than_its_width_says_moves_the_room_s_end_with_it()
    {
        Assert.Equal(550, PanelLayout.AnswerRoomEnd(fieldRight: 600, clearButtonWidth: 40, clearButtonLeft: 550));
    }

    [Fact]
    public void A_field_with_no_such_button_has_its_whole_width()
    {
        Assert.Equal(600, PanelLayout.AnswerRoomEnd(fieldRight: 600, clearButtonWidth: 0, clearButtonLeft: null));
        Assert.Equal(600, PanelLayout.AnswerRoomEnd(fieldRight: 600, clearButtonWidth: double.NaN, clearButtonLeft: null));
    }

    [Fact]
    public void With_the_preview_on_the_panel_is_1020_wide_the_results_680_and_the_preview_340() =>
        Assert.Equal((680.0, 340.0), PanelLayout.Widths(showsPreview: true, available: 1920));

    [Fact]
    public void With_the_preview_off_the_results_take_the_panel_s_680_and_the_preview_nothing() =>
        Assert.Equal((680.0, 0.0), PanelLayout.Widths(showsPreview: false, available: 1920));

    [Fact]
    public void On_a_narrow_screen_the_preview_shrinks_first_down_to_220_then_the_results()
    {
        Assert.Equal((680.0, 300.0), PanelLayout.Widths(showsPreview: true, available: 980));
        Assert.Equal((680.0, 220.0), PanelLayout.Widths(showsPreview: true, available: 900));
        Assert.Equal((580.0, 220.0), PanelLayout.Widths(showsPreview: true, available: 800));
        Assert.Equal((600.0, 0.0), PanelLayout.Widths(showsPreview: false, available: 600));
    }

    [Fact]
    public void With_the_preview_on_and_any_row_listed_the_panel_is_as_tall_as_eight_rows()
    {
        var workArea = new PixelRect(0, 0, 1920, 1040);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 2, showsPreview: true);
        Assert.Equal(new PixelRect((1920 - 1020) / 2, 208, 1020, (int)PanelLayout.Height(8)), rect);
        Assert.Equal((int)Math.Round(PanelLayout.Height(8, textScale: 1.5) * 1.5),
            PanelLayout.Place(new PixelRect(0, 0, 3840, 2100), scale: 1.5, resultCount: 1, textScale: 1.5, showsPreview: true).Height);
    }

    [Fact]
    public void With_the_preview_on_and_no_row_listed_the_panel_is_the_field_alone_but_keeps_its_width()
    {
        var workArea = new PixelRect(0, 0, 1920, 1040);
        Assert.Equal(new PixelRect((1920 - 1020) / 2, 208, 1020, 56), PanelLayout.Place(workArea, scale: 1.0, resultCount: 0, showsPreview: true));
    }

    [Fact]
    public void Turned_on_or_off_the_panel_widens_or_narrows_about_its_middle()
    {
        var workArea = new PixelRect(-1600, 40, 1600, 900);
        var off = PanelLayout.Place(workArea, scale: 1.25, resultCount: 3);
        var on = PanelLayout.Place(workArea, scale: 1.25, resultCount: 3, showsPreview: true);
        Assert.Equal(off.X + off.Width / 2, on.X + on.Width / 2, tolerance: 1);
        Assert.Equal(off.Y, on.Y);
        Assert.Equal((int)Math.Round(1020 * 1.25), on.Width);
    }

    [Fact]
    public void On_a_screen_narrower_than_the_preview_needs_the_panel_takes_the_whole_width()
    {
        // 1024 pixels at 125% is 819 device-independent pixels.
        var rect = PanelLayout.Place(new PixelRect(0, 0, 1024, 728), scale: 1.25, resultCount: 3, showsPreview: true);
        Assert.Equal(1024, rect.Width);
        Assert.Equal(0, rect.X);
    }

    [Fact]
    public void The_picture_is_asked_for_at_the_size_it_is_drawn_on_the_monitor()
    {
        Assert.Equal((308, 264), PanelLayout.PicturePixels(1.0));
        Assert.Equal((616, 528), PanelLayout.PicturePixels(2.0));
    }
}
