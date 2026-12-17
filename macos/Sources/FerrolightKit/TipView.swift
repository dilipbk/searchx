import AppKit
import SwiftUI

/// Where the pointer is over the Panel, from the Panel's own mouse-moved
/// events: nil while it is elsewhere, as no pointer position is read then
/// (ADR 0013). Flick's eyes follow it.
@MainActor
public final class PanelPointer: NSResponder {
    /// Where the pointer is, in the Panel's window coordinates; nil while it
    /// is not over the Panel. The screenshots set it.
    public var location: NSPoint? {
        didSet {
            if location != oldValue { watcher?.pointerMoved() }
        }
    }

    /// The Tip on the screen, told each time the pointer moves.
    weak var watcher: TipView?

    override public init() {
        super.init()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("PanelPointer is not loaded from a nib")
    }

    /// Watches the pointer over all of `view`, the Panel's content: only while
    /// it is over it, and only by the events macOS sends the Panel.
    func watch(_ view: NSView) {
        view.addTrackingArea(
            NSTrackingArea(
                rect: .zero, options: [.mouseMoved, .mouseEnteredAndExited, .activeAlways, .inVisibleRect],
                owner: self, userInfo: nil))
    }

    override public func mouseEntered(with event: NSEvent) {
        location = event.locationInWindow
    }

    override public func mouseMoved(with event: NSEvent) {
        location = event.locationInWindow
    }

    override public func mouseExited(with event: NSEvent) {
        location = nil
    }
}

/// The Tip in the Preview's place (ADR 0013): Flick on a pale Heat tint at
/// the top, and the title and text under it, never in Heat. A Tip the timer
/// brings fades in, rising. Under Increase Contrast there is no Flick and no
/// tint: the text alone, in the system's colours.
///
/// The SwiftUI view around it makes it one element for VoiceOver.
final class TipView: NSView {
    static let padding: CGFloat = 16
    static let tintSize = CGSize(width: 276, height: 196)
    static let tintRadius: CGFloat = 18
    static let flickSide: CGFloat = 176
    /// The space between the tint and the title, and the title and the text.
    static let tintGap: CGFloat = 12
    static let textGap: CGFloat = 4

    /// The pale Heat behind Flick, as the prototype has it.
    static let tint = NSColor(name: "TipTint") { appearance in
        isDark(appearance)
            ? NSColor(srgbRed: 0x2A / 255, green: 0x20 / 255, blue: 0x21 / 255, alpha: 1)
            : NSColor(srgbRed: 0xFB / 255, green: 0xED / 255, blue: 0xE5 / 255, alpha: 1)
    }

    /// Everything the Tip shows, which fades in together. Flipped, as the
    /// layout places it from the top down.
    let stage: NSView = TipStage()
    let tintView = TipTint()
    let flick = FlickView(frame: .zero)
    let title = NSTextField(wrappingLabelWithString: "")
    let text = NSTextField(wrappingLabelWithString: "")

    private(set) var shown: ShownTip?
    /// Whether Flick moves and watches the pointer.
    private(set) var moves = false
    /// The pointer over the Panel, which Flick's eyes follow.
    weak var pointer: PanelPointer? {
        didSet {
            if pointer?.watcher !== self { pointer?.watcher = self }
            pointerMoved()
        }
    }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        wantsLayer = true
        stage.wantsLayer = true
        addSubview(stage)
        stage.addSubview(tintView)
        stage.addSubview(flick)
        for label in [title, text] {
            label.isSelectable = false
            label.drawsBackground = false
            label.isBordered = false
            label.setAccessibilityElement(false)
            stage.addSubview(label)
        }
        title.font = .systemFont(ofSize: 13, weight: .semibold)
        text.font = .systemFont(ofSize: 12)
        title.maximumNumberOfLines = 2
        text.maximumNumberOfLines = 4
        setAccessibilityElement(false)
        NSWorkspace.shared.notificationCenter.addObserver(
            self, selector: #selector(displayOptionsChanged),
            name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
        applyContrast()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("TipView is not loaded from a nib")
    }

    override var isFlipped: Bool { true }

    // The Preview takes no clicks.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    /// Shows `tip`, fading it in if it says so, with Flick moving if `moves`.
    func show(_ tip: ShownTip?, moves: Bool) {
        let changed = tip?.number != shown?.number
        shown = tip
        self.moves = moves
        if changed, let tip {
            title.stringValue = tip.tip.title
            text.stringValue = tip.tip.text
            flick.pose = FlickPose(for: tip.tip.sign)
            needsLayout = true
            if tip.fadesIn { fadeIn() } else { stage.layer?.removeAnimation(forKey: "fadeIn") }
        }
        stage.isHidden = tip == nil
        flick.isMoving = moves && showsFlick
        pointerMoved()
    }

    /// Whether Flick and its tint are drawn: not under Increase Contrast.
    var showsFlick: Bool {
        !Self.increasesContrast(effectiveAppearance)
    }

    /// Turns Flick's eyes to the pointer while it is over the Panel and Flick
    /// moves; ahead otherwise.
    func pointerMoved() {
        guard moves, let location = pointer?.location, window != nil else {
            flick.look(at: nil)
            return
        }
        flick.look(at: flick.convert(location, from: nil))
    }

    /// The next Tip fades in over 0.6 s, rising 8 points.
    private func fadeIn() {
        guard let layer = stage.layer else { return }
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 0
        fade.toValue = 1
        // The view is flipped, so its layer's y is down: from 8 points low.
        let rise = CABasicAnimation(keyPath: "transform.translation.y")
        rise.fromValue = FlickDrawing.Motion.tipRise
        rise.toValue = 0
        let group = CAAnimationGroup()
        group.animations = [fade, rise]
        group.duration = FlickDrawing.Motion.tipFade
        group.timingFunction = CAMediaTimingFunction(name: .easeOut)
        layer.add(group, forKey: "fadeIn")
    }

    override func layout() {
        super.layout()
        stage.frame = bounds
        let flickShown = showsFlick
        tintView.isHidden = !flickShown
        flick.isHidden = !flickShown
        var y = Self.padding
        var left = Self.padding
        var width = max(bounds.width - 2 * Self.padding, 0)
        if flickShown {
            let tintWidth = min(Self.tintSize.width, width)
            let tint = NSRect(
                x: ((bounds.width - tintWidth) / 2).rounded(), y: y, width: tintWidth,
                height: Self.tintSize.height)
            tintView.frame = tint
            let side = min(Self.flickSide, tint.width - 20, tint.height - 20)
            flick.frame = NSRect(
                x: tint.midX - side / 2, y: tint.midY - side / 2, width: side, height: side)
            left = tint.minX
            width = tint.width
            y = tint.maxY + Self.tintGap
        }
        for (label, gap) in [(title, CGFloat(0)), (text, Self.textGap)] {
            label.preferredMaxLayoutWidth = width
            let height = label.cell?.cellSize(
                forBounds: NSRect(x: 0, y: 0, width: width, height: .greatestFiniteMagnitude)
            ).height ?? 0
            y += gap
            label.frame = NSRect(x: left, y: y, width: width, height: ceil(height))
            y += ceil(height)
        }
        // Flick may have moved under a still pointer.
        pointerMoved()
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        applyContrast()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        pointerMoved()
    }

    @objc private func displayOptionsChanged() {
        applyContrast()
    }

    /// The text's colours, and whether Flick shows, for the contrast now.
    private func applyContrast() {
        let high = !showsFlick
        title.textColor = high ? .labelColor : Legibility.primaryText
        text.textColor = high ? .secondaryLabelColor : Legibility.secondaryText
        flick.isMoving = moves && !high
        tintView.needsDisplay = true
        needsLayout = true
    }

    static func increasesContrast(_ appearance: NSAppearance) -> Bool {
        if Heat.increasesContrast() { return true }
        let match = appearance.bestMatch(from: [
            .aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua,
        ])
        return match == .accessibilityHighContrastAqua || match == .accessibilityHighContrastDarkAqua
    }

    static func isDark(_ appearance: NSAppearance) -> Bool {
        let match = appearance.bestMatch(from: [
            .aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua,
        ])
        return match == .darkAqua || match == .accessibilityHighContrastDarkAqua
    }
}

/// The Tip's stage, flipped so its y runs down like the TipView's.
final class TipStage: NSView {
    override var isFlipped: Bool { true }
}

/// The pale Heat tint behind Flick, with round corners.
final class TipTint: NSView {
    override var isOpaque: Bool { false }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("TipTint is not loaded from a nib")
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    override func draw(_ dirtyRect: NSRect) {
        TipView.tint.setFill()
        NSBezierPath(
            roundedRect: bounds, xRadius: TipView.tintRadius, yRadius: TipView.tintRadius
        ).fill()
    }
}

/// The Tip as SwiftUI places it in the Preview's place: one element for
/// VoiceOver, "Tip:", its title and its text, with Flick hidden. A Tip
/// changing is not announced, as one every 7 seconds would interrupt.
struct TipPane: View {
    let tip: ShownTip?
    let moves: Bool
    let pointer: PanelPointer?

    var body: some View {
        TipRepresentable(tip: tip, moves: moves, pointer: pointer)
            .allowsHitTesting(false)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(tip.map { "Tip: \($0.tip.title)" } ?? "")
            .accessibilityValue(tip?.tip.text ?? "")
            .accessibilityHidden(tip == nil)
    }
}

struct TipRepresentable: NSViewRepresentable {
    let tip: ShownTip?
    let moves: Bool
    let pointer: PanelPointer?

    func makeNSView(context: Context) -> TipView {
        TipView(frame: .zero)
    }

    func updateNSView(_ view: TipView, context: Context) {
        view.show(tip, moves: moves)
        if view.pointer !== pointer { view.pointer = pointer }
    }

    static func dismantleNSView(_ view: TipView, coordinator: ()) {
        view.show(nil, moves: false)
        if view.pointer?.watcher === view { view.pointer?.watcher = nil }
    }
}
