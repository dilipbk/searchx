using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The search field and the model kept in step over a real core, as the panel
/// does: the field tells the model what was typed, and the model's text for the
/// field, which the core may change, is written back. A Scope made into a chip
/// takes the spaces around it, so the field can be told text the model then
/// holds differently; that must settle, not loop.
/// </summary>
public sealed class FieldSyncTests : IDisposable
{
    private readonly Boundary.Core _core = new();
    private readonly TempFolder _data = new("field-sync");
    private readonly SearchModel _model;
    private readonly Panel _panel;

    public FieldSyncTests()
    {
        _core.ReplaceItems(Kind.App,
        [
            new Item("Calculator", @"C:\Windows\System32\calc.exe"),
            new Item("Safari", @"C:\Program Files\Safari\safari.exe"),
        ]);
        Assert.True(_core.SetDataDirectory(_data.Path));
        _model = new SearchModel(_core, _ => { }, () => { }, _ => true);
        _panel = new Panel(_model);
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    /// <summary>
    /// The panel's search field as PanelWindow drives it: its text, its change
    /// passed to <see cref="FieldSync.TextChanged"/>, and the model drawn through
    /// <see cref="FieldSync.Draw"/> each time it changes. Drawing that comes back
    /// into itself too deep fails the test instead of overflowing the stack.
    /// </summary>
    private sealed class Panel
    {
        private readonly SearchModel _model;
        private int _depth;

        public Panel(SearchModel model)
        {
            _model = model;
            Sync = new FieldSync(model);
            _model.Changed += Render;
        }

        public FieldSync Sync { get; }

        public string Field { get; private set; } = "";

        /// <summary>The field's text becomes <paramref name="text"/> and it says so at once.</summary>
        public void Type(string text)
        {
            Field = text;
            Sync.TextChanged(Field);
        }

        /// <summary>The field's text becomes <paramref name="text"/>, and it has not said so yet.</summary>
        public void TypeUnseen(string text) => Field = text;

        private void Render()
        {
            if (++_depth > 10)
            {
                throw new InvalidOperationException($"the panel was drawn 10 deep: Query \"{_model.Query}\"");
            }
            try
            {
                if (Sync.Draw(Field) == FieldDraw.ShowQuery)
                {
                    Field = _model.FieldText;
                }
            }
            finally
            {
                _depth--;
            }
        }
    }

    [Fact]
    public void Typing_a_scope_makes_a_chip_and_empties_the_field()
    {
        _panel.Type("/app");
        _panel.Type(" ");

        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("", _panel.Field);

        _panel.Type("saf");

        Assert.Equal("/app saf", _model.Query);
        Assert.Equal("saf", _panel.Field);
    }

    [Fact]
    public void A_path_typed_letter_by_letter_drops_the_chip_its_first_letter_made()
    {
        // "/u" chooses Audio; "/us" fits no Scope, so the field shows it all.
        _panel.Type("/u");
        Assert.Equal("Audio", _model.Chip?.Label);
        Assert.Equal("", _panel.Field);

        _panel.Type("s");
        _panel.Type("/usr");

        Assert.Null(_model.Chip);
        Assert.Equal("/usr", _model.Query);
        Assert.Equal("/usr", _panel.Field);
    }

    [Fact]
    public void A_space_typed_into_the_empty_field_after_a_chip_joins_the_chip_and_the_field_stays_empty()
    {
        _panel.Type("/app");
        _panel.Type(" ");

        _panel.Type(" ");

        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("/app  ", _model.Query);
        Assert.Equal("", _panel.Field);

        _panel.Type("saf");

        Assert.Equal("/app  saf", _model.Query);
        Assert.Equal("saf", _panel.Field);
    }

    [Fact]
    public void A_space_typed_before_the_words_after_a_chip_joins_the_chip_and_the_words_stay()
    {
        _panel.Type("/app");
        _panel.Type(" ");
        _panel.Type("saf");

        // Home, then the space bar.
        _panel.Type(" saf");

        Assert.Equal("/app  saf", _model.Query);
        Assert.Equal("saf", _panel.Field);
    }

    [Fact]
    public void A_scope_and_a_space_pasted_into_the_empty_field_make_a_chip_once()
    {
        _panel.Type("/app ");

        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("/app ", _model.Query);
        Assert.Equal("", _panel.Field);
    }

    [Fact]
    public void A_scope_and_words_pasted_into_the_empty_field_make_a_chip_before_the_words()
    {
        _panel.Type("/app saf");

        Assert.Equal("/app saf", _model.Query);
        Assert.Equal("saf", _panel.Field);
    }

    [Fact]
    public void Typing_the_model_has_not_seen_is_kept_when_the_model_is_drawn_for_another_reason()
    {
        _panel.Type("calc");
        _panel.TypeUnseen("calcu");

        // The apps changed, and the model asked the core again for the Query it has.
        _model.Refresh();

        Assert.Equal("calcu", _model.Query);
        Assert.Equal("calcu", _panel.Field);
        Assert.Equal(1, _panel.Sync.TypingKept);
    }

    [Fact]
    public void Typing_the_model_has_not_seen_after_a_chip_is_kept_and_stays_after_the_chip()
    {
        _panel.Type("/app");
        _panel.Type(" ");
        _panel.TypeUnseen("saf");

        _model.Refresh();

        Assert.Equal("/app saf", _model.Query);
        Assert.Equal("saf", _panel.Field);
        Assert.Equal(1, _panel.Sync.TypingKept);
    }

    [Fact]
    public void A_space_the_model_has_not_seen_after_a_chip_is_kept_without_looping()
    {
        _panel.Type("/app");
        _panel.Type(" ");
        _panel.TypeUnseen(" ");

        _model.Refresh();

        Assert.Equal("/app  ", _model.Query);
        Assert.Equal("", _panel.Field);
    }

    [Fact]
    public void A_query_the_model_changed_itself_is_shown_in_the_field()
    {
        _panel.Type("calc");

        _model.ShowCalculationHistory();

        Assert.Equal("=", _panel.Field);
    }

    [Fact]
    public void Backspace_on_the_chip_keeps_the_words_in_the_field()
    {
        _panel.Type("/app saf");

        _model.RemoveScope();

        Assert.Null(_model.Chip);
        Assert.Equal("saf", _model.Query);
        Assert.Equal("saf", _panel.Field);
    }
}
