using System.Runtime.ExceptionServices;

namespace Ferrolight.Win32.Tests;

/// <summary>A folder of the test's own under the temporary folder, removed with everything in it when disposed.</summary>
internal sealed class TempFolder : IDisposable
{
    public TempFolder(string name)
    {
        Path = System.IO.Path.Combine(System.IO.Path.GetTempPath(), $"ferrolight-{name}-{Environment.ProcessId}-{Guid.NewGuid():N}");
        Directory.CreateDirectory(Path);
    }

    public string Path { get; }

    /// <summary>The path of <paramref name="name"/> in the folder.</summary>
    public string At(string name) => System.IO.Path.Combine(Path, name);

    public void Dispose()
    {
        try
        {
            Directory.Delete(Path, recursive: true);
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }
}

/// <summary>Waiting for what Windows does in its own time.</summary>
internal static class Wait
{
    /// <summary>Runs <paramref name="work"/> on a thread in a single-threaded apartment, as the shell needs, and gives its answer.</summary>
    public static T OnSta<T>(Func<T> work)
    {
        T answer = default!;
        Exception? failure = null;
        var thread = new Thread(() =>
        {
            try
            {
                answer = work();
            }
            catch (Exception exception)
            {
                failure = exception;
            }
        })
        { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        if (!thread.Join(TimeSpan.FromMinutes(3)))
        {
            throw new TimeoutException("The work given to the single-threaded apartment did not end in 3 minutes.");
        }
        if (failure is not null)
        {
            ExceptionDispatchInfo.Throw(failure);
        }
        return answer;
    }

    /// <summary>Runs <paramref name="work"/> on a thread in a single-threaded apartment.</summary>
    public static void OnSta(Action work) => OnSta(() =>
    {
        work();
        return true;
    });

    /// <summary>Whether <paramref name="condition"/> becomes true within <paramref name="limit"/>, looking every 20 ms.</summary>
    public static bool Until(Func<bool> condition, TimeSpan limit)
    {
        var started = Environment.TickCount64;
        while (!condition())
        {
            if (Environment.TickCount64 - started > limit.TotalMilliseconds)
            {
                return false;
            }
            Thread.Sleep(20);
        }
        return true;
    }
}
