using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>When the exchange rates are downloaded: only when the core says they are due, one download at a time, as on the Mac.</summary>
public class ExchangeRateRefresherTests
{
    private Func<bool> _due = () => true;
    private int _fetches;
    private readonly List<byte[]> _accepted = [];
    private readonly List<string> _logged = [];
    private bool _accepts = true;
    private Func<Task<byte[]>> _fetch = () => Task.FromResult<byte[]>([1, 2, 3]);

    private ExchangeRateRefresher Refresher() => new(
        () => _due(),
        () => { _fetches++; return _fetch(); },
        body => { _accepted.Add(body); return _accepts; },
        _logged.Add);

    [Fact]
    public async Task Rates_that_are_due_are_downloaded_and_handed_to_the_core()
    {
        var download = Refresher().Check();

        Assert.NotNull(download);
        await download;
        Assert.Equal(1, _fetches);
        Assert.Equal([1, 2, 3], Assert.Single(_accepted));
        Assert.Empty(_logged);
    }

    [Fact]
    public void Nothing_is_requested_while_the_rates_are_not_due()
    {
        _due = () => false;

        Assert.Null(Refresher().Check());

        Assert.Equal(0, _fetches);
    }

    [Fact]
    public async Task One_download_at_a_time()
    {
        var response = new TaskCompletionSource<byte[]>();
        _fetch = () => response.Task;
        var refresher = Refresher();

        var first = refresher.Check();
        Assert.Null(refresher.Check());
        response.SetResult([7]);
        await first!;

        Assert.Equal(1, _fetches);
        Assert.NotNull(refresher.Check());
    }

    [Fact]
    public async Task A_failed_download_is_logged_and_tried_again_at_the_next_check()
    {
        _fetch = () => Task.FromException<byte[]>(new HttpRequestException("HTTP status 503"));
        var refresher = Refresher();

        await refresher.Check()!;

        Assert.Empty(_accepted);
        Assert.Contains(_logged, line => line.Contains("503"));
        await refresher.Check()!;
        Assert.Equal(2, _fetches);
    }

    [Fact]
    public async Task A_download_that_throws_is_logged_and_does_not_stop_the_next()
    {
        _fetch = () => throw new HttpRequestException("offline");
        var refresher = Refresher();

        await refresher.Check()!;

        Assert.Contains(_logged, line => line.Contains("offline"));
        Assert.NotNull(refresher.Check());
    }

    [Fact]
    public async Task A_core_that_cannot_be_asked_is_logged_and_does_not_stop_the_next_check()
    {
        var asked = 0;
        // As when Ferrolight is quitting and the core is gone when the timer fires.
        _due = () => ++asked == 1 ? throw new ObjectDisposedException("Core") : true;
        var refresher = Refresher();

        Assert.Null(refresher.Check());
        Assert.Contains(_logged, line => line.Contains("Core"));

        var download = refresher.Check();
        Assert.NotNull(download);
        await download;
        Assert.Single(_accepted);
    }

    [Fact]
    public async Task Rates_the_core_refuses_are_logged()
    {
        _accepts = false;

        await Refresher().Check()!;

        Assert.Single(_logged);
    }

    [Fact]
    public void The_core_is_asked_about_once_an_hour()
    {
        Assert.Equal(TimeSpan.FromHours(1), ExchangeRateRefresher.CheckEvery);
    }
}
