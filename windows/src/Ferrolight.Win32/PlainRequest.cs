using System.Net;
using System.Net.Http.Headers;

namespace Ferrolight.Win32;

/// <summary>
/// The requests Ferrolight makes (ADR 0006), the exchange rates and, later,
/// "Check for updates", are sent the same way, as the Mac's PlainRequest sends
/// them: a plain GET with no cookies, no cache and generic headers in place of
/// the system's, so nothing names this PC or the person. Only the address given
/// is asked: a redirect is not followed but failed. The connection is closed
/// once it is done, rather than kept open for another request.
/// </summary>
public static class PlainRequest
{
    /// <summary>The User-Agent sent, the Mac's: the app's name, and no version of it or of Windows.</summary>
    public const string UserAgent = "Ferrolight";

    /// <summary>The language asked for, the Mac's, in place of the person's own languages.</summary>
    public const string AcceptLanguage = "en";

    /// <summary>The largest body taken, 1 MB; the exchange rates are a few kilobytes.</summary>
    public const int MaxBodyBytes = 1024 * 1024;

    /// <summary>How long a request may take before it is given up.</summary>
    public static readonly TimeSpan Limit = TimeSpan.FromSeconds(30);

    /// <summary>
    /// Sends a plain GET to <paramref name="url"/>, asking for
    /// <paramref name="accepting"/>, and gives the body of a 200 response.
    /// </summary>
    /// <exception cref="HttpRequestException">
    /// Nothing answered; or the answer was not 200, a redirect included; or its
    /// body was larger than <see cref="MaxBodyBytes"/>.
    /// </exception>
    /// <exception cref="TaskCanceledException">No answer came within <see cref="Limit"/>.</exception>
    public static async Task<byte[]> GetAsync(string url, string accepting)
    {
        using var handler = new SocketsHttpHandler { UseCookies = false, AllowAutoRedirect = false };
        using var client = new HttpClient(handler) { Timeout = Limit, MaxResponseContentBufferSize = MaxBodyBytes };
        using var request = new HttpRequestMessage(HttpMethod.Get, url);
        request.Headers.UserAgent.Add(new ProductInfoHeaderValue(UserAgent, null));
        request.Headers.AcceptLanguage.Add(new StringWithQualityHeaderValue(AcceptLanguage));
        request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue(accepting));
        request.Headers.ConnectionClose = true;
        // The body is read here, within the limit, before the response is given back.
        using var response = await client.SendAsync(request, HttpCompletionOption.ResponseContentRead);
        if (response.StatusCode != HttpStatusCode.OK)
        {
            var redirect = response.Headers.Location is Uri to ? $", a redirect to {to} that is not followed" : "";
            throw new HttpRequestException($"HTTP status {(int)response.StatusCode}{redirect}", null, response.StatusCode);
        }
        return await response.Content.ReadAsByteArrayAsync();
    }
}
