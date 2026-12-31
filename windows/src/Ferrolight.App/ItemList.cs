using Ferrolight.Boundary;
using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Ferrolight.App;

/// <summary>
/// The apps, files, folders, settings pages and Commands with a Keyword or a hotkey
/// in the settings window (ADR 0020), as on the Mac. One is added from the panel,
/// where it is found.
/// </summary>
internal sealed class ItemList : FormList
{
    private readonly FontIcon _glyph = Glyph("");
    private readonly TextBlock _name = OneLine(Ui.Words(""));
    private readonly TextBox _keyword;

    public ItemList(SettingsModel model)
        : base(model, SettingKeys.Items,
            "Find an app, a file or anything else in Ferrolight, press Ctrl+K and choose Set keyword or hotkey… Then a short word finds it at once, or keys open it from any app.")
    {
        _keyword = Field("A short word, such as ps");
        var named = new Grid { ColumnSpacing = 8, ColumnDefinitions = { new() { Width = GridLength.Auto }, new() } };
        Grid.SetColumn(_name, 1);
        named.Children.Add(_glyph);
        named.Children.Add(_name);
        MakeForm(named, SettingsWindow.Row("Keyword", _keyword));
    }

    /// <summary>What the form holds, null while it is not shown; for the checks.</summary>
    internal ItemKeys? Typed => IsFormShown ? Model.ItemEdit! with { Keyword = _keyword.Text, Hotkey = Model.FormHotKey } : null;

    private IReadOnlyList<ItemKeys> Items => Model.Settings.Items;

    private static string GlyphOf(ItemKeys item) => Glyphs.For(new Result(item.Name, item.Locator, item.Kind, Tier.None));

    protected override IReadOnlyList<ListRow> Rows => Items.Select(item => new ListRow(
        GlyphOf(item), item.Name, Details(item.Keyword, item.Hotkey), string.Join("\n",
            new[] { item.Gone ? "Not found" : null, Model.ItemHotKeyProblem(item.Hotkey) }.Where(problem => problem is not null)))).ToArray();

    protected override object? Editing => Model.ItemEdit;

    protected override int EditingAt =>
        Items.ToList().FindIndex(item => SettingsModel.IsSame(item, Model.ItemEdit!)) is var at and >= 0 ? at : Items.Count;

    protected override TextBox First => _keyword;

    protected override void Fill()
    {
        var item = Model.ItemEdit!;
        (_glyph.Glyph, _name.Text, _keyword.Text) = (GlyphOf(item), item.Name, item.Keyword);
    }

    protected override void Edit(int at) => Model.EditItem(Items[at]);

    protected override void Remove(int at) => Model.RemoveItem(Items[at]);

    protected override void Save() => Model.SaveItem(_keyword.Text);

    protected override void Cancel() => Model.CancelItem();
}
