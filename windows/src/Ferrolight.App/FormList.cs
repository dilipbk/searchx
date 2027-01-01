using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Windows.System;

namespace Ferrolight.App;

/// <summary>A row of a <see cref="FormList"/>: its glyph, its name over its details, and under them why it does not work, if it does not; or what was just removed, which Undo puts back.</summary>
internal sealed record ListRow(string Glyph, string Name, string Details, string Problem, bool IsRemoved = false);

/// <summary>
/// A list in the settings window whose entries are changed on a form in the entry's
/// place, as on the Mac: the Quicklinks (ADR 0019), the Snippets (ADR 0021),
/// and the other Items with a Keyword or a hotkey (ADR 0020). A row for each, with Edit and Remove. Enter saves
/// the form and Esc cancels; what the core refuses is said under its fields, which
/// keep what was typed. The rows are made again only when one changes, so typing keeps
/// the keyboard.
/// </summary>
internal abstract class FormList
{
    private readonly string _key, _empty;
    /// <summary>What adds an entry; null where one is added elsewhere.</summary>
    private readonly Button? _add;
    private readonly StackPanel _rows = new() { Spacing = 10 };
    private readonly StackPanel _form = new() { Spacing = 10 };
    private readonly TextBlock _refused = Ui.Problem(""), _problem = Ui.Problem("");
    /// <summary>The Edit button of each row, in order, or Undo for one removed.</summary>
    private readonly List<Button> _edits = [];
    /// <summary>Whether an input method is composing text, whose Enter and Esc are its own.</summary>
    private bool _composing;

    // What was drawn last: the rows, whether they could be changed, what the form was of, and where in the list it is, -1 for nowhere.
    private IReadOnlyList<ListRow>? _drawn;
    private bool _drawnEnabled;
    private object? _drawnEdit;
    private int _formAt = -1;

    /// <summary>The row that has the keyboard once the list is drawn without the one just removed.</summary>
    private int? _keyboardTo;

    /// <summary>What is given the keyboard once it is drawn; null once it has it.</summary>
    private Control? _awaited;

    /// <summary>The list whose setting is <paramref name="key"/>, which says <paramref name="empty"/> while there is nothing in it, and has the button <paramref name="add"/> under it, if any.</summary>
    protected FormList(SettingsModel model, string key, string empty, Button? add = null)
    {
        (Model, _key, _empty, _add) = (model, key, empty, add);
        Recorder = new HotKeyRecorder(model, key, "Hotkey");
        View = new StackPanel { Spacing = 10, Children = { _rows } };
        if (add is not null)
        {
            View.Children.Add(add);
        }
        View.Children.Add(_problem);
    }

    protected SettingsModel Model { get; }

    /// <summary>The rows as the settings have them.</summary>
    protected abstract IReadOnlyList<ListRow> Rows { get; }

    /// <summary>What the form is of, as it starts or as the core refused it; null while there is no form.</summary>
    protected abstract object? Editing { get; }

    /// <summary>Which row the form takes the place of; the number of rows for one that is not listed.</summary>
    protected abstract int EditingAt { get; }

    /// <summary>The field that has the keyboard as the form opens.</summary>
    protected abstract TextBox First { get; }

    /// <summary>Puts what <see cref="Editing"/> starts with in the fields.</summary>
    protected abstract void Fill();

    protected abstract void Edit(int at);
    protected abstract void Remove(int at);
    /// <summary>The row that has the keyboard once the form at <paramref name="formAt"/> closes: in its place, unless saving moved it.</summary>
    protected virtual int RowAfter(int formAt) => formAt;
    /// <summary>Puts back the one just removed; for a list that offers to.</summary>
    protected virtual void Undo() { }
    protected abstract void Save();
    protected abstract void Cancel();

    /// <summary>Everything the list shows.</summary>
    public StackPanel View { get; }

    /// <summary>The form's hotkey.</summary>
    public HotKeyRecorder Recorder { get; }

    /// <summary>What went wrong, as it is shown; empty when nothing did.</summary>
    internal string ProblemShown => _refused.Text.Length > 0 ? _refused.Text : _problem.Text;

    /// <summary>What each row shows; for the checks.</summary>
    internal IReadOnlyList<ListRow> RowsShown => _drawn ?? [];

    /// <summary>
    /// Has <paramref name="viewer"/> scroll to all of the form where it would scroll to
    /// the control in it that takes the keyboard, which left the name above that out of
    /// sight. A form taller than the window scrolls to the control.
    /// </summary>
    internal void KeepFormTogether(ScrollViewer viewer) => _form.BringIntoViewRequested += (_, e) =>
    {
        if (e.TargetElement != _form && _form.ActualHeight <= viewer.ViewportHeight)
        {
            e.TargetElement = _form;
            e.TargetRect = new Windows.Foundation.Rect(0, 0, _form.ActualWidth, _form.ActualHeight);
            e.AnimationDesired = false;
        }
    };

    /// <summary>Whether all of the form is in sight in <paramref name="viewer"/>; for the checks.</summary>
    internal bool IsFormInSight(ScrollViewer viewer)
    {
        var top = _form.TransformToVisual(viewer).TransformPoint(default).Y;
        return IsFormShown && top >= 0 && top + _form.ActualHeight <= viewer.ActualHeight;
    }

    /// <summary>Whether the form is shown.</summary>
    protected bool IsFormShown => _formAt >= 0;

    /// <summary>Makes the form of <paramref name="fields"/>, then the hotkey, what the core refused and the buttons.</summary>
    protected void MakeForm(params FrameworkElement[] fields)
    {
        var save = new Button { Content = "Save", MinWidth = 96, Style = (Style)Application.Current.Resources["AccentButtonStyle"] };
        save.Click += (_, _) => Save();
        var cancel = new Button { Content = "Cancel", MinWidth = 96 };
        cancel.Click += (_, _) => Cancel();
        foreach (var field in fields)
        {
            _form.Children.Add(field);
        }
        _form.Children.Add(SettingsWindow.Row("Hotkey", new StackPanel { Spacing = 4, Children = { Recorder.View, Ui.Words("Works in any app.", secondary: true, size: 12), _refused } }));
        _form.Children.Add(SettingsWindow.Row("", new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { save, cancel } }));
        // The buttons take their own Enter first.
        _form.KeyDown += (_, e) =>
        {
            // In a field of many lines, Enter begins another.
            if (!_composing && e.Key == VirtualKey.Enter && e.OriginalSource is not TextBox { AcceptsReturn: true })
            {
                e.Handled = true;
                Save();
            }
            else if (!_composing && e.Key == VirtualKey.Escape)
            {
                e.Handled = true;
                Cancel();
            }
        };
        Render();
    }

    /// <summary>A field for one part, with <paramref name="example"/> in it while it is empty, said to be one as a contrast theme draws it like typed text; the ring around it with the keyboard is Heat, as around the other controls (Ui.Place).</summary>
    protected TextBox Field(string example)
    {
        var field = new TextBox { PlaceholderText = example, IsSpellCheckEnabled = false, UseSystemFocusVisuals = true, FocusVisualMargin = new Thickness(-3) };
        field.TextCompositionStarted += (_, _) => _composing = true;
        field.TextCompositionEnded += (_, _) => _composing = false;
        return field;
    }

    /// <summary>The parts of a row's details that there are, as " · " joins them.</summary>
    protected static string Details(params string[] parts) => string.Join(" · ", parts.Where(part => part.Length > 0));

    /// <summary>Sets it from the model.</summary>
    public void Render()
    {
        var (rows, edit) = (Rows, Editing);
        // What is being typed, here or on the other list's form, is saved or cancelled first.
        var enabled = !Model.Settings.Damaged && !Model.HasForm;
        // Only for another entry, or as the core refused it: what is typed since is kept while the file is read again.
        if (edit is not null && !edit.Equals(_drawnEdit))
        {
            Fill();
        }
        _drawnEdit = edit;
        Recorder.Render();
        var formAt = edit is null ? -1 : EditingAt;
        if (_drawn is null || !rows.SequenceEqual(_drawn) || enabled != _drawnEnabled || formAt != _formAt)
        {
            var before = _formAt;
            // Drawn again as what registering its hotkey came to is told, a row keeps the keyboard.
            var had = _edits.FindIndex(button => button == _awaited || button.FocusState != FocusState.Unfocused);
            (_drawn, _drawnEnabled, _formAt) = (rows, enabled, formAt);
            DrawRows(rows, enabled);
            if (formAt >= 0)
            {
                if (formAt != before)
                {
                    GiveKeyboard(First, _form);
                }
            }
            else if ((before >= 0 ? RowAfter(before) : _keyboardTo ?? (had >= 0 ? had : null)) is int row && enabled)
            {
                // The one just saved or left, or the one after the one removed; with none there, the one before, or what adds one.
                if ((_edits.ElementAtOrDefault(row) ?? _add ?? _edits.LastOrDefault()) is { } next)
                {
                    GiveKeyboard(next, next);
                }
            }
        }
        _keyboardTo = null;
        var problem = Model.Notice is { } notice && notice.Key == _key ? SettingsModel.Sentence(notice.Text) : "";
        Say(_refused, formAt >= 0 ? problem : "");
        Say(_problem, formAt >= 0 ? "" : problem);
        if (formAt >= 0 && (problem.Length > 0 || Model.FormHotKeyWarning is not null))
        {
            // The words make the form taller: its buttons stay in sight, once it is drawn.
            _form.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => _form.StartBringIntoView(AtOnce()));
        }
    }

    private static BringIntoViewOptions AtOnce() => new() { AnimationDesired = false };

    private void DrawRows(IReadOnlyList<ListRow> rows, bool enabled)
    {
        _rows.Children.Clear();
        _edits.Clear();
        if (rows.Count == 0 && _formAt < 0)
        {
            _rows.Children.Add(Ui.Words(_empty, secondary: true, size: 12));
        }
        for (var i = 0; i < rows.Count; i++)
        {
            _rows.Children.Add(i == _formAt ? _form : Row(rows[i], i, enabled));
        }
        var adding = _formAt == rows.Count;
        if (adding)
        {
            _rows.Children.Add(_form);
        }
        if (_add is not null)
        {
            _add.Visibility = adding ? Visibility.Collapsed : Visibility.Visible;
            _add.IsEnabled = enabled;
        }
    }

    private Grid Row(ListRow shown, int at, bool isEnabled)
    {
        if (shown.IsRemoved)
        {
            return RemovedRow(shown, isEnabled);
        }
        var glyph = Glyph(shown.Glyph);
        var words = new StackPanel { Children = { OneLine(Ui.Words(shown.Name)), OneLine(Ui.Words(shown.Details, secondary: true, size: 12)) } };
        if (shown.Problem.Length > 0)
        {
            words.Children.Add(Ui.Problem(shown.Problem));
        }
        var edit = new Button { Content = "Edit", IsEnabled = isEnabled };
        AutomationProperties.SetName(edit, $"Edit {shown.Name}");
        edit.Click += (_, _) => Edit(at);
        _edits.Add(edit);
        var remove = new Button { Content = "Remove", IsEnabled = isEnabled };
        AutomationProperties.SetName(remove, $"Remove {shown.Name}");
        remove.Click += (_, _) =>
        {
            _keyboardTo = at;
            Remove(at);
        };
        return Row(glyph, words, edit, remove);
    }

    /// <summary>What is in the place of the one just removed: that it was, and Undo.</summary>
    private Grid RemovedRow(ListRow shown, bool isEnabled)
    {
        var said = $"Removed \u201C{shown.Name}\u201D";
        var undo = new Button { Content = "Undo", IsEnabled = isEnabled };
        // It is given the keyboard, so Narrator says both.
        AutomationProperties.SetName(undo, $"{said}, Undo");
        undo.Click += (_, _) => Undo();
        _edits.Add(undo);
        return Row(Glyph(shown.Glyph), OneLine(Ui.Words(said, secondary: true)), undo);
    }

    /// <summary>A row of <paramref name="parts"/>, the second as wide as there is room for.</summary>
    private static Grid Row(params FrameworkElement[] parts)
    {
        var row = new Grid { ColumnSpacing = 8 };
        for (var i = 0; i < parts.Length; i++)
        {
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = i == 1 ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
            parts[i].VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(parts[i], i);
            row.Children.Add(parts[i]);
        }
        return row;
    }

    /// <summary>The glyph before a name, which Narrator does not read.</summary>
    protected static FontIcon Glyph(string glyph)
    {
        var icon = new FontIcon { Glyph = glyph, FontSize = 16, Foreground = Ui.Brush("TextFillColorSecondaryBrush") };
        AutomationProperties.SetAccessibilityView(icon, AccessibilityView.Raw);
        return icon;
    }

    /// <summary><paramref name="words"/> on one line, cut at its end when it is too long.</summary>
    protected static TextBlock OneLine(TextBlock words)
    {
        words.TextWrapping = TextWrapping.NoWrap;
        words.TextTrimming = TextTrimming.CharacterEllipsis;
        return words;
    }

    /// <summary>Says <paramref name="problem"/> in <paramref name="where"/>, and has Narrator read it out; empty for none.</summary>
    private static void Say(TextBlock where, string problem)
    {
        where.Visibility = problem.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        if (where.Text == problem)
        {
            return;
        }
        where.Text = problem;
        if (problem.Length > 0)
        {
            FrameworkElementAutomationPeer.CreatePeerForElement(where)?.RaiseNotificationEvent(
                AutomationNotificationKind.ActionAborted, AutomationNotificationProcessing.ImportantMostRecent, problem, "Ferrolight.Settings");
        }
    }

    /// <summary>Gives <paramref name="control"/> the keyboard with all of <paramref name="view"/> in sight, once it is drawn.</summary>
    private void GiveKeyboard(Control control, FrameworkElement view)
    {
        _awaited = control;
        void Give()
        {
            if (_awaited != control)
            {
                return;
            }
            _awaited = null;
            view.UpdateLayout();
            view.StartBringIntoView(AtOnce());
            control.Focus(FocusState.Programmatic);
            // Typing replaces the name, as after Tab.
            (control as TextBox)?.SelectAll();
        }
        if (control.IsLoaded)
        {
            control.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, Give);
            return;
        }
        void Loaded(object sender, RoutedEventArgs e)
        {
            control.Loaded -= Loaded;
            Give();
        }
        control.Loaded += Loaded;
    }
}
