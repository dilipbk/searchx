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

/// The Tip in the Preview's place (ADR 0013): Flick in a soft glow of Heat at
/// the top, and the title and text under it, never in Heat. For a Tip the
/// timer brings, Flick lowers the old sign and raises the new one while the
/// words cross-fade. Under Increase Contrast there is no Flick and no glow:
/// the text alone, in the system's colours.
///
/// The SwiftUI view around it makes it one element for VoiceOver.
final class TipView: NSView {
    static let padding = Tokens.Panel.previewPadding
    static let glowSize = CGSize(width: 276, height: 196)
    static let flickSide: CGFloat = 176
    /// The space between the glow and the title, and the title and the text.
    static let glowGap = Tokens.Panel.previewGap
    static let textGap = Tokens.Panel.paragraphGap

    /// Everything the Tip shows. Flipped, as the layout places it from the
    /// top down.
    let stage: NSView = TipStage()
    let glowView = TipGlow()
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
        stage.addSubview(glowView)
        stage.addSubview(flick)
        for label in [title, text] {
            label.isSelectable = false
            label.drawsBackground = false
            label.isBordered = false
            label.setAccessibilityElement(false)
            stage.addSubview(label)
        }
        title.font = .systemFont(ofSize: Tokens.Font.body, weight: Tokens.Weight.emphasis)
        text.font = .systemFont(ofSize: Tokens.Font.secondary)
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

    /// Shows `tip`, with Flick moving if `moves`. A Tip the timer brings
    /// while Flick moves changes in motion: Flick lowers the old sign and
    /// raises the new one, and the words cross-fade. Otherwise it is there
    /// at once.
    func show(_ tip: ShownTip?, moves: Bool) {
        let changed = tip?.number != shown?.number
        let wasShown = shown != nil && !stage.isHidden
        shown = tip
        self.moves = moves
        flick.isMoving = moves && showsFlick
        if changed, let tip {
            let pose = FlickPose(for: tip.tip.sign)
            if tip.changesInMotion, moves, wasShown, window != nil {
                crossFadeWords(swap: showsFlick ? FlickMotion.swapTime(from: flick.pose) : 0)
                flick.change(to: pose)
            } else {
                flick.pose = pose
            }
            title.stringValue = tip.tip.title
            text.stringValue = tip.tip.text
            needsLayout = true
        }
        stage.isHidden = tip == nil
        pointerMoved()
    }

    /// Whether Flick and its glow are drawn: not under Increase Contrast.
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

    /// Copies of the old words while they fade out, over the new ones.
    private(set) var leavingWords: [NSView] = []

    /// The old words fade out while the new ones, once the old sign is down
    /// at `swap`, fade in. The labels take the new words at once; a copy of
    /// each old one fades out over them.
    private func crossFadeWords(swap: Double) {
        for copy in leavingWords { copy.removeFromSuperview() }
        let fade = FlickDrawing.Motion.wordsFade
        let going = [title, text].compactMap { label -> NSView? in
            guard label.frame.width > 0, label.frame.height > 0,
                let picture = label.bitmapImageRepForCachingDisplay(in: label.bounds)
            else { return nil }
            label.cacheDisplay(in: label.bounds, to: picture)
            let image = NSImage(size: label.bounds.size)
            image.addRepresentation(picture)
            let copy = NSImageView(frame: label.frame)
            copy.image = image
            copy.imageScaling = .scaleNone
            copy.setAccessibilityElement(false)
            copy.wantsLayer = true
            stage.addSubview(copy)
            return copy
        }
        leavingWords = going
        CATransaction.begin()
        CATransaction.setCompletionBlock {
            for copy in going { copy.removeFromSuperview() }
        }
        for copy in going {
            copy.layer?.opacity = 0
            copy.layer?.add(FlickMotion.fade(from: 1, to: 0, start: 0, length: fade), forKey: "wordsOut")
        }
        for label in [title, text] {
            label.wantsLayer = true
            label.layer?.add(FlickMotion.fade(from: 0, to: 1, start: swap, length: fade), forKey: "wordsIn")
        }
        CATransaction.commit()
    }

    override func layout() {
        super.layout()
        stage.frame = bounds
        let flickShown = showsFlick
        glowView.isHidden = !flickShown
        flick.isHidden = !flickShown
        var y = Self.padding
        var left = Self.padding
        var width = max(bounds.width - 2 * Self.padding, 0)
        if flickShown {
            let glowWidth = min(Self.glowSize.width, width)
            let glow = NSRect(
                x: ((bounds.width - glowWidth) / 2).rounded(), y: y, width: glowWidth,
                height: Self.glowSize.height)
            glowView.frame = glow
            let side = min(Self.flickSide, glow.width - 20, glow.height - 20)
            flick.frame = NSRect(
                x: glow.midX - side / 2, y: glow.midY - side / 2, width: side, height: side)
            left = glow.minX
            width = glow.width
            y = glow.maxY + Self.glowGap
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
        glowView.needsDisplay = true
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

/// The soft glow of Heat behind Flick (ADR 0013), like light from the flame:
/// an ellipse filling the view, its centre a little below the middle, Molten
/// there, Ember at 55% of the way out and nothing at its edge, so it has no
/// edge to see. brand/tools/flick.py draws the same glow for the previews.
final class TipGlow: NSView {
    /// How far down the view the glow's centre is.
    static let centreY: CGFloat = 0.56
    /// How strong Molten is at the centre, and Ember at 55% of the way out.
    static func strength(dark: Bool) -> (centre: CGFloat, middle: CGFloat) {
        let glow = dark
            ? (Tokens.Opacity.Glow.Dark.centre, Tokens.Opacity.Glow.Dark.middle)
            : (Tokens.Opacity.Glow.Light.centre, Tokens.Opacity.Glow.Light.middle)
        return (CGFloat(glow.0), CGFloat(glow.1))
    }

    override var isOpaque: Bool { false }
    override var isFlipped: Bool { true }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("TipGlow is not loaded from a nib")
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext, bounds.width > 0 else { return }
        let strength = Self.strength(dark: TipView.isDark(effectiveAppearance))
        let molten = FlickPainter.color(FlickPainter.molten)
        let ember = FlickPainter.color(FlickPainter.ember)
        guard
            let gradient = CGGradient(
                colorsSpace: CGColorSpace(name: CGColorSpace.sRGB),
                colors: [
                    molten.copy(alpha: strength.centre)!, ember.copy(alpha: strength.middle)!,
                    ember.copy(alpha: 0)!,
                ] as CFArray, locations: [0, 0.55, 1])
        else { return }
        // The ellipse reaches the sides and the nearer of the top and bottom.
        let centre = CGPoint(x: bounds.midX, y: bounds.height * Self.centreY)
        let across = bounds.width / 2
        let down = min(centre.y, bounds.height - centre.y)
        context.saveGState()
        context.translateBy(x: centre.x, y: centre.y)
        context.scaleBy(x: 1, y: down / across)
        context.drawRadialGradient(
            gradient, startCenter: .zero, startRadius: 0, endCenter: .zero, endRadius: across, options: [])
        context.restoreGState()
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
