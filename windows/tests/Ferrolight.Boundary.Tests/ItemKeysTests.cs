using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>The Keywords and hotkeys of Items through the wrapper (ADR 0020): changed in the settings file, shown on a row, and pressed.</summary>
public sealed class ItemKeysTests : IDisposable
{
    private static readonly ItemKeys Paint = new(Kind.App, "Größe Paint", @"C:\Größe\paint.exe", "gp", "Alt+Shift+P");
    private readonly TempFolder _data = new("item-keys");
    private readonly Core _core = new();

    public ItemKeysTests()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        List([new Item(Paint.Name, Paint.Locator), new Item("Notes", @"C:\notes.exe")]);
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    private void List(IReadOnlyList<Item> apps) => Assert.True(_core.ReplaceItems(Kind.App, apps));

    [Fact]
    public void A_keyword_finds_its_item_first_and_is_on_its_row()
    {
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeItem(Paint));

        var row = _core.Search("GP", 10)[0];

        Assert.Equal(new Result(Paint.Name, Paint.Locator, Kind.App, Tier.ExactName, Keyword: "gp"), row);
        Assert.Equal("", _core.Search("notes", 10)[0].Keyword);
    }

    [Fact]
    public void They_are_added_changed_refused_with_the_reason_and_removed()
    {
        Assert.Empty(_core.ItemsWithKeys());
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeItem(Paint));
        Assert.Equal([Paint], _core.ItemsWithKeys());

        Assert.Equal(SetSettingOutcome.Invalid, _core.ChangeItem(new ItemKeys(Kind.App, "Notes", @"C:\notes.exe", "gp", "")));
        Assert.Contains(Paint.Name, _core.SettingsRefusal);

        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeItem(Paint with { Keyword = "" }));
        Assert.Equal([Paint with { Keyword = "" }], _core.ItemsWithKeys());
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeItem(Paint with { Keyword = "", Hotkey = "" }));
        Assert.Empty(_core.ItemsWithKeys());
    }

    [Fact]
    public void Its_hotkey_gives_the_result_to_choose_or_says_it_is_gone()
    {
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeItem(Paint));

        var row = _core.Pressed("Alt+Shift+P");
        Assert.Equal(Paint.Locator, row?.Locator);
        Assert.True(_core.RecordPick("", row!));
        Assert.Null(_core.Pressed("Alt+Shift+O"));

        List([new Item("Notes", @"C:\notes.exe")]);
        var gone = _core.Pressed("Alt+Shift+P");
        Assert.Equal(("Größe Paint was not found", false), (gone?.Name, gone?.IsChoosable));
        Assert.Equal([Paint with { Gone = true }], _core.ItemsWithKeys());
    }

    [Fact]
    public void A_quicklinks_hotkey_gives_what_to_put_in_the_field()
    {
        var google = _core.Quicklinks()[0] with { Hotkey = "Alt+G" };
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeQuicklink(google.Address, google));

        Assert.Equal(google, _core.Quicklinks()[0]);
        Assert.Equal("g ", _core.Pressed("Alt+G")?.Fill);
    }

    [Fact]
    public void Without_a_data_folder_there_are_none_to_change()
    {
        using var core = new Core();

        Assert.Empty(core.ItemsWithKeys());
        Assert.Null(core.Pressed("Alt+Shift+P"));
        Assert.Equal(SetSettingOutcome.Failed, core.ChangeItem(Paint));
    }
}
