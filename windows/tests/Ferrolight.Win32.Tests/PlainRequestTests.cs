using System.Net;
using System.Net.Sockets;
using System.Text;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The requests Ferrolight makes (ADR 0006), sent as the Mac's PlainRequest
/// sends them: a plain GET with generic headers and nothing about the person,
/// to the one address given, answered with a small body. Asked of a server of
/// the test's own on this computer.
/// </summary>
public class PlainRequestTests
{
    private const string Ok = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}";

    [Fact]
    public async Task It_sends_a_plain_GET_with_generic_headers_and_nothing_else_about_the_person()
    {
        using var server = new Server(Ok);

        var body = await PlainRequest.GetAsync(server.Url, "application/json");

        Assert.Equal("{}", Encoding.UTF8.GetString(body));
        var request = Assert.Single(server.Requests);
        Assert.StartsWith("GET /rates HTTP/1.1\r\n", request);
        var headers = Headers(request);
        Assert.Equal("Ferrolight", headers["user-agent"]);
        Assert.Equal("en", headers["accept-language"]);
        Assert.Equal("application/json", headers["accept"]);
        Assert.Equal("close", headers["connection"]);
        Assert.Equal(
            ["accept", "accept-language", "connection", "host", "user-agent"],
            headers.Keys.Order());
    }

    [Fact]
    public async Task A_redirect_is_not_followed_but_failed_so_only_the_address_given_is_asked()
    {
        using var server = new Server("HTTP/1.1 302 Found\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n");

        var failure = await Assert.ThrowsAsync<HttpRequestException>(() => PlainRequest.GetAsync(server.Url, "application/json"));

        Assert.Contains("302", failure.Message);
        Assert.Single(server.Requests);
    }

    [Fact]
    public async Task An_answer_other_than_200_is_a_failure()
    {
        using var server = new Server("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 4\r\n\r\nbusy");

        var failure = await Assert.ThrowsAsync<HttpRequestException>(() => PlainRequest.GetAsync(server.Url, "application/json"));

        Assert.Contains("503", failure.Message);
    }

    [Fact]
    public async Task A_body_larger_than_the_limit_is_given_up()
    {
        var size = PlainRequest.MaxBodyBytes + 1;
        using var server = new Server($"HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n" + new string('x', size));

        await Assert.ThrowsAsync<HttpRequestException>(() => PlainRequest.GetAsync(server.Url, "application/json"));
    }

    [Fact]
    public async Task A_body_at_the_limit_is_taken()
    {
        var size = PlainRequest.MaxBodyBytes;
        using var server = new Server($"HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n" + new string('x', size));

        Assert.Equal(size, (await PlainRequest.GetAsync(server.Url, "application/json")).Length);
    }

    // "Check for updates" (ADR 0006): any answer is given back, for the core to read; a redirect is followed only on the same server, as GitHub redirects a renamed repository.

    [Fact]
    public async Task Any_answer_is_given_back_with_its_status_and_body_and_the_same_plain_headers()
    {
        using var server = new Server(_ => "HTTP/1.1 404 Not Found\r\nContent-Length: 13\r\n\r\n{\"message\":1}");

        var (status, body) = await PlainRequest.GetAnyAsync(server.Url, "application/vnd.github+json");

        Assert.Equal(404, status);
        Assert.Equal("{\"message\":1}", Encoding.UTF8.GetString(body));
        var headers = Headers(Assert.Single(server.Requests));
        Assert.Equal("application/vnd.github+json", headers["accept"]);
        Assert.Equal("Ferrolight", headers["user-agent"]);
        Assert.Equal(["accept", "accept-language", "connection", "host", "user-agent"], headers.Keys.Order());
    }

    [Fact]
    public async Task A_redirect_on_the_same_server_is_followed()
    {
        using var server = new Server(path => path == "/rates"
            ? "HTTP/1.1 301 Moved Permanently\r\nLocation: /renamed\r\nContent-Length: 0\r\n\r\n"
            : Ok);

        var (status, body) = await PlainRequest.GetAnyAsync(server.Url, "application/json");

        Assert.Equal(200, status);
        Assert.Equal("{}", Encoding.UTF8.GetString(body));
        Assert.Equal(["/rates", "/renamed"], server.Requests.Select(Path));
    }

    [Fact]
    public async Task A_redirect_to_another_server_is_not_followed_and_its_status_is_given_back()
    {
        using var server = new Server(_ => "HTTP/1.1 302 Found\r\nLocation: http://example.com/elsewhere\r\nContent-Length: 0\r\n\r\n");

        var (status, _) = await PlainRequest.GetAnyAsync(server.Url, "application/json");

        Assert.Equal(302, status);
        Assert.Single(server.Requests);
    }

    [Fact]
    public async Task At_most_three_redirects_are_followed()
    {
        using var server = new Server(path => $"HTTP/1.1 302 Found\r\nLocation: {path}x\r\nContent-Length: 0\r\n\r\n");

        var (status, _) = await PlainRequest.GetAnyAsync(server.Url, "application/json");

        Assert.Equal(302, status);
        Assert.Equal(4, server.Requests.Count);
    }

    [Fact]
    public async Task Nothing_answering_is_status_0()
    {
        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        var port = ((IPEndPoint)listener.LocalEndpoint).Port;
        listener.Stop();

        var (status, body) = await PlainRequest.GetAnyAsync($"http://127.0.0.1:{port}/latest", "application/json");

        Assert.Equal(0, status);
        Assert.Empty(body);
    }

    [Fact]
    public async Task A_body_larger_than_the_limit_is_cut_just_past_it_so_the_core_finds_it_unreadable()
    {
        var size = PlainRequest.MaxBodyBytes + 100;
        using var server = new Server(_ => $"HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n" + new string('x', size));

        var (status, body) = await PlainRequest.GetAnyAsync(server.Url, "application/json");

        Assert.Equal(200, status);
        Assert.Equal(PlainRequest.MaxBodyBytes + 1, body.Length);
    }

    private static string Path(string request) => request.Split(' ')[1];

    private static Dictionary<string, string> Headers(string request) =>
        request.Split("\r\n").Skip(1).TakeWhile(line => line.Length > 0)
            .Select(line => line.Split(':', 2))
            .ToDictionary(parts => parts[0].Trim().ToLowerInvariant(), parts => parts[1].Trim());

    /// <summary>A server on this computer that answers each request with what <c>answer</c> gives for its path, and keeps what it was asked.</summary>
    private sealed class Server : IDisposable
    {
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly List<string> _requests = [];

        /// <summary>A server answering every request with <paramref name="response"/>.</summary>
        public Server(string response)
            : this(_ => response)
        {
        }

        public Server(Func<string, string> answer)
        {
            _listener.Start();
            _ = AnswerAsync(answer);
        }

        public string Url => $"http://127.0.0.1:{((IPEndPoint)_listener.LocalEndpoint).Port}/rates";

        public IReadOnlyList<string> Requests
        {
            get
            {
                lock (_requests)
                {
                    return [.. _requests];
                }
            }
        }

        private async Task AnswerAsync(Func<string, string> answer)
        {
            try
            {
                while (true)
                {
                    using var client = await _listener.AcceptTcpClientAsync();
                    var stream = client.GetStream();
                    var request = new StringBuilder();
                    var buffer = new byte[4096];
                    while (!request.ToString().Contains("\r\n\r\n", StringComparison.Ordinal))
                    {
                        var read = await stream.ReadAsync(buffer);
                        if (read == 0)
                        {
                            break;
                        }
                        request.Append(Encoding.ASCII.GetString(buffer, 0, read));
                    }
                    var asked = request.ToString();
                    lock (_requests)
                    {
                        _requests.Add(asked);
                    }
                    var path = asked.Split(' ') is [_, var target, ..] ? target : "/";
                    // It closes the connection after each answer, so it says so, as a server must: unsaid, the client can
                    // send its next request, as after a redirect, on the connection just closed, and fail.
                    var response = answer(path).Replace("\r\n\r\n", "\r\nConnection: close\r\n\r\n", StringComparison.Ordinal);
                    await stream.WriteAsync(Encoding.ASCII.GetBytes(response));
                }
            }
            catch (Exception exception) when (exception is ObjectDisposedException or SocketException or IOException)
            {
                // Stopped, or the client gave up partway, as it does past the limit.
            }
        }

        public void Dispose() => _listener.Stop();
    }
}
