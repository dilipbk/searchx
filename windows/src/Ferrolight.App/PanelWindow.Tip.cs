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
/// sign on a pale Heat tint, with the Tip's title and text under it. Which Tip
/// shows, and when the next comes, is <see cref="TipRotation"/>'s; the core
/// gives the Tips. Flick moves by the Composition layer, as ADR 0013's table
/// says, only while a Tip shows and Windows' animations are on; its pupils
/// follow the pointer only while the pointer is over the panel, from the
/// panel's own pointer events. In a contrast theme the Tip is text alone.
/// </summary>
public sealed partial class PanelWindow
{
    private static readonly Color Ember = Color.FromArgb(0xFF, 0xD9, 0x48, 0x1F);
    private static readonly Color Molten = Color.FromArgb(0xFF, 0xF5, 0xA5, 0x24);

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

    /// <summary>Windows' animations for the screenshots, which picture the Tip with them on and off whatever the runner has; null follows Windows.</summary>
    internal bool? AnimationsForced { get; set; }

    /// <summary>Whether Windows' animations are on (Settings, Accessibility, Visual effects).</summary>
    private bool AnimationsOn => AnimationsForced ?? _uiSettings.AnimationsEnabled;

    /// <summary>The Tip the Preview shows now, for the screenshots' and the self-check's checks; null while it shows none.</summary>
    internal Tip? TipNow => PreviewPane.Visibility == Visibility.Visible && TipView.Visibility == Visibility.Visible ? _drawnTip : null;

    /// <summary>Whether Flick and its tint are drawn with the Tip now.</summary>
    internal bool FlickShown => TipNow is not null && TipTint.Visibility == Visibility.Visible;

    /// <summary>Whether Flick moves now.</summary>
    internal bool FlickMoves => TipNow is not null && _tipMoves;

    /// <summary>The parts of Flick drawn now, by name, back to front.</summary>
    internal IReadOnlyList<string> FlickParts => FlickShown ? Parts(FlickCanvas).Select(path => path.Tag as string ?? "").ToArray() : [];

    /// <summary>Makes the Tip's rotation and hooks up the pointer; called once from the constructor.</summary>
    private void SetUpTips(IPreviewWork work)
    {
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
        _drawnTip = tip;
        StopTipMotion();
        TipTitle.Text = tip.Title;
        TipWords.Text = tip.Text;
        var look = TipPicture.Look(_accessibility.HighContrast, AnimationsOn);
        _tipMoves = look.Moves;
        TipTint.Visibility = look.ShowsFlick ? Visibility.Visible : Visibility.Collapsed;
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
        if (look.Moves && _tips?.Fades == true)
        {
            FadeIn(TipView);
        }
    }

    /// <summary>
    /// Flick in <paramref name="pose"/>, back to front, into its 200-point canvas.
    /// The parts that move together are grouped: the flame (body and highlight),
    /// the eyes, and inside them the pupils with their glints; the rest of Flick
    /// is in one group that breathes, the shadow under it staying on the ground.
    /// </summary>
    private void DrawFlick(FlickPose pose)
    {
        var flick = new Canvas();
        Canvas? flame = null, eyes = null, gaze = null;
        foreach (var part in FlickDrawing.Parts(pose.Face, pose.Arm, pose.Sign))
        {
            var path = PathOf(part);
            switch (part.Name)
            {
                case "shadow":
                    FlickCanvas.Children.Add(path);
                    FlickCanvas.Children.Add(flick);
                    break;
                case "body" or "highlight":
                    Into(ref flame, flick).Children.Add(path);
                    break;
                case "eyeLeft" or "eyeRight":
                    Into(ref eyes, flick).Children.Add(path);
                    break;
                case "pupils" or "glints":
                    Into(ref gaze, Into(ref eyes, flick)).Children.Add(path);
                    break;
                default:
                    flick.Children.Add(path);
                    break;
            }
        }
        if (flick.Parent is null)
        {
            FlickCanvas.Children.Add(flick);
        }
        flick.Tag = "flick";
        if (flame is not null)
        {
            flame.Tag = "flame";
        }
        if (eyes is not null)
        {
            eyes.Tag = "eyes";
        }
        _gaze = gaze;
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

    /// <summary>A part's path data as a geometry, filled by the nonzero rule (F1).</summary>
    private static PathGeometry GeometryOf(string data)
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

    private static LinearGradientBrush Gradient(Windows.Foundation.Point start, Windows.Foundation.Point end, Color from, Color to)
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
        var ease = compositor.CreateCubicBezierEasingFunction(new Vector2(0.42f, 0), new Vector2(0.58f, 1));
        var linear = compositor.CreateLinearEasingFunction();
        foreach (var element in Groups(FlickCanvas))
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

    /// <summary>The next Tip fades in over 0.6 seconds, rising 8 points.</summary>
    private void FadeIn(UIElement view)
    {
        var compositor = ElementCompositionPreview.GetElementVisual(Root).Compositor;
        var ease = compositor.CreateCubicBezierEasingFunction(new Vector2(0.25f, 0.1f), new Vector2(0.25f, 1));
        var opacity = compositor.CreateScalarKeyFrameAnimation();
        opacity.Target = "Opacity";
        opacity.InsertKeyFrame(0, 0, ease);
        opacity.InsertKeyFrame(1, 1, ease);
        opacity.Duration = TimeSpan.FromSeconds(Motion.TipFade);
        var rise = Vector3s(compositor, "Translation", Motion.TipFade, ease,
            (0, new Vector3(0, (float)Motion.TipRise, 0)), (1, Vector3.Zero));
        view.StartAnimation(opacity);
        view.StartAnimation(rise);
        _moving.Add((view, opacity));
        _moving.Add((view, rise));
    }

    /// <summary>Stops every animation of the Tip and puts each element back at rest.</summary>
    private void StopTipMotion()
    {
        foreach (var (element, animation) in _moving)
        {
            element.StopAnimation(animation);
        }
        _moving.Clear();
        TipView.Opacity = 1;
        TipView.Translation = Vector3.Zero;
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
