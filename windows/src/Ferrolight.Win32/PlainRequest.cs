using System.Net;
using System.Net.Http.Headers;

namespace Ferrolight.Win32;

/// <summary>
/// The requests Ferrolight makes (ADR 0006), the exchange rates and "Check for
/// updates", are sent the same way, as the Mac's PlainRequest sends them: a plain
/// GET with no cookies, no cache and generic headers in place of the system's, so
/// nothing names this PC or the person. For the exchange rates only the address
/// given is asked: a redirect is not followed but failed. "Check for updates"
/// follows a redirect on the same server, as GitHub redirects a renamed
/// repository. The connection is closed once it is done, rather than kept open
/// for another request.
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
        using var request = Plain(new Uri(url), accepting);
        // The body is read here, within the limit, before the response is given back.
        using var response = await client.SendAsync(request, HttpCompletionOption.ResponseContentRead);
        if (response.StatusCode != HttpStatusCode.OK)
        {
            var redirect = response.Headers.Location is Uri to ? $", a redirect to {to} that is not followed" : "";
            throw new HttpRequestException($"HTTP status {(int)response.StatusCode}{redirect}", null, response.StatusCode);
        }
        return await response.Content.ReadAsByteArrayAsync();
    }

    /// <summary>The most redirects "Check for updates" follows.</summary>
    public const int MaxRedirects = 3;

    /// <summary>
    /// Sends a plain GET to <paramref name="url"/>, asking for <paramref name="accepting"/>,
    /// and gives the status and body of whatever answered, an error included, for the
    /// core to read, as "Check for updates" needs: status 0 and no body when nothing
    /// answered within <see cref="Limit"/>. A redirect is followed only to the same
    /// scheme, server and port, as GitHub redirects a renamed repository, and at most
    /// <see cref="MaxRedirects"/> times; otherwise its own status is given back. A body
    /// larger than <see cref="MaxBodyBytes"/> is cut one byte past it, which the core
    /// refuses as unreadable.
    /// </summary>
    public static async Task<(int Status, byte[] Body)> GetAnyAsync(string url, string accepting)
    {
        using var handler = new SocketsHttpHandler { UseCookies = false, AllowAutoRedirect = false };
        using var client = new HttpClient(handler) { Timeout = Timeout.InfiniteTimeSpan };
        using var limit = new CancellationTokenSource(Limit);
        var address = new Uri(url);
        try
        {
            for (var redirects = 0; ; redirects++)
            {
                using var request = Plain(address, accepting);
                using var response = await client.SendAsync(request, HttpCompletionOption.ResponseHeadersRead, limit.Token);
                var status = (int)response.StatusCode;
                if (status is >= 300 and < 400 && redirects < MaxRedirects && response.Headers.Location is Uri location
                    && new Uri(address, location) is var next && SameServer(address, next))
                {
                    address = next;
                    continue;
                }
                return (status, await ReadUpTo(response, MaxBodyBytes + 1, limit.Token));
            }
        }
        catch (Exception exception) when (exception is HttpRequestException or OperationCanceledException or IOException)
        {
            return (0, []);
        }
    }

    /// <summary>The plain GET for <paramref name="address"/>: generic headers, nothing about the person, the connection closed after.</summary>
    private static HttpRequestMessage Plain(Uri address, string accepting)
    {
        var request = new HttpRequestMessage(HttpMethod.Get, address);
        request.Headers.UserAgent.Add(new ProductInfoHeaderValue(UserAgent, null));
        request.Headers.AcceptLanguage.Add(new StringWithQualityHeaderValue(AcceptLanguage));
        request.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue(accepting));
        request.Headers.ConnectionClose = true;
        return request;
    }

    private static bool SameServer(Uri from, Uri to) =>
        to.Scheme == from.Scheme && string.Equals(to.Host, from.Host, StringComparison.OrdinalIgnoreCase) && to.Port == from.Port;

    /// <summary>The body, at most <paramref name="most"/> bytes of it.</summary>
    private static async Task<byte[]> ReadUpTo(HttpResponseMessage response, int most, CancellationToken cancel)
    {
        await using var stream = await response.Content.ReadAsStreamAsync(cancel);
        var buffer = new byte[most];
        var read = 0;
        while (read < most)
        {
            var got = await stream.ReadAsync(buffer.AsMemory(read, most - read), cancel);
            if (got == 0)
            {
                break;
            }
            read += got;
        }
        return buffer[..read];
    }
}
