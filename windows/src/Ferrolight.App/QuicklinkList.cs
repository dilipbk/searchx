using Ferrolight.Boundary;
using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Windows.System;

namespace Ferrolight.App;

/// <summary>
/// The Quicklinks in the settings window (ADR 0019), as on the Mac: a row for
/// each, with Edit and Remove, and the fields of the one being added or changed
/// in its row's place. Enter saves it and Esc cancels; what the core refuses is
/// said under the fields, which keep what was typed. The rows are made again only
/// when the list changes, so typing keeps the keyboard.
/// </summary>
internal sealed class QuicklinkList
{
    private readonly SettingsModel _model;
    private readonly StackPanel _rows = new() { Spacing = 10 };
    private readonly Button _add = new() { Content = "Add quicklink…" };
    private readonly StackPanel _form;
    private readonly TextBlock _refused = Ui.Problem(""), _problem = Ui.Problem("");
    private readonly TextBox _name, _keyword, _address;
    /// <summary>The Edit button of each row, in order.</summary>
    private readonly List<Button> _edits = [];
    /// <summary>Whether an input method is composing text, whose Enter and Esc are its own.</summary>
    private bool _composing;

    // What was drawn last: the Quicklinks, whether they could be changed, the one in the fields, and where in the list they are, -1 for nowhere.
    private IReadOnlyList<Quicklink>? _drawn;
    private bool _drawnDamaged;
    private QuicklinkEdit? _drawnEdit;
    private int _formAt = -1;

    /// <summary>The row that has the keyboard once the list is drawn without the one just removed.</summary>
    private int? _keyboardTo;

    public QuicklinkList(SettingsModel model)
    {
        _model = model;
        _name = Field("Goodreads");
        _keyword = Field("gr");
        _address = Field("https://www.goodreads.com/search?q={query}");
        var save = new Button { Content = "Save", MinWidth = 96, Style = (Style)Application.Current.Resources["AccentButtonStyle"] };
        save.Click += (_, _) => Save();
        var cancel = new Button { Content = "Cancel", MinWidth = 96 };
        cancel.Click += (_, _) => _model.CancelQuicklink();
        _form = new StackPanel
        {
            Spacing = 10,
            Children =
            {
                SettingsWindow.Row("Name", _name),
                SettingsWindow.Row("Keyword", _keyword),
                SettingsWindow.Row("Address", new StackPanel
                {
                    Spacing = 4,
                    Children = { _address, Ui.Words("{query} stands for the words you type after the keyword.", secondary: true, size: 12), _refused },
                }),
                SettingsWindow.Row("", new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { save, cancel } }),
            },
        };
        // Its row names what the address is in, not the field itself.
        AutomationProperties.SetName(_address, "Address");
        // The buttons take their own Enter first.
        _form.KeyDown += (_, e) =>
        {
            if (!_composing && e.Key == VirtualKey.Enter)
            {
                e.Handled = true;
                Save();
            }
            else if (!_composing && e.Key == VirtualKey.Escape)
            {
                e.Handled = true;
                _model.CancelQuicklink();
            }
        };
        _add.Click += (_, _) => _model.AddQuicklink();
        View = new StackPanel { Spacing = 10, Children = { _rows, _add, _problem } };
        Render();
    }

    /// <summary>Everything the list shows.</summary>
    public StackPanel View { get; }

    /// <summary>What went wrong, as it is shown; empty when nothing did.</summary>
    internal string ProblemShown => _refused.Text.Length > 0 ? _refused.Text : _problem.Text;

    /// <summary>What the fields hold, null while they are not shown; for the checks.</summary>
    internal Quicklink? Typed => _formAt < 0 ? null : new Quicklink(_name.Text, _keyword.Text, _address.Text);

    /// <summary>Sets it from the model.</summary>
    public void Render()
    {
        var (links, damaged, edit) = (_model.Settings.Quicklinks, _model.Settings.Damaged, _model.QuicklinkEdit);
        // Only for another Quicklink, or as the core refused it: what is typed since is kept while the file is read again.
        if (edit is not null && edit != _drawnEdit)
        {
            (_name.Text, _keyword.Text, _address.Text) = (edit.Link.Name, edit.Link.Keyword, edit.Link.Address);
        }
        _drawnEdit = edit;
        var formAt = edit is null ? -1
            : edit.SavedAddress is string address ? links.ToList().FindIndex(link => link.Address == address)
            : links.Count;
        if (_drawn is null || !links.SequenceEqual(_drawn) || damaged != _drawnDamaged || formAt != _formAt)
        {
            var before = _formAt;
            (_drawn, _drawnDamaged, _formAt) = (links, damaged, formAt);
            DrawRows(links, damaged);
            if (formAt >= 0)
            {
                if (formAt != before)
                {
                    GiveKeyboard(_name, _form);
                }
            }
            else if ((before >= 0 ? before : _keyboardTo) is int row)
            {
                // The one just saved or left, or the one after the one removed; with none there, what adds one.
                var next = _edits.ElementAtOrDefault(row) ?? _add;
                GiveKeyboard(next, next);
            }
        }
        _keyboardTo = null;
        var problem = _model.Notice is { Key: SettingKeys.Quicklinks } notice ? SettingsModel.Sentence(notice.Text) : "";
        Say(_refused, formAt >= 0 ? problem : "");
        Say(_problem, formAt >= 0 ? "" : problem);
        if (formAt >= 0 && problem.Length > 0)
        {
            // The reason makes the fields taller: their buttons stay in sight, once it is drawn.
            _form.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () => _form.StartBringIntoView(AtOnce()));
        }
    }

    private static BringIntoViewOptions AtOnce() => new() { AnimationDesired = false };

    private void DrawRows(IReadOnlyList<Quicklink> links, bool damaged)
    {
        _rows.Children.Clear();
        _edits.Clear();
        if (links.Count == 0)
        {
            _rows.Children.Add(Ui.Words("Add a site or an app's link to open it by its name or its keyword.", secondary: true, size: 12));
        }
        for (var i = 0; i < links.Count; i++)
        {
            // What is being typed is saved or cancelled first.
            _rows.Children.Add(i == _formAt ? _form : Row(links[i], i, isEnabled: !damaged && _formAt < 0));
        }
        var adding = _formAt == links.Count;
        if (adding)
        {
            _rows.Children.Add(_form);
        }
        _add.Visibility = adding ? Visibility.Collapsed : Visibility.Visible;
        _add.IsEnabled = !damaged && _formAt < 0;
    }

    private Grid Row(Quicklink link, int at, bool isEnabled)
    {
        var glyph = new FontIcon { Glyph = Glyphs.For(Kind.Quicklink), FontSize = 16, Foreground = Ui.Brush("TextFillColorSecondaryBrush") };
        AutomationProperties.SetAccessibilityView(glyph, AccessibilityView.Raw);
        var name = Ui.Words(link.Name);
        var opens = Ui.Words(string.Join(" · ", new[] { link.Keyword, link.Address }.Where(part => part.Length > 0)), secondary: true, size: 12);
        foreach (var line in new[] { name, opens })
        {
            line.TextWrapping = TextWrapping.NoWrap;
            line.TextTrimming = TextTrimming.CharacterEllipsis;
        }
        var edit = new Button { Content = "Edit", IsEnabled = isEnabled };
        AutomationProperties.SetName(edit, $"Edit {link.Name}");
        edit.Click += (_, _) => _model.EditQuicklink(link.Address);
        _edits.Add(edit);
        var remove = new Button { Content = "Remove", IsEnabled = isEnabled };
        AutomationProperties.SetName(remove, $"Remove {link.Name}");
        remove.Click += (_, _) =>
        {
            _keyboardTo = at;
            _model.RemoveQuicklink(link.Address);
        };
        var row = new Grid { ColumnSpacing = 8 };
        var parts = new FrameworkElement[] { glyph, new StackPanel { Children = { name, opens } }, edit, remove };
        for (var i = 0; i < parts.Length; i++)
        {
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = i == 1 ? new GridLength(1, GridUnitType.Star) : GridLength.Auto });
            parts[i].VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(parts[i], i);
            row.Children.Add(parts[i]);
        }
        return row;
    }

    /// <summary>A field for one part, with <paramref name="example"/> in it while it is empty, said to be one as a contrast theme draws it like typed text; the ring around it with the keyboard is Heat, as around the other controls (Ui.Place).</summary>
    private TextBox Field(string example)
    {
        var field = new TextBox { PlaceholderText = $"Such as {example}", IsSpellCheckEnabled = false, UseSystemFocusVisuals = true, FocusVisualMargin = new Thickness(-3) };
        field.TextCompositionStarted += (_, _) => _composing = true;
        field.TextCompositionEnded += (_, _) => _composing = false;
        return field;
    }

    private void Save() => _model.SaveQuicklink(new Quicklink(_name.Text, _keyword.Text, _address.Text));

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
                AutomationNotificationKind.ActionAborted, AutomationNotificationProcessing.ImportantMostRecent, problem, "Ferrolight.Quicklink");
        }
    }

    /// <summary>Gives <paramref name="control"/> the keyboard with all of <paramref name="view"/> in sight, once it is drawn.</summary>
    private static void GiveKeyboard(Control control, FrameworkElement view)
    {
        void Give()
        {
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
