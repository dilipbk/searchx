using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Whether the search field's text or the model's Query wins when the panel draws
/// the model: the field raises its change a moment after the text changes, so
/// the model can be drawn while it holds typing the model has not seen (#107).
/// </summary>
public class SearchFieldTests
{
    [Fact]
    public void A_field_holding_the_query_agrees()
    {
        Assert.Equal(FieldDraw.Agrees, SearchField.Decide(field: "blue", query: "blue", agreed: "blue"));
    }

    [Fact]
    public void Typing_the_model_has_not_seen_is_kept_and_passed_on_when_only_the_results_changed()
    {
        // The index changed and the model asked the core again, for the same Query, before the field said it was typed into.
        Assert.Equal(FieldDraw.TellModel, SearchField.Decide(field: "bluetooth", query: "", agreed: ""));
        Assert.Equal(FieldDraw.TellModel, SearchField.Decide(field: "blue", query: "blu", agreed: "blu"));
    }

    [Fact]
    public void A_query_the_model_changed_itself_is_shown()
    {
        // "Show calculation history" types = for the person; showing the panel later clears the Query.
        Assert.Equal(FieldDraw.ShowQuery, SearchField.Decide(field: "", query: "=", agreed: ""));
        Assert.Equal(FieldDraw.ShowQuery, SearchField.Decide(field: "network", query: "", agreed: "network"));
    }

    [Fact]
    public void When_both_changed_the_models_query_is_shown()
    {
        Assert.Equal(FieldDraw.ShowQuery, SearchField.Decide(field: "networ", query: "=", agreed: "netwo"));
    }
}
