using System.Diagnostics;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// What Windows gives the Preview (ADR 0012, #174): a picture of an image from
/// IShellItemImageFactory, made well within the two seconds it is waited for,
/// and never for a file not downloaded from a cloud folder, which is not fetched.
/// </summary>
public sealed class PreviewPictureTests : IDisposable
{
    private readonly TempFolder _folder = new("preview");

    public void Dispose() => _folder.Dispose();

    /// <summary>A photo-sized PNG of colour bands, 1200 by 800, as a camera's picture would be.</summary>
    private string SamplePng(string name)
    {
        const int Width = 1200, Height = 800;
        var bgra = new byte[Width * Height * 4];
        for (var y = 0; y < Height; y++)
        {
            for (var x = 0; x < Width; x++)
            {
                var at = (y * Width + x) * 4;
                bgra[at] = (byte)(x * 255 / Width);
                bgra[at + 1] = (byte)(y * 255 / Height);
                bgra[at + 2] = 0xC0;
                bgra[at + 3] = 0xFF;
            }
        }
        var png = Wait.OnSta(() => ImageCodec.EncodePng(new DecodedImage(Width, Height, bgra)))!;
        var path = _folder.At(name);
        File.WriteAllBytes(path, png);
        return path;
    }

    [Fact]
    public void Windows_makes_a_picture_of_an_image_fitting_the_preview_well_within_two_seconds()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Pictures of files need Windows.");
        var path = SamplePng("Trip photo.png");
        var (width, height) = PanelLayout.PicturePixels(1.0);

        var timer = Stopwatch.StartNew();
        var picture = Wait.OnSta(() => PreviewPictures.Make(path, width, height));
        timer.Stop();

        Assert.NotNull(picture);
        var made = picture.Value;
        Assert.True(made.Width <= width && made.Height <= height, $"made {made.Width}×{made.Height}, for {width}×{height}");
        // Fitted, keeping its shape: as wide as the room, two thirds as tall.
        Assert.Equal(width, made.Width);
        Assert.InRange(made.Height, width * 2 / 3 - 2, width * 2 / 3 + 2);
        Assert.True(timer.Elapsed < PreviewLoader.GiveUpAfter, $"the picture took {timer.ElapsedMilliseconds} ms");
    }

    [Fact]
    public void A_file_windows_has_no_picture_of_gives_none_not_its_icon()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Pictures of files need Windows.");
        var path = _folder.At("notes.ferrolight-unknown");
        File.WriteAllBytes(path, [1, 2, 3, 0, 5]);

        Assert.Null(Wait.OnSta(() => PreviewPictures.Make(path, 308, 264)));
        Assert.Null(Wait.OnSta(() => PreviewPictures.Make(_folder.At("gone.png"), 308, 264)));
    }

    [Fact]
    public void A_type_is_named_as_file_explorer_names_it_without_looking_at_any_file()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Type names need Windows.");

        Assert.False(string.IsNullOrWhiteSpace(PreviewPictures.TypeName(@"Z:\nowhere\photo.png", isFolder: false)));
        Assert.False(string.IsNullOrWhiteSpace(PreviewPictures.TypeName(@"Z:\nowhere\Trip", isFolder: true)));
        Assert.NotEqual(PreviewPictures.TypeName(@"Z:\a.png", false), PreviewPictures.TypeName(@"Z:\a.txt", false));
    }

    [Fact]
    public void An_image_is_told_by_its_name()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Kinds of files need Windows.");

        Assert.True(PreviewPictures.IsImage(@"Z:\nowhere\photo.PNG"));
        Assert.True(PreviewPictures.IsImage(@"Z:\nowhere\photo.jpg"));
        Assert.False(PreviewPictures.IsImage(@"Z:\nowhere\clip.mp4"));
        Assert.False(PreviewPictures.IsImage(@"Z:\nowhere\Makefile"));
    }

    [Fact]
    public void A_cloud_picture_not_on_the_computer_shows_its_icon_and_is_never_fetched()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Cloud files need Windows.");
        using var cloud = new TempFolder("preview-cloud");
        var log = _folder.At("fetches.log");
        var photo = cloud.At("Trip photo.png");
        var syncApp = OwnIconCloudTests.StartSyncApp(cloud.Path, log, "Trip photo.png");
        try
        {
            var read = Core.ReadPreview(photo);
            Assert.Equal(PreviewShows.Icon, read.Shows);
            Assert.Equal(4_000_000UL, read.Size);

            // The whole Preview, as the panel runs it, with Windows making the pictures.
            var loader = new PreviewLoader(
                result => new PreviewRead(Core.ReadPreview(result.Locator), PreviewPictures.TypeName(result.Locator, result.Kind == Kind.Folder)),
                (path, pixels) => Wait.OnSta(() => PreviewPictures.Make(path, pixels.Width, pixels.Height)),
                new AtOnce(), _ => null, (_, _) => null, _ => null);
            loader.Show(new Result("Trip photo.png", photo, Kind.File, Tier.ExactName));

            Assert.Equal(PreviewContent.Icon, loader.Shown!.Content);
            Assert.NotNull(loader.Shown.Details?.Type);
            Assert.True(OwnIconCloudTests.Fetches(log).Length == 0, $"The Preview fetched: {string.Join("; ", OwnIconCloudTests.Fetches(log))}");

            // The log is real: reading the picture makes Windows ask the sync app to fetch it.
            new Thread(() =>
            {
                try
                {
                    using var file = File.OpenRead(photo);
                    file.ReadByte();
                }
                catch (IOException)
                {
                }
            })
            { IsBackground = true }.Start();
            Assert.True(Wait.Until(() => OwnIconCloudTests.Fetches(log).Length > 0, TimeSpan.FromSeconds(30)), "Reading the cloud picture fetched nothing, so the log proves nothing.");
        }
        finally
        {
            OwnIconCloudTests.EndSyncApp(syncApp, log);
        }
    }

    /// <summary>The Preview's work, all at once on the test's thread; its timers never fire.</summary>
    private sealed class AtOnce : IPreviewWork
    {
        public void Read(Action work) => work();

        public void ReadCopy(Action work) => work();

        public void MakePicture(Action work) => work();

        public void OnInterface(Action act) => act();

        public IDisposable After(TimeSpan delay, Action act) => new Never();

        private sealed class Never : IDisposable
        {
            public void Dispose()
            {
            }
        }
    }
}
