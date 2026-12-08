using System.Net;
using System.Net.Http.Headers;

namespace Ferrolight.App;

/// <summary>The download of the exchange rates: a plain GET, as the Mac's PlainRequest sends.</summary>
internal static class ExchangeRates
{
    /// <summary>How long the download may take before it is given up, to be tried again an hour later.</summary>
    private static readonly TimeSpan Limit = TimeSpan.FromSeconds(30);

    /// <summary>
    /// Sends a plain GET to <paramref name="url"/>, with no cookies, no
    /// identifiers and nothing about the person, and gives the body of a 200
    /// response. The connection is closed once it is done, rather than kept open
    /// for another request.
    /// </summary>
    /// <exception cref="HttpRequestException">Nothing answered, or not with 200.</exception>
    public static async Task<byte[]?> DownloadAsync(string url)
    {
        using var handler = new SocketsHttpHandler { UseCookies = false };
        using var client = new HttpClient(handler) { Timeout = Limit };
        using var request = new HttpRequestMessage(HttpMethod.Get, url);
        request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("application/json"));
        request.Headers.ConnectionClose = true;
        using var response = await client.SendAsync(request);
        if (response.StatusCode != HttpStatusCode.OK)
        {
            throw new HttpRequestException($"HTTP status {(int)response.StatusCode}");
        }
        return await response.Content.ReadAsByteArrayAsync();
    }
}
