using System.Text;
using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// Instant Answers through the wrapper: the answer a Query has, what it copies,
/// the calculations recalled by <c>=</c>, the exchange rates and the region.
/// </summary>
public sealed class AnswerTests : IDisposable
{
    private readonly TempFolder _data = new("answers");

    public void Dispose() => _data.Dispose();

    /// <summary>A response from the exchange-rate source, as Frankfurter writes one: each rate against the euro, with its own date.</summary>
    private static byte[] Rates(params (string Quote, double Rate, int DaysOld)[] rates) => SampleExchangeRates.Body(rates);

    [Fact]
    public void A_calculation_is_answered_first_with_the_text_to_copy()
    {
        using var core = new Core();

        var answer = core.Search("120 + 15%", 10)[0];

        Assert.Equal(Kind.Answer, answer.Kind);
        Assert.Equal(Tier.None, answer.Tier);
        Assert.Equal("138", answer.Name);
        Assert.Equal("138", answer.Copied);
        Assert.Equal("120 + 15%", answer.Locator);
        Assert.Equal("", answer.Lead);
        Assert.True(answer.IsChoosable);
        Assert.True(answer.MayShowInField);
    }

    [Fact]
    public void An_item_has_nothing_to_copy_and_is_a_row_that_can_be_chosen()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, [new("Calculator", @"C:\Windows\System32\calc.exe")]));

        var app = core.Search("calc", 10)[0];

        Assert.Equal("", app.Copied);
        Assert.True(app.IsChoosable);
        Assert.False(app.MayShowInField);
    }

    [Fact]
    public void The_query_made_of_an_equals_sign_says_how_the_history_fills_up_while_it_is_empty()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));

        var notice = Assert.Single(core.Search("=", 10));

        Assert.Equal(Kind.Answer, notice.Kind);
        Assert.Equal("No calculations yet", notice.Name);
        Assert.Equal("", notice.Copied);
        Assert.NotEmpty(notice.Note);
        Assert.False(notice.IsChoosable);
        Assert.False(notice.MayShowInField);
    }

    [Fact]
    public void A_copied_calculation_is_recalled_by_the_equals_sign_newest_first_until_cleared()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));

        Assert.True(core.RecordCalculation("1 + 1", "2"));
        Assert.True(core.RecordCalculation("120 + 15%", "138"));

        var recalled = core.Search("=", 10);
        Assert.Equal(["138", "2"], recalled.Select(r => r.Name));
        Assert.Equal("120 + 15% =", recalled[0].Lead);
        Assert.Equal("138", recalled[0].Copied);
        Assert.Equal("120 + 15%", recalled[0].Locator);
        Assert.True(recalled[0].IsChoosable);
        Assert.False(recalled[0].MayShowInField);

        Assert.True(core.ClearCalculations());
        Assert.Equal("No calculations yet", Assert.Single(core.Search("=", 10)).Name);
    }

    [Fact]
    public void Without_a_data_folder_no_calculation_is_kept()
    {
        using var core = new Core();

        Assert.False(core.RecordCalculation("1 + 1", "2"));
    }

    [Fact]
    public void The_exchange_rates_come_from_one_https_address()
    {
        Assert.StartsWith("https://", Core.ExchangeRatesUrl);
        Assert.True(Uri.IsWellFormedUriString(Core.ExchangeRatesUrl, UriKind.Absolute));
    }

    [Fact]
    public void Exchange_rates_are_due_once_there_is_a_data_folder_and_not_again_once_accepted()
    {
        using var core = new Core();
        Assert.False(core.ExchangeRatesDue());
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.True(core.ExchangeRatesDue());
        Assert.False(core.AcceptExchangeRates(Encoding.UTF8.GetBytes("<html>not rates</html>")));
        Assert.True(core.ExchangeRatesDue());

        Assert.True(core.AcceptExchangeRates(Rates(("USD", 1.0885, 0), ("GBP", 0.8412, 0))));

        Assert.False(core.ExchangeRatesDue());
        var converted = core.Search("100 usd in eur", 10)[0];
        Assert.Equal(Kind.Answer, converted.Kind);
        Assert.EndsWith("EUR", converted.Name);
        Assert.True(converted.MayShowInField);
    }

    [Fact]
    public void An_answer_converting_at_an_exchange_rate_a_week_older_than_the_others_is_a_row()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.True(core.AcceptExchangeRates(Rates(("USD", 1.0885, 0), ("NPR", 160.0, 8))));

        var old = core.Search("100 usd to npr", 10)[0];

        Assert.Equal(Kind.Answer, old.Kind);
        Assert.True(old.IsChoosable);
        Assert.False(old.MayShowInField);
    }

    [Fact]
    public void The_region_chooses_which_rupee_rs_means()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.True(core.AcceptExchangeRates(Rates(("USD", 1.0885, 0), ("INR", 100.8, 0), ("NPR", 161.64, 0))));
        var indian = core.Search("100 rs to usd", 10)[0].Name;

        Assert.True(core.SetRegion("NP"));
        Assert.NotEqual(indian, core.Search("100 rs to usd", 10)[0].Name);

        Assert.False(core.SetRegion("419"));
        Assert.True(core.SetRegion(""));
        Assert.Equal(indian, core.Search("100 rs to usd", 10)[0].Name);
    }
}
