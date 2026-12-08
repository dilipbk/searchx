using System.Globalization;
using System.Text;

namespace Ferrolight.Tests;

/// <summary>
/// A response body as the exchange-rate provider sends it, for the core to accept:
/// one entry per quote currency, each against the euro, dated some days before today.
/// Shared by the tests and the screenshots, so the provider's wire format is written once.
/// </summary>
internal static class SampleExchangeRates
{
    public static byte[] Body(params (string Quote, double Rate, int DaysOld)[] rates)
    {
        var today = DateTime.UtcNow.Date;
        var entries = rates.Select(r =>
            $"{{\"date\":\"{today.AddDays(-r.DaysOld):yyyy-MM-dd}\",\"base\":\"EUR\",\"quote\":\"{r.Quote}\",\"rate\":{r.Rate.ToString(CultureInfo.InvariantCulture)}}}");
        return Encoding.UTF8.GetBytes($"[{string.Join(",", entries)}]");
    }
}
