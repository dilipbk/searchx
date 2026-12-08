namespace Ferrolight.Shell;

/// <summary>
/// Downloads the exchange rates when the core says they are due: the one
/// network request Ferrolight makes on its own (ADR 0006), as the Mac's
/// ExchangeRateRefresher. The core decides when a download is due, which is
/// never while the setting is off, and reads what comes back (ADR 0004); this
/// only asks it, at launch and about once an hour, and has the download done.
/// A failure, whether in asking the core, downloading or handing over the
/// rates, is only logged; the next check tries again if the rates are still due.
/// </summary>
/// <param name="due">Asks the core whether the rates are due.</param>
/// <param name="fetch">Downloads the rates, giving the body of a successful response; throws if there is none.</param>
/// <param name="accept">Hands the body to the core; false if it refused it.</param>
/// <param name="log">Writes a line to the log.</param>
public sealed class ExchangeRateRefresher(Func<bool> due, Func<Task<byte[]>> fetch, Func<byte[], bool> accept, Action<string> log)
{
    /// <summary>How often the core is asked whether a download is due.</summary>
    public static readonly TimeSpan CheckEvery = TimeSpan.FromHours(1);

    private int _downloading;

    /// <summary>
    /// Starts downloading the rates, on another thread, if none is under way and
    /// the core says they are due; returns the download, or null when none started.
    /// May be called from any thread, and never throws, so a timer may call it.
    /// </summary>
    public Task? Check()
    {
        if (Interlocked.CompareExchange(ref _downloading, 1, 0) != 0)
        {
            return null;
        }
        try
        {
            if (due())
            {
                return Task.Run(Download);
            }
        }
        catch (Exception exception)
        {
            // As when Ferrolight is quitting and the core is already gone.
            log($"whether the exchange rates are due could not be asked: {exception.Message}");
        }
        Volatile.Write(ref _downloading, 0);
        return null;
    }

    /// <summary>Downloads the rates and hands them to the core, then lets the next check start another.</summary>
    private async Task Download()
    {
        try
        {
            var body = await fetch();
            if (!accept(body))
            {
                log($"the exchange rates downloaded ({body.Length} bytes) could not be used.");
            }
        }
        catch (Exception exception)
        {
            log($"the exchange rates could not be downloaded: {exception.Message}");
        }
        finally
        {
            Volatile.Write(ref _downloading, 0);
        }
    }
}
