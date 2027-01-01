using Ferrolight.Boundary;
using Ferrolight.Shell;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Ferrolight.App;

/// <summary>The Quicklinks in the settings window (ADR 0019), as on the Mac, each with its name, Keyword, address and hotkey.</summary>
internal sealed class QuicklinkList : FormList
{
    private readonly TextBox _name, _keyword, _address;

    public QuicklinkList(SettingsModel model)
        : base(model, SettingKeys.Quicklinks, "Add a site or an app's link to open it by its name or its keyword.", AddButton(model))
    {
        _name = Field("Such as Goodreads");
        _keyword = Field("Such as gr");
        _address = Field("Such as https://www.goodreads.com/search?q={query}");
        MakeForm(
            SettingsWindow.Row("Name", _name),
            SettingsWindow.Row("Keyword", _keyword),
            SettingsWindow.Row("Address", new StackPanel
            {
                Spacing = 4,
                Children = { _address, Ui.Words("{query} stands for the words you type after the keyword.", secondary: true, size: 12) },
            }));
        // Its row names what the address is in, not the field itself.
        AutomationProperties.SetName(_address, "Address");
    }

    private static Button AddButton(SettingsModel model)
    {
        var add = new Button { Content = "Add quicklink…" };
        add.Click += (_, _) => model.AddQuicklink();
        return add;
    }

    /// <summary>What the form holds, null while it is not shown; for the checks.</summary>
    internal Quicklink? Typed => IsFormShown ? new Quicklink(_name.Text, _keyword.Text, _address.Text, Model.FormHotKey) : null;

    private IReadOnlyList<Quicklink> Links => Model.Settings.Quicklinks;

    protected override IReadOnlyList<ListRow> Rows => Links.Select(link => new ListRow(
        Glyphs.For(Kind.Quicklink), link.Name, Details(link.Keyword, link.Hotkey, link.Address), Model.ItemHotKeyProblem(link.Hotkey) ?? "")).ToArray();

    protected override object? Editing => Model.QuicklinkEdit;

    protected override int EditingAt => Model.QuicklinkEdit?.SavedAddress is string address
        ? Links.ToList().FindIndex(link => link.Address == address)
        : Links.Count;

    protected override TextBox First => _name;

    protected override void Fill()
    {
        var link = Model.QuicklinkEdit!.Link;
        (_name.Text, _keyword.Text, _address.Text) = (link.Name, link.Keyword, link.Address);
    }

    protected override void Edit(int at) => Model.EditQuicklink(Links[at].Address);

    protected override void Remove(int at) => Model.RemoveQuicklink(Links[at].Address);

    protected override void Save() => Model.SaveQuicklink(new Quicklink(_name.Text, _keyword.Text, _address.Text));

    protected override void Cancel() => Model.CancelQuicklink();
}
