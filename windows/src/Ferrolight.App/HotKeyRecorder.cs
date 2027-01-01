using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Ferrolight.App;

/// <summary>
/// The button that shows a hotkey and records another: pressed, the next keys
/// pressed in its window become it, and why they cannot is said under it. Every
/// other than the one that shows Ferrolight, which there need not be, can also be
/// removed. One on a form is saved with it, and says what its keys type until then.
/// </summary>
internal sealed class HotKeyRecorder
{
    private readonly SettingsModel _model;
    private readonly string _key;
    private readonly string _name;
    private readonly Button _remove = new() { Content = "Remove" };
    private readonly TextBlock _hint = Ui.Words("Press the new keys. Esc cancels.", secondary: true, size: 12);

    /// <summary>The recorder for the hotkey whose setting is <paramref name="key"/>, or the list whose form it is on, which Narrator calls <paramref name="name"/>.</summary>
    public HotKeyRecorder(SettingsModel model, string key, string name)
    {
        _model = model;
        _key = key;
        _name = name;
        Button.Click += (_, _) =>
        {
            if (_model.RecordingHotKey == _key)
            {
                _model.CancelRecordingHotKey();
            }
            else
            {
                _model.StartRecordingHotKey(_key);
            }
        };
        _remove.Click += (_, _) =>
        {
            _model.RemoveHotKey(_key);
            // It is gone with the keys, so the keyboard goes to the button beside it.
            Button.Focus(FocusState.Programmatic);
        };
        AutomationProperties.SetName(_remove, $"Remove the {name.ToLowerInvariant()}");
        View = new StackPanel
        {
            Spacing = 4,
            Children =
            {
                new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { Button, _remove } },
                _hint,
                Notes,
            },
        };
        Render();
    }

    /// <summary>Everything the recorder shows.</summary>
    public StackPanel View { get; }

    /// <summary>The button with the keys, which keeps the keyboard while they are recorded.</summary>
    public Button Button { get; } = new() { MinWidth = 180 };

    /// <summary>What is wrong with the keys, if anything.</summary>
    public StackPanel Notes { get; } = new() { Spacing = 2 };

    /// <summary>Whether the file can be changed, so the keys can be.</summary>
    public bool IsEnabled
    {
        set => Button.IsEnabled = _remove.IsEnabled = value;
    }

    /// <summary>Sets it from the model.</summary>
    public void Render()
    {
        var keys = _model.HotKeyOf(_key);
        var isOnForm = _key is SettingKeys.Quicklinks or SettingKeys.Snippets or SettingKeys.Items;
        var recording = _model.RecordingHotKey == _key;
        var text = recording ? "Type the new hotkey…" : keys.Length > 0 ? keys : "Choose keys…";
        Button.Content = text;
        AutomationProperties.SetName(Button, $"{_name}, {text}");
        _hint.Visibility = recording ? Visibility.Visible : Visibility.Collapsed;
        _remove.Visibility = _key != SettingKeys.Hotkey && keys.Length > 0 && !recording ? Visibility.Visible : Visibility.Collapsed;
        Notes.Children.Clear();
        if (isOnForm)
        {
            // What the core refuses is said once for the whole form.
            if (!recording && _model.FormHotKeyWarning is string warning)
            {
                Notes.Children.Add(Ui.Caution(warning));
            }
        }
        else if (_model.Notice is SettingsNotice notice && notice.Key == _key)
        {
            Notes.Children.Add(Ui.Problem(SettingsModel.Sentence(notice.Text)));
        }
        else if (!recording && (_key switch
            {
                SettingKeys.ClipboardHotkey => _model.ClipboardHotKeyProblem,
                SettingKeys.WindowsHotkey => _model.WindowsHotKeyProblem,
                _ => _model.HotKeyProblem,
            }) is string problem)
        {
            Notes.Children.Add(Ui.Problem(problem));
        }
    }
}
