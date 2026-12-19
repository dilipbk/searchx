import AppKit
import QuartzCore

/// How the drop moves to the next Selected Result: a damped spring, worked out
/// in closed form, so where the drop is at any moment is a plain function of
/// the time since it set off, and is tested without a window. Only the drop's
/// middle moves; it stretches a little with its speed.
struct DropSpring: Equatable {
    /// How long one swing of the spring would take without damping, in seconds.
    static let response = Tokens.Motion.Drop.response
    /// Below 1, so the drop passes its row by a point or so and settles back.
    static let dampingRatio = Tokens.Motion.Drop.dampingRatio
    /// The most the drop grows in height while it moves, in points.
    static let maxStretch = Tokens.Motion.Drop.maxStretch
    /// How much it grows for each point per second of speed.
    static let stretchPerSpeed = CGFloat(Tokens.Motion.Drop.stretchPerSpeed)

    private static let stiffness = 2 * Double.pi / response
    private static let decay = dampingRatio * stiffness
    private static let swing = stiffness * (1 - dampingRatio * dampingRatio).squareRoot()

    /// Where the drop's middle comes to rest.
    let target: CGFloat
    /// How far from `target` it set off.
    private let start: Double
    /// Its speed as it set off, in points per second.
    private let initialVelocity: Double

    /// A spring taking the drop's middle from `from` to `to`, setting off at
    /// `velocity`: still, or at the speed it had on the way to another row.
    init(from: CGFloat, to: CGFloat, velocity: CGFloat = 0) {
        target = to
        start = Double(from - to)
        initialVelocity = Double(velocity)
    }

    /// How far the drop's middle is from `target` `t` seconds after it set off.
    private func offset(at t: Double) -> Double {
        let sway = (initialVelocity + Self.decay * start) / Self.swing
        return exp(-Self.decay * t) * (start * cos(Self.swing * t) + sway * sin(Self.swing * t))
    }

    /// Where the drop's middle is `t` seconds after it set off.
    func position(at t: Double) -> CGFloat {
        target + CGFloat(offset(at: t))
    }

    /// How fast the drop's middle moves `t` seconds after it set off, in
    /// points per second, downwards in the table positive.
    func velocity(at t: Double) -> CGFloat {
        let pull = (Self.decay * initialVelocity + Self.stiffness * Self.stiffness * start)
            / Self.swing
        return CGFloat(
            exp(-Self.decay * t) * (initialVelocity * cos(Self.swing * t) - pull * sin(Self.swing * t)))
    }

    /// How much taller than its row the drop is `t` seconds after it set off.
    func stretch(at t: Double) -> CGFloat {
        min(Self.maxStretch, abs(velocity(at: t)) * Self.stretchPerSpeed)
    }

    /// Whether the drop has come to rest `t` seconds after it set off: within
    /// a quarter point of its row and nearly still, or after a second anyway.
    func isSettled(at t: Double) -> Bool {
        t >= 1 || (abs(offset(at: t)) < 0.25 && abs(velocity(at: t)) < 10)
    }
}

/// The liquid-metal drop behind the Selected Result (ADR 0010): a capsule with
/// a faint Heat tint and a Heat edge, under the rows, so the row's text keeps
/// its normal colour. It slides to the next Selected Result with a spring,
/// stretching slightly between rows; under Reduce Motion it jumps. Under
/// Increase Contrast it is filled with the system's selection colour, and
/// jumps as the system's selection does.
///
/// It is drawn in `draw(_:)`, so the screenshots, drawn offscreen, show it.
/// It is the only thing in the list that moves: no row animates.
final class SelectionDrop: NSView {
    /// The radius of its corners: the Panel's less the drop's inset, so the
    /// two are concentric, and half its height, so it is a capsule (rules S1, S2).
    static let radius = Tokens.Radius.drop
    /// The space kept clear above and below it in its row.
    static let verticalInset = (Tokens.Panel.rowPitch - Tokens.Panel.dropHeight) / 2
    /// How much Heat tints it, at its top and at its bottom.
    static let topTint = CGFloat(Tokens.Opacity.Drop.top)
    static let bottomTint = CGFloat(Tokens.Opacity.Drop.bottom)
    /// How strong and how wide its Heat edge is: at full strength, as the tint
    /// alone cannot show the selection (rule C8).
    static let edgeAlpha = CGFloat(Tokens.Opacity.Drop.edge)
    static let edgeWidth = Tokens.Panel.edge

    /// Whether Reduce Motion is on; replaced in tests.
    var reducesMotion: () -> Bool = {
        NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    }
    /// The time now, in seconds; replaced in tests.
    var now: () -> CFTimeInterval = { CACurrentMediaTime() }

    /// Where the drop rests: in the Selected Result's row; nil when no row is
    /// selected.
    private(set) var resting: NSRect?
    private var spring: DropSpring?
    private var setOff: CFTimeInterval = 0
    private var link: CADisplayLink?

    /// Whether it is on its way to a row.
    var isMoving: Bool { spring != nil }

    /// Where the drop rests in a row whose rect is `row`.
    static func rect(forRow row: NSRect) -> NSRect {
        row.insetBy(dx: ResultCellView.listInset, dy: verticalInset)
    }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        isHidden = true
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("SelectionDrop is not loaded from a nib")
    }

    override var isOpaque: Bool { false }

    // The rows under it take the pointer.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    /// Rests the drop on `rect`, or hides it when nil. When `animated`, and
    /// the drop is already showing on another row, it slides there; otherwise,
    /// or under Reduce Motion or Increase Contrast, it is there at once.
    func rest(on rect: NSRect?, animated: Bool) {
        guard let rect else {
            stop()
            resting = nil
            isHidden = true
            return
        }
        let wasShowing = !isHidden && resting != nil
        resting = rect
        isHidden = false
        guard animated, wasShowing, !reducesMotion(), !Heat.increasesContrast() else {
            stop()
            frame = rect
            return
        }
        let time = now()
        let (middle, velocity): (CGFloat, CGFloat) =
            spring.map { ($0.position(at: time - setOff), $0.velocity(at: time - setOff)) }
            ?? (frame.midY, 0)
        guard middle != rect.midY || velocity != 0 else {
            // Already there and still: only its width can have changed.
            stop()
            frame = rect
            return
        }
        spring = DropSpring(from: middle, to: rect.midY, velocity: velocity)
        setOff = time
        startLink()
    }

    /// Moves the drop to where its spring has it at `time`, and stops it once
    /// it has come to rest.
    func step(at time: CFTimeInterval) {
        guard let spring, let resting else { return }
        let t = time - setOff
        if spring.isSettled(at: t) {
            stop()
            frame = resting
            return
        }
        let height = resting.height + spring.stretch(at: t)
        frame = NSRect(
            x: resting.minX, y: spring.position(at: t) - height / 2, width: resting.width,
            height: height)
    }

    /// Steps the drop with each frame the screen shows, while it is in a
    /// window; out of one, only `step(at:)` moves it.
    private func startLink() {
        guard link == nil, window != nil else { return }
        let link = displayLink(target: self, selector: #selector(tick))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func tick(_ link: CADisplayLink) {
        step(at: now())
    }

    private func stop() {
        spring = nil
        link?.invalidate()
        link = nil
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window != nil {
            if isMoving { startLink() }
        } else if isMoving, let resting {
            stop()
            frame = resting
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        let inset = Self.edgeWidth / 2
        // Round ends, as SwiftUI's Capsule draws them (rule S2): continuous
        // corners overshoot at half the height. The radius is clamped to half
        // the height, so a resting drop is a capsule and a stretched one keeps 20.
        let path = NSBezierPath(
            roundedRect: bounds.insetBy(dx: inset, dy: inset),
            xRadius: Self.radius, yRadius: Self.radius)
        if Heat.increasesContrast() {
            NSColor.selectedContentBackgroundColor.setFill()
            path.fill()
            return
        }
        // Resolved now, in the appearance being drawn.
        let heat = NSColor(cgColor: Heat.color.cgColor) ?? Heat.ember
        let tint = NSGradient(
            starting: heat.withAlphaComponent(Self.topTint),
            ending: heat.withAlphaComponent(Self.bottomTint))
        // From its top down: the view is not flipped.
        tint?.draw(in: path, angle: -90)
        heat.withAlphaComponent(Self.edgeAlpha).setStroke()
        path.lineWidth = Self.edgeWidth
        path.stroke()
    }
}
