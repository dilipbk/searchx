using System.Numerics;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Microsoft.UI.Composition;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.ViewManagement;
using static Ferrolight.Shell.FlickDrawing;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Ferrolight.App;

/// <summary>
/// The Tip in the Preview while no Result is selected (ADR 0013): Flick, drawn
/// from <see cref="FlickDrawing"/> as one path per part, holding up the Tip's
/// sign in a soft glow of Heat, with the Tip's title and text under it. Which
/// Tip shows, and when the next comes, is <see cref="TipRotation"/>'s; the core
/// gives the Tips. Flick moves by the Composition layer, as ADR 0013's table
/// says, only while a Tip shows and Windows' animations are on: on the 7-second
/// change it lowers the old sign and raises the new one while the words
/// cross-fade, and Flick itself neither fades nor moves for it. Its pupils
/// follow the pointer only while the pointer is over the panel, from the
/// panel's own pointer events. In a contrast theme the Tip is text alone.
/// </summary>
public sealed partial class PanelWindow
{
    internal static readonly Color Ember = TokenResources.Colour(Tokens.Color.Heat.Light, 1);
    internal static readonly Color Molten = TokenResources.Colour(Tokens.Color.Heat.Dark, 1);

    private readonly AccessibilitySettings _accessibility = new();
    private TipRotation? _tips;
    /// <summary>The Tip drawn now; null while the Preview shows none.</summary>
    private Tip? _drawnTip;
    /// <summary>Whether the Tip drawn now moves: Flick drawn, and Windows' animations on.</summary>
    private bool _tipMoves;
    /// <summary>The group of Flick's pupils and their glints, which turn towards the pointer.</summary>
    private UIElement? _gaze;
    /// <summary>Every element of the Tip an animation was started on, to stop when it goes.</summary>
    private readonly List<(UIElement Element, ICompositionAnimationBase Animation)> _moving = [];
    /// <summary>Runs an action on the interface's thread after a delay; from the panel's work.</summary>
    private Func<TimeSpan, Action, IDisposable>? _after;
    /// <summary>The steps of a change of Tip still to come, cancelled when the Tip is drawn afresh.</summary>
    private readonly List<IDisposable> _pending = [];

    /// <summary>The names of every part a face may have, and of every part the right arm may hold.</summary>
    private static readonly HashSet<string> FaceNames =
        [.. Enum.GetValues<Face>().SelectMany(face => FaceParts(face)).Select(part => part.Name)];
    private static readonly HashSet<string> ArmNames =
        [.. new[] { "armRightRest", "armRightRaised", "signCard" }
            .Concat(Enum.GetValues<Sign>().SelectMany(sign => SignParts(sign)).Select(part => part.Name))];

    /// <summary>Windows' animations for the screenshots, which picture the Tip with them on and off, and watch the drop move, whatever the runner has; null follows Windows.</summary>
    internal bool? AnimationsForced { get; set; }

    /// <summary>Whether Windows' animations are on (Settings, Accessibility, Visual effects).</summary>
    private bool AnimationsOn => AnimationsForced ?? _uiSettings.AnimationsEnabled;

    /// <summary>The Tip the Preview shows now, for the screenshots' and the self-check's checks; null while it shows none.</summary>
    internal Tip? TipNow => PreviewPane.Visibility == Visibility.Visible && TipView.Visibility == Visibility.Visible ? _drawnTip : null;

    /// <summary>Whether Flick and its glow are drawn with the Tip now.</summary>
    internal bool FlickShown => TipNow is not null && TipGlow.Visibility == Visibility.Visible;

    /// <summary>The Tip's title as the Preview shows it now, for the screenshots' checks.</summary>
    internal string TipTitleShown => TipTitle.Text;

    /// <summary>Whether Flick moves now.</summary>
    internal bool FlickMoves => TipNow is not null && _tipMoves;

    /// <summary>The parts of Flick drawn now, by name, back to front.</summary>
    internal IReadOnlyList<string> FlickParts => FlickShown ? Parts(FlickCanvas).Select(path => path.Tag as string ?? "").ToArray() : [];

    /// <summary>Makes the Tip's rotation and hooks up the pointer; called once from the constructor.</summary>
    private void SetUpTips(IPreviewWork work)
    {
        _after = work.After;
        _tips = new TipRotation(_model.NextTip, work.After) { AnimationsOn = () => AnimationsOn };
        _tips.Changed += DrawTip;
        // The root is hit by the pointer anywhere over the panel, also where the
        // Preview takes no clicks; a transparent background does that, and draws nothing.
        Root.Background ??= new SolidColorBrush(Microsoft.UI.Colors.Transparent);
        Root.AddHandler(UIElement.PointerMovedEvent, new PointerEventHandler(OnPointerOverPanel), handledEventsToo: true);
        Root.AddHandler(UIElement.PointerExitedEvent, new PointerEventHandler((_, _) => Look(null)), handledEventsToo: true);
    }

    /// <summary>Tells the rotation whether the Preview has its place with nothing selected, so a Tip goes there.</summary>
    private void PlaceTip(bool hasPlace) => _tips?.Update(hasPlace && _model.PreviewedResult is null);

    /// <summary>Draws the Tip the rotation shows, in place of the Preview of a Result, or takes it away.</summary>
    private void DrawTip()
    {
        var tip = PreviewPane.Visibility == Visibility.Visible ? _tips?.Shown : null;
        if (tip is null)
        {
            if (_drawnTip is not null)
            {
                _drawnTip = null;
                StopTipMotion();
                FlickCanvas.Children.Clear();
                _gaze = null;
                TipView.Visibility = Visibility.Collapsed;
                PreviewItem.Visibility = Visibility.Visible;
                if (_drawnPreview is null)
                {
                    AutomationProperties.SetName(PreviewPane, "");
                }
            }
            return;
        }
        PreviewItem.Visibility = Visibility.Collapsed;
        TipView.Visibility = Visibility.Visible;
        AutomationProperties.SetName(PreviewPane, TipPicture.Spoken(tip));
        if (ReferenceEquals(tip, _drawnTip))
        {
            return;
        }
        var before = _drawnTip;
        _drawnTip = tip;
        var look = TipPicture.Look(_accessibility.HighContrast, AnimationsOn);
        if (before is not null && _tipMoves && look.Moves && _tips?.ChangesInMotion == true
            && ChangeTip(TipPicture.Pose(before.Sign), tip))
        {
            return;
        }
        StopTipMotion();
        TipTitle.Text = tip.Title;
        TipWords.Text = TipPicture.Drawn(tip);
        _tipMoves = look.Moves;
        TipGlow.Visibility = look.ShowsFlick ? Visibility.Visible : Visibility.Collapsed;
        FlickCanvas.Children.Clear();
        _gaze = null;
        if (look.ShowsFlick)
        {
            var pose = TipPicture.Pose(tip.Sign);
            DrawFlick(pose);
            if (look.Moves)
            {
                StartFlickMotion(pose);
            }
        }
    }

    /// <summary>
    /// Flick in <paramref name="pose"/>, back to front, into its 200-point canvas.
    /// The parts that move together are grouped: the flame (body and highlight),
    /// the face, with the eyes in it and the pupils with their glints in them,
    /// and the right arm with the sign in its hand. The rest of Flick is in one
    /// group that breathes, the shadow under it staying on the ground.
    /// </summary>
    private void DrawFlick(FlickPose pose)
    {
        var flick = new Canvas { Tag = "flick" };
        Canvas? flame = null;
        foreach (var part in FlickDrawing.Parts(pose.Face, pose.Arm, pose.Sign))
        {
            if (FaceNames.Contains(part.Name) || ArmNames.Contains(part.Name))
            {
                continue;
            }
            var path = PathOf(part);
            switch (part.Name)
            {
                case "shadow":
                    FlickCanvas.Children.Add(path);
                    break;
                case "body" or "highlight":
                    Into(ref flame, flick).Children.Add(path);
                    break;
                default:
                    flick.Children.Add(path);
                    break;
            }
        }
        FlickCanvas.Children.Add(flick);
        if (flame is not null)
        {
            flame.Tag = "flame";
        }
        flick.Children.Add(FaceOf(pose));
        flick.Children.Add(ArmOf(pose));
    }

    /// <summary>The face of <paramref name="pose"/>, as a group; the eyes, which blink, in a group of their own holding the pupils, which look.</summary>
    private Canvas FaceOf(FlickPose pose)
    {
        var face = new Canvas { Tag = "face" };
        Canvas? eyes = null, gaze = null;
        foreach (var part in FaceParts(pose.Face))
        {
            var path = PathOf(part);
            switch (part.Name)
            {
                case "eyeLeft" or "eyeRight":
                    Into(ref eyes, face).Children.Add(path);
                    break;
                case "pupils" or "glints":
                    Into(ref gaze, Into(ref eyes, face)).Children.Add(path);
                    break;
                default:
                    face.Children.Add(path);
                    break;
            }
        }
        if (eyes is not null)
        {
            eyes.Tag = "eyes";
        }
        _gaze = gaze;
        return face;
    }

    /// <summary>The right arm of <paramref name="pose"/> and the sign in its hand, as a group that turns about the shoulder.</summary>
    private static Canvas ArmOf(FlickPose pose)
    {
        var arm = new Canvas { Tag = "arm", CenterPoint = new Vector3((float)WaveAnchor.X, (float)WaveAnchor.Y, 0) };
        Canvas? sign = null;
        foreach (var part in FlickDrawing.Parts(pose.Face, pose.Arm, pose.Sign).Where(part => ArmNames.Contains(part.Name)))
        {
            var path = PathOf(part);
            if (part.Name.StartsWith("armRight", StringComparison.Ordinal))
            {
                arm.Children.Add(path);
            }
            else
            {
                Into(ref sign, arm).Children.Add(path);
            }
        }
        if (sign is not null)
        {
            sign.Tag = "sign";
        }
        return arm;
    }

    /// <summary>
    /// The 7-second change to <paramref name="tip"/> (ADR 0013): Flick lowers the
    /// old sign, turning its arm down about the shoulder while the sign fades, and
    /// raises the new one, overshooting a little; a new face fades in as the old
    /// fades out; the words fade out and the new ones in once the old sign is down.
    /// The breathing and flicker go on; nothing else of Flick is drawn afresh.
    /// False, changing nothing, if Flick is not drawn to change.
    /// </summary>
    private bool ChangeTip(FlickPose old, Tip tip)
    {
        var pose = TipPicture.Pose(tip.Sign);
        if (FlickCanvas.Children.OfType<Canvas>().FirstOrDefault(group => group.Tag as string == "flick") is not { } flick
            || Child(flick, "arm") is not { } oldArm || Child(flick, "face") is not { } oldFace)
        {
            return false;
        }
        foreach (var step in _pending)
        {
            step.Dispose();
        }
        _pending.Clear();
        var compositor = ElementCompositionPreview.GetElementVisual(Root).Compositor;
        var swap = TipPicture.SwapTime(old);
        var lowered = (float)Motion.SignLowerDegrees;
        var going = new List<UIElement>();

        var arm = ArmOf(pose);
        flick.Children.Insert(flick.Children.IndexOf(oldArm) + 1, arm);
        if (swap > 0)
        {
            var down = compositor.CreateScalarKeyFrameAnimation();
            down.Target = "Rotation";
            down.InsertKeyFrame(0, 0);
            down.InsertKeyFrame(1, lowered, compositor.CreateCubicBezierEasingFunction(new Vector2(0.4f, 0), new Vector2(1, 1)));
            down.Duration = TimeSpan.FromSeconds(Motion.SignLower);
            Start(oldArm, down);
            if (Child(oldArm, "sign") is { } oldSign)
            {
                Start(oldSign, Fade(compositor, 1, 0, 0, SignFadeOut));
            }
            going.Add(oldArm);
        }
        else
        {
            flick.Children.Remove(oldArm);
        }
        if (pose.Sign is not null)
        {
            var total = swap + Motion.SignRaise;
            var up = compositor.CreateScalarKeyFrameAnimation();
            up.Target = "Rotation";
            up.InsertKeyFrame(0, lowered);
            if (swap > 0)
            {
                up.InsertKeyFrame((float)(swap / total), lowered);
            }
            up.InsertKeyFrame(1, 0, compositor.CreateCubicBezierEasingFunction(new Vector2(0.34f, 1.45f), new Vector2(0.64f, 1)));
            up.Duration = TimeSpan.FromSeconds(total);
            Start(arm, up);
            if (swap > 0)
            {
                Start(arm, Fade(compositor, 0, 1, swap, 0.01));
            }
            if (Child(arm, "sign") is { } sign)
            {
                Start(sign, Fade(compositor, 0, 1, swap + SignFadeInDelay, SignFadeIn));
            }
        }
        else if (swap > 0)
        {
            Start(arm, Fade(compositor, 0, 1, swap, 0.01));
        }

        var face = oldFace;
        if (pose.Face != old.Face)
        {
            face = FaceOf(pose);
            flick.Children.Insert(flick.Children.IndexOf(oldFace) + 1, face);
            Start(oldFace, Fade(compositor, 1, 0, Math.Max(0, swap - Motion.WordsFade), Motion.WordsFade));
            Start(face, Fade(compositor, 0, 1, swap, Motion.WordsFade));
            going.Add(oldFace);
        }

        // The new face's and arm's own motion: the blink, the clock's hand, the z's.
        foreach (var element in (face == oldFace ? Enumerable.Empty<FrameworkElement>() : Groups(face)).Concat(Groups(arm)))
        {
            StartMotion(compositor, element, pose);
        }

        // The words: out now, the new ones in once the old sign is down.
        foreach (var words in new UIElement[] { TipTitle, TipWords })
        {
            Start(words, Fade(compositor, 1, 0, 0, Motion.WordsFade));
        }
        var wordsIn = Math.Max(swap, Motion.WordsFade);
        _pending.Add(_after!(TimeSpan.FromSeconds(wordsIn), () =>
        {
            if (!ReferenceEquals(_drawnTip, tip))
            {
                return;
            }
            TipTitle.Text = tip.Title;
            TipWords.Text = TipPicture.Drawn(tip);
            foreach (var words in new UIElement[] { TipTitle, TipWords })
            {
                Start(words, Fade(compositor, 0, 1, 0, Motion.WordsFade));
            }
        }));
        // The old arm and face go once they are out of sight.
        var gone = Math.Max(swap, pose.Face != old.Face ? swap + Motion.WordsFade : 0);
        _pending.Add(_after!(TimeSpan.FromSeconds(gone + 0.05), () =>
        {
            foreach (var element in going)
            {
                flick.Children.Remove(element);
            }
            _moving.RemoveAll(moving => going.Any(group => Within(moving.Element, group)));
        }));
        return true;
    }

    /// <summary>The sign fades out a little faster than its arm goes down, and in a little after its arm starts up.</summary>
    private const double SignFadeOut = 0.14;
    private const double SignFadeInDelay = 0.08;
    private const double SignFadeIn = 0.22;

    /// <summary>Opacity from <paramref name="from"/> to <paramref name="to"/> over <paramref name="length"/> seconds from <paramref name="start"/>, held at <paramref name="from"/> before.</summary>
    private static ScalarKeyFrameAnimation Fade(Compositor compositor, float from, float to, double start, double length)
    {
        var total = start + length;
        var fade = compositor.CreateScalarKeyFrameAnimation();
        fade.Target = "Opacity";
        fade.InsertKeyFrame(0, from);
        if (start > 0)
        {
            fade.InsertKeyFrame((float)(start / total), from);
        }
        fade.InsertKeyFrame(1, to, compositor.CreateLinearEasingFunction());
        fade.Duration = TimeSpan.FromSeconds(total);
        return fade;
    }

    /// <summary>Starts <paramref name="animation"/> on <paramref name="element"/> once, to be stopped with the rest of the Tip's motion.</summary>
    private void Start(UIElement element, KeyFrameAnimation animation)
    {
        element.StartAnimation(animation);
        _moving.Add((element, animation));
    }

    /// <summary>The group tagged <paramref name="tag"/> directly in <paramref name="parent"/>.</summary>
    private static Canvas? Child(Canvas parent, string tag) =>
        parent.Children.OfType<Canvas>().FirstOrDefault(group => group.Tag as string == tag);

    /// <summary>Whether <paramref name="element"/> is <paramref name="group"/> or inside it.</summary>
    private static bool Within(UIElement element, UIElement group)
    {
        for (DependencyObject? at = element; at is not null; at = (at as FrameworkElement)?.Parent)
        {
            if (ReferenceEquals(at, group))
            {
                return true;
            }
        }
        return false;
    }

    /// <summary>The group <paramref name="group"/>, made in <paramref name="parent"/> where the first of its parts goes.</summary>
    private static Canvas Into(ref Canvas? group, Canvas parent)
    {
        if (group is null)
        {
            group = new Canvas();
            parent.Children.Add(group);
        }
        return group;
    }

    /// <summary>Every path in <paramref name="canvas"/> and its groups, back to front.</summary>
    private static IEnumerable<Path> Parts(Canvas canvas)
    {
        foreach (var child in canvas.Children)
        {
            if (child is Path path)
            {
                yield return path;
            }
            else if (child is Canvas group)
            {
                foreach (var inner in Parts(group))
                {
                    yield return inner;
                }
            }
        }
    }

    /// <summary>One part of Flick as a XAML path, painted as the drawing says; it takes no clicks.</summary>
    private static Path PathOf(Part part)
    {
        var path = new Path
        {
            Data = GeometryOf(part.Data),
            Opacity = part.Opacity,
            IsHitTestVisible = false,
            Tag = part.Name,
        };
        switch (part.Paint)
        {
            case PaintKind.Fill:
                path.Fill = Solid(part.Fill);
                break;
            case PaintKind.Flame:
                path.Fill = Gradient(new(0, 0), new(0, 1), Molten, Ember);
                break;
            case PaintKind.Heat:
                path.Fill = Gradient(new(0, 0), new(1, 1), Ember, Molten);
                break;
            case PaintKind.Stroke:
                Stroke(path, part);
                break;
            case PaintKind.FillAndStroke:
                path.Fill = Solid(part.Fill);
                Stroke(path, part);
                break;
        }
        return path;
    }

    /// <summary>A part's path data, or the wordmark's, as a geometry, filled by the nonzero rule (F1).</summary>
    internal static PathGeometry GeometryOf(string data)
    {
        var geometry = new PathGeometry { FillRule = FillRule.Nonzero };
        foreach (var read in FlickPath.Parse(data))
        {
            var figure = new PathFigure { StartPoint = new(read.Start.X, read.Start.Y), IsClosed = read.Closed, IsFilled = true };
            foreach (var segment in read.Segments)
            {
                var points = segment.Points;
                figure.Segments.Add(points.Count == 1
                    ? new LineSegment { Point = new(points[0].X, points[0].Y) }
                    : new BezierSegment { Point1 = new(points[0].X, points[0].Y), Point2 = new(points[1].X, points[1].Y), Point3 = new(points[2].X, points[2].Y) });
            }
            geometry.Figures.Add(figure);
        }
        return geometry;
    }

    private static void Stroke(Path path, Part part)
    {
        path.Stroke = Solid(part.Stroke);
        path.StrokeThickness = part.StrokeWidth;
        path.StrokeStartLineCap = path.StrokeEndLineCap = PenLineCap.Round;
        path.StrokeLineJoin = PenLineJoin.Round;
    }

    private static SolidColorBrush Solid(uint rgb) =>
        new(Color.FromArgb(0xFF, (byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb));

    internal static LinearGradientBrush Gradient(Windows.Foundation.Point start, Windows.Foundation.Point end, Color from, Color to)
    {
        var brush = new LinearGradientBrush { StartPoint = start, EndPoint = end };
        brush.GradientStops.Add(new GradientStop { Offset = 0, Color = from });
        brush.GradientStops.Add(new GradientStop { Offset = 1, Color = to });
        return brush;
    }

    /// <summary>
    /// ADR 0013's motion, each a Composition animation that repeats on its own,
    /// so nothing in the app runs for it: breathing, flicker, blinking while
    /// awake, the clock's hand and the sleeping z's.
    /// </summary>
    private void StartFlickMotion(FlickPose pose)
    {
        var compositor = ElementCompositionPreview.GetElementVisual(Root).Compositor;
        foreach (var element in Groups(FlickCanvas))
        {
            StartMotion(compositor, element, pose);
        }
    }

    /// <summary>The motion of one group or part of Flick, by its tag, if it has any.</summary>
    private void StartMotion(Compositor compositor, FrameworkElement element, FlickPose pose)
    {
        var ease = compositor.CreateCubicBezierEasingFunction(new Vector2(0.42f, 0), new Vector2(0.58f, 1));
        var linear = compositor.CreateLinearEasingFunction();
        {
            switch (element.Tag as string)
            {
                case "flick":
                    // Breathing: up 5 points and back.
                    Repeat(element, Vector3s(compositor, "Translation", Motion.BreathingPeriod, ease,
                        (0, Vector3.Zero), (0.5f, new Vector3(0, -(float)Motion.BreathingRise, 0)), (1, Vector3.Zero)));
                    break;
                case "flame":
                    // Flicker: taller and narrower about the middle of the flame's base.
                    element.CenterPoint = new Vector3((float)FlickerAnchor.X, (float)FlickerAnchor.Y, 0);
                    Repeat(element, Vector3s(compositor, "Scale", Motion.FlickerPeriod, ease,
                        (0, Vector3.One), (0.5f, new Vector3((float)Motion.FlickerScaleX, (float)Motion.FlickerScaleY, 1)), (1, Vector3.One)));
                    break;
                case "eyes" when pose.Face == Face.Awake:
                    // Blink: shut about the eyes' centre line, then open.
                    element.CenterPoint = new Vector3((float)BlinkAnchor.X, (float)BlinkAnchor.Y, 0);
                    var closed = new Vector3(1, (float)Motion.BlinkScaleY, 1);
                    Repeat(element, Vector3s(compositor, "Scale", Motion.BlinkPeriod, linear,
                        (0, Vector3.One), ((float)Motion.BlinkStart, Vector3.One), ((float)Motion.BlinkClosed, closed), (1, Vector3.One)));
                    break;
                case "clockHand":
                    // The clock's hand: once round every 6 seconds.
                    element.CenterPoint = new Vector3((float)ClockHandAnchor.X, (float)ClockHandAnchor.Y, 0);
                    var turn = compositor.CreateScalarKeyFrameAnimation();
                    turn.Target = "Rotation";
                    turn.InsertKeyFrame(0, 0, linear);
                    turn.InsertKeyFrame(1, 360, linear);
                    turn.Duration = TimeSpan.FromSeconds(Motion.ClockHandPeriod);
                    Repeat(element, turn);
                    break;
                case "zLarge" or "zSmall":
                    // The z's drift up and right, seen only in the middle of the way; the small one half a drift later.
                    var drift = Vector3s(compositor, "Translation", Motion.ZPeriod, linear,
                        (0, new Vector3(0, (float)Motion.ZRiseFromY, 0)), (1, new Vector3((float)Motion.ZDriftX, (float)Motion.ZDriftY, 0)));
                    var fade = compositor.CreateScalarKeyFrameAnimation();
                    fade.Target = "Opacity";
                    fade.InsertKeyFrame(0, 0, linear);
                    fade.InsertKeyFrame(0.3f, 1, linear);
                    fade.InsertKeyFrame(0.7f, 1, linear);
                    fade.InsertKeyFrame(1, 0, linear);
                    fade.Duration = TimeSpan.FromSeconds(Motion.ZPeriod);
                    if (element.Tag as string == "zSmall")
                    {
                        var later = TimeSpan.FromSeconds(Motion.ZPeriod / 2);
                        (drift.DelayTime, fade.DelayTime) = (later, later);
                        (drift.DelayBehavior, fade.DelayBehavior) = (AnimationDelayBehavior.SetInitialValueBeforeDelay, AnimationDelayBehavior.SetInitialValueBeforeDelay);
                    }
                    Repeat(element, drift);
                    Repeat(element, fade);
                    break;
            }
        }
    }

    /// <summary>Every group and path in <paramref name="canvas"/>, outermost first.</summary>
    private static IEnumerable<FrameworkElement> Groups(Canvas canvas)
    {
        foreach (var child in canvas.Children.OfType<FrameworkElement>())
        {
            yield return child;
            if (child is Canvas group)
            {
                foreach (var inner in Groups(group))
                {
                    yield return inner;
                }
            }
        }
    }

    private static Vector3KeyFrameAnimation Vector3s(Compositor compositor, string target, double seconds, CompositionEasingFunction ease,
        params (float At, Vector3 Value)[] frames)
    {
        var animation = compositor.CreateVector3KeyFrameAnimation();
        animation.Target = target;
        foreach (var (at, value) in frames)
        {
            animation.InsertKeyFrame(at, value, ease);
        }
        animation.Duration = TimeSpan.FromSeconds(seconds);
        return animation;
    }

    /// <summary>Starts <paramref name="animation"/> on <paramref name="element"/>, repeating until stopped.</summary>
    private void Repeat(UIElement element, KeyFrameAnimation animation)
    {
        animation.IterationBehavior = AnimationIterationBehavior.Forever;
        element.StartAnimation(animation);
        _moving.Add((element, animation));
    }

    /// <summary>Stops every animation of the Tip and puts each element back at rest.</summary>
    private void StopTipMotion()
    {
        foreach (var (element, animation) in _moving)
        {
            element.StopAnimation(animation);
        }
        _moving.Clear();
        foreach (var step in _pending)
        {
            step.Dispose();
        }
        _pending.Clear();
    }

    /// <summary>The pointer moved over the panel: Flick's pupils turn towards it while it moves.</summary>
    private void OnPointerOverPanel(object sender, PointerRoutedEventArgs e)
    {
        if (_gaze is null || !_tipMoves || TipNow is null)
        {
            return;
        }
        var at = e.GetCurrentPoint(FlickCanvas).Position;
        Look((at.X, at.Y));
    }

    /// <summary>Turns Flick's pupils towards <paramref name="pointer"/>, in its drawing, or ahead (null).</summary>
    private void Look((double X, double Y)? pointer)
    {
        if (_gaze is null)
        {
            return;
        }
        var (x, y) = TipPicture.Gaze(_tipMoves ? pointer : null);
        _gaze.Translation = new Vector3((float)x, (float)y, 0);
    }
}
