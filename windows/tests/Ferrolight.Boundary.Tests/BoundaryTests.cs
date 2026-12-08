using Ferrolight.Boundary.Interop;
using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>The core's boundary called from C#, through the generated declarations and the wrapper over them.</summary>
public unsafe class BoundaryTests
{
    private static readonly Item[] Apps =
    [
        new("Calculator", @"C:\Windows\System32\calc.exe"),
        new("Calendar", "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.calendar"),
        new("Café Menu", @"C:\Program Files\Café\café.exe"),
        new("日本語ノート", @"C:\Program Files\ノート\note.exe"),
    ];

    [Fact]
    public void The_core_speaks_the_boundary_version_this_app_was_written_for()
    {
        Assert.Equal(17u, Core.ExpectedAbiVersion);
        Assert.Equal(Core.ExpectedAbiVersion, Native.ferrolight_abi_version());
        Assert.Equal(Core.ExpectedAbiVersion, Core.AbiVersion);
    }

    [Fact]
    public void The_core_reports_its_version_as_UTF8_text()
    {
        Assert.Matches(@"^\d+\.\d+\.\d+", Core.Version);
    }

    [Fact]
    public void A_search_finds_an_app_by_the_start_of_its_name()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));

        var results = core.Search("calc", 10);

        var first = Assert.Single(results, r => r.Kind != Kind.WebSearch);
        Assert.Equal("Calculator", first.Name);
        Assert.Equal(@"C:\Windows\System32\calc.exe", first.Locator);
        Assert.Equal(Kind.App, first.Kind);
        Assert.Equal(Tier.NamePrefix, first.Tier);
    }

    [Fact]
    public void Text_beyond_ASCII_crosses_both_ways_as_UTF8()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));

        var cafe = Assert.Single(core.Search("café", 10), r => r.Kind == Kind.App);
        Assert.Equal("Café Menu", cafe.Name);
        Assert.Equal(@"C:\Program Files\Café\café.exe", cafe.Locator);

        var note = Assert.Single(core.Search("日本語", 10), r => r.Kind == Kind.App);
        Assert.Equal("日本語ノート", note.Name);
        Assert.Equal(Tier.NamePrefix, note.Tier);
    }

    [Fact]
    public void Replacing_the_apps_forgets_the_old_ones()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        Assert.True(core.ReplaceItems(Kind.App, [new Item("Paint", @"C:\Windows\System32\mspaint.exe")]));

        Assert.DoesNotContain(core.Search("calc", 10), r => r.Kind == Kind.App);
        Assert.Equal("Paint", Assert.Single(core.Search("paint", 10), r => r.Kind == Kind.App).Name);
    }

    [Fact]
    public void An_empty_query_and_a_zero_limit_are_answered_without_failing()
    {
        // Through the raw boundary, as the wrapper reads a failed search as no Results.
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));

        // An empty Query crosses as a null pointer with a length of zero.
        var empty = (FerrolightResults*)core.Call(c => (nint)Search(c, ""u8, 10));
        Assert.True(empty != null, "an empty Query is answered");
        Native.ferrolight_results_free(empty);

        var none = (FerrolightResults*)core.Call(c => (nint)Search(c, "calc"u8, 0));
        Assert.True(none != null, "a zero limit is answered");
        Assert.Equal(0u, (uint)Native.ferrolight_results_count(none));
        Native.ferrolight_results_free(none);

        Assert.Empty(core.Search("calc", 0));
    }

    [Fact]
    public void Results_stay_readable_after_their_core_is_freed()
    {
        // The header promises Results, and all their text, outlive the core.
        var core = Native.ferrolight_core_new();
        Assert.True(core != null);
        var name = "Calculator"u8.ToArray();
        var locator = @"C:\Windows\System32\calc.exe"u8.ToArray();
        var query = "calc"u8.ToArray();
        FerrolightResults* results;
        fixed (byte* namePtr = name, locatorPtr = locator, queryPtr = query)
        {
            var item = new FerrolightItem { name = namePtr, name_len = (nuint)name.Length, locator = locatorPtr, locator_len = (nuint)locator.Length };
            Assert.True(Native.ferrolight_core_replace_items(core, Native.FERROLIGHT_KIND_APP, &item, 1));
            results = Native.ferrolight_core_search(core, queryPtr, (nuint)query.Length, 10);
        }
        Native.ferrolight_core_free(core);

        Assert.True(Native.ferrolight_results_count(results) >= 1);
        FerrolightResult result;
        Assert.True(Native.ferrolight_results_get(results, 0, &result));
        Assert.Equal("Calculator", Utf8.Read(result.name, result.name_len));
        Assert.Equal(Native.FERROLIGHT_TIER_NAME_PREFIX, result.tier);
        Assert.False(result.pinned);
        Native.ferrolight_results_free(results);
    }

    [Fact]
    public void Reading_past_the_last_result_fails_instead_of_reading_memory()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        var results = (FerrolightResults*)core.Call(c => (nint)Search(c, "calc"u8, 10));
        Assert.True(results != null);
        try
        {
            var count = Native.ferrolight_results_count(results);
            Assert.True(count >= 1);
            FerrolightResult result;
            Assert.True(Native.ferrolight_results_get(results, count - 1, &result));
            Assert.False(Native.ferrolight_results_get(results, count, &result));
        }
        finally
        {
            Native.ferrolight_results_free(results);
        }
    }

    [Fact]
    public void Freeing_nothing_is_harmless()
    {
        Native.ferrolight_core_free(null);
        Native.ferrolight_results_free(null);
        Assert.Equal(0u, (uint)Native.ferrolight_results_count(null));
    }

    [Fact]
    public void A_bool_argument_crosses_as_one_byte_both_ways()
    {
        // ferrolight_core_set_query_history_paused takes a C bool and the getter returns one.
        using var core = new Core();
        Assert.False(core.Call(c => Native.ferrolight_core_query_history_paused(c)));
        Assert.True(core.Call(c => Native.ferrolight_core_set_query_history_paused(c, true)));
        Assert.True(core.Call(c => Native.ferrolight_core_query_history_paused(c)));
        Assert.True(core.Call(c => Native.ferrolight_core_set_query_history_paused(c, false)));
        Assert.False(core.Call(c => Native.ferrolight_core_query_history_paused(c)));
    }

    [Fact]
    public void A_pick_puts_the_chosen_item_first_for_its_query()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        var apps = core.Search("ca", 10).Where(r => r.Kind == Kind.App).ToList();
        Assert.True(apps.Count >= 2);
        var last = apps[^1];

        Assert.True(core.RecordPick("ca", last));

        Assert.True(core.Search("ca", 10)[0].IsSame(last));
    }

    [Fact]
    public void Only_a_result_a_pick_put_first_can_be_forgotten()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        Assert.All(core.Search("ca", 10), r => Assert.False(r.Forgettable));
        var last = core.Search("ca", 10).Where(r => r.Kind == Kind.App).Last();

        Assert.True(core.RecordPick("ca", last));

        var results = core.Search("ca", 10);
        Assert.True(results[0].IsSame(last));
        Assert.True(results[0].Forgettable);
        Assert.All(results.Skip(1), r => Assert.False(r.Forgettable));
    }

    [Fact]
    public void Forgetting_a_pick_leaves_nothing_to_forget_for_that_query()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        var last = core.Search("ca", 10).Where(r => r.Kind == Kind.App).Last();
        Assert.True(core.RecordPick("ca", last));

        Assert.True(core.Forget("ca", core.Search("ca", 10)[0]));

        // The Frecency the Pick added stays, so it may still lead its Tier, but no longer as a Pick.
        Assert.All(core.Search("ca", 10), r => Assert.False(r.Forgettable));
        Assert.False(core.Forget("ca", last));
    }

    [Fact]
    public void Forgetting_an_item_listed_with_nothing_typed_takes_it_off_that_list()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        var calculator = core.Search("calc", 10)[0];
        Assert.True(core.RecordPick("calc", calculator));
        var listed = core.Search("", 10).Single(r => r.IsSame(calculator));
        Assert.True(listed.Forgettable);

        Assert.True(core.Forget("", listed));

        Assert.DoesNotContain(core.Search("", 10), r => r.IsSame(calculator));
    }

    [Fact]
    public void Forgetting_everything_learned_ranks_as_on_the_first_day()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));
        var before = core.Search("ca", 10);
        Assert.True(core.RecordPick("ca", before.Where(r => r.Kind == Kind.App).Last()));

        Assert.True(core.ForgetLearned());

        Assert.Equal(before, core.Search("ca", 10));
        Assert.DoesNotContain(core.Search("", 10), r => r.Kind == Kind.App);
    }

    [Fact]
    public void What_is_learned_is_kept_in_the_data_folder_and_survives_a_restart()
    {
        var folder = Path.Combine(Path.GetTempPath(), $"ferrolight-learned-{Guid.NewGuid():N}");
        try
        {
            Result last;
            using (var core = new Core())
            {
                Assert.True(core.SetDataDirectory(folder));
                Assert.True(core.ReplaceItems(Kind.App, Apps));
                last = core.Search("ca", 10).Where(r => r.Kind == Kind.App).Last();
                Assert.True(core.RecordPick("ca", last));
            }

            using var started = new Core();
            Assert.True(started.SetDataDirectory(folder));
            Assert.True(started.ReplaceItems(Kind.App, Apps));
            Assert.True(started.Search("ca", 10)[0].IsSame(last));
        }
        finally
        {
            // Not there if the test failed before the core first saved, and that failure is the one to see.
            if (Directory.Exists(folder))
            {
                Directory.Delete(folder, recursive: true);
            }
        }
    }

    [Fact]
    public void A_data_folder_must_be_named()
    {
        using var core = new Core();
        Assert.False(core.SetDataDirectory(""));
    }

    [Fact]
    public void A_data_folder_whose_name_is_not_text_is_refused_rather_than_changed()
    {
        using var core = new Core();
        // A lone surrogate has no UTF-8 form: written with a stand-in, it would name another folder.
        Assert.False(core.SetDataDirectory(Path.Combine(Path.GetTempPath(), "ferrolight-\uD800")));
    }

    [Fact]
    public void A_web_search_is_not_an_item_so_no_pick_is_recorded()
    {
        using var core = new Core();
        Assert.False(core.RecordPick("ca", new Result("ca", "https://example.com/?q=ca", Kind.WebSearch, Tier.None, Lead: "Search the web for")));
    }

    [Fact]
    public void The_web_search_reads_with_its_lead_and_names_its_search_engine_in_its_note()
    {
        using var core = new Core();

        var web = Assert.Single(core.Search("zzqqxx", 10));

        Assert.Equal(Kind.WebSearch, web.Kind);
        Assert.Equal("zzqqxx", web.Name);
        Assert.Equal("Search the web for", web.Lead);
        Assert.NotEmpty(web.Note);
    }

    [Fact]
    public void An_item_has_no_lead_and_no_note()
    {
        using var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));

        var app = core.Search("calc", 10)[0];

        Assert.Equal("Calculator", app.Name);
        Assert.Equal("", app.Lead);
        Assert.Equal("", app.Note);
    }

    [Fact]
    public void A_result_is_the_same_as_another_of_its_kind_at_its_locator()
    {
        var app = new Result("Calculator", @"C:\Windows\System32\calc.exe", Kind.App, Tier.NamePrefix);

        Assert.True(app.IsSame(app with { Name = "Calc", Tier = Tier.ExactName }));
        Assert.False(app.IsSame(app with { Kind = Kind.File }));
        Assert.False(app.IsSame(app with { Locator = @"C:\Windows\notepad.exe" }));
    }

    [Fact]
    public void A_disposed_core_refuses_further_calls()
    {
        var core = new Core();
        core.Dispose();
        core.Dispose();
        Assert.Throws<ObjectDisposedException>(() => core.Search("calc", 10));
        Assert.Throws<ObjectDisposedException>(() => core.ReplaceItems(Kind.App, Apps));
        Assert.Throws<ObjectDisposedException>(() => core.RecordPick("calc", new Result("Calculator", @"C:\Windows\System32\calc.exe", Kind.App, Tier.NamePrefix)));
        Assert.Throws<ObjectDisposedException>(() => core.Call(c => Native.ferrolight_core_query_history_paused(c)));
    }

    [Fact]
    public void A_core_disposed_while_a_call_runs_on_it_is_freed_only_once_that_call_returns()
    {
        var core = new Core();
        Assert.True(core.ReplaceItems(Kind.App, Apps));

        var found = core.Call(c =>
        {
            // As if another thread disposed it now: the core this call holds must stay alive.
            core.Dispose();
            var results = Search(c, "calc"u8, 10);
            try
            {
                return Native.ferrolight_results_count(results);
            }
            finally
            {
                Native.ferrolight_results_free(results);
            }
        });

        Assert.True(found >= 1);
        Assert.Throws<ObjectDisposedException>(() => core.Search("calc", 10));
    }

    [Fact]
    public void A_core_disposed_from_several_threads_at_once_is_freed_once()
    {
        for (var round = 0; round < 50; round++)
        {
            var core = new Core();
            Assert.True(core.ReplaceItems(Kind.App, Apps));
            RunTogether(8, _ => core.Dispose());
            Assert.Throws<ObjectDisposedException>(() => core.Search("calc", 10));
        }
    }

    [Fact]
    public void Searches_running_on_other_threads_keep_the_core_alive_while_it_is_disposed()
    {
        for (var round = 0; round < 20; round++)
        {
            var core = new Core();
            Assert.True(core.ReplaceItems(Kind.App, Apps));
            RunTogether(5, thread =>
            {
                if (thread == 0)
                {
                    core.Dispose();
                    return;
                }
                try
                {
                    for (var i = 0; i < 200; i++)
                    {
                        Assert.Equal("Calculator", core.Search("calc", 10)[0].Name);
                    }
                }
                catch (ObjectDisposedException)
                {
                    // Disposed between two searches: refused, never run on a freed core.
                }
            });
            Assert.Throws<ObjectDisposedException>(() => core.Search("calc", 10));
        }
    }

    /// <summary>Runs <paramref name="work"/> on <paramref name="count"/> threads of its own, started at the same moment, and waits for them all.</summary>
    private static void RunTogether(int count, Action<int> work)
    {
        using var start = new Barrier(count);
        Exception? failure = null;
        var threads = Enumerable.Range(0, count).Select(index => new Thread(() =>
        {
            try
            {
                start.SignalAndWait();
                work(index);
            }
            catch (Exception e)
            {
                Interlocked.CompareExchange(ref failure, e, null);
            }
        })).ToArray();
        foreach (var thread in threads)
        {
            thread.Start();
        }
        foreach (var thread in threads)
        {
            thread.Join();
        }
        if (failure is not null)
        {
            throw new AggregateException(failure);
        }
    }

    /// <summary>Searches through the raw boundary, as C would; free the Results with ferrolight_results_free.</summary>
    private static FerrolightResults* Search(FerrolightCore* core, ReadOnlySpan<byte> query, nuint limit)
    {
        fixed (byte* start = query)
        {
            return Native.ferrolight_core_search(core, start, (nuint)query.Length, limit);
        }
    }
}
