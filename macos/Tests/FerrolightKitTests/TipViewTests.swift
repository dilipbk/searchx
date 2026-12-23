import AppKit
import XCTest

@testable import FerrolightKit

/// The Tip as the Preview draws it (ADR 0013, issues #196 and #208): Flick in
/// a soft glow at the top, the title and text under it, the change of Tip in
/// motion, and text alone under Increase Contrast.
@MainActor
final class TipViewTests: XCTestCase {
    private let slash = Tip(
        title: "Narrow with /",
        text: "Type / to see what you can search alone, then press Tab. Typing clip, app or file works too.",
        sign: .slash)

    override func tearDown() {
        Heat.increasesContrast = { NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast }
        super.tearDown()
    }

    /// A Tip as wide as the Preview, less its separator, in a window never shown.
    private func makeTip(appearance: NSAppearance.Name = .aqua) -> (TipView, NSWindow) {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 340, height: 364), styleMask: [.borderless],
            backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: appearance)
        let tip = TipView(frame: NSRect(x: 0, y: 0, width: 340, height: 364))
        window.contentView = tip
        return (tip, window)
    }

    func testFlickStandsInAGlowAtTheTopWithTheTitleAndTextUnderIt() {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()

        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()

        // Measured in the Tip's own coordinates, from its top.
        func place(_ part: NSView) -> NSRect { view.convert(part.bounds, from: part) }
        XCTAssertFalse(view.glowView.isHidden)
        XCTAssertEqual(place(view.glowView), NSRect(x: 32, y: 16, width: 276, height: 196))
        XCTAssertEqual(place(view.flick).size, NSSize(width: 176, height: 176))
        XCTAssertEqual(place(view.flick).midX, place(view.glowView).midX)
        XCTAssertEqual(place(view.flick).midY, place(view.glowView).midY)
        XCTAssertEqual(view.flick.pose, FlickPose(for: .slash))
        XCTAssertEqual(view.title.stringValue, "Narrow with /")
        XCTAssertEqual(place(view.title).minX, 32)
        XCTAssertEqual(place(view.title).minY, 16 + 196 + 12, "the title is under the glow")
        XCTAssertGreaterThan(place(view.text).minY, place(view.title).maxY, "the text under the title")
        XCTAssertLessThanOrEqual(place(view.text).maxY, 364, "the text fits in the Preview")
        // The text is never in Heat (ADR 0010).
        XCTAssertNotEqual(view.title.textColor, Heat.color)
        XCTAssertNotEqual(view.text.textColor, Heat.color)
        XCTAssertTrue(view.flick.isMoving)
        withExtendedLifetime(window) {}
    }

    func testUnderIncreaseContrastTheTipIsTextAloneInTheSystemsColours() {
        Heat.increasesContrast = { true }
        let (view, window) = makeTip(appearance: .darkAqua)

        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()

        XCTAssertTrue(view.glowView.isHidden)
        XCTAssertTrue(view.flick.isHidden)
        XCTAssertFalse(view.flick.isMoving)
        let title = view.convert(view.title.bounds, from: view.title)
        XCTAssertEqual(title.minY, 16, "the text alone, from the top")
        XCTAssertEqual(title.minX, 16)
        XCTAssertEqual(view.title.textColor, .labelColor)
        XCTAssertEqual(view.text.textColor, .secondaryLabelColor)
        withExtendedLifetime(window) {}
    }

    func testATipTheTimerBroughtChangesByFlicksArmWhileTheWordsCrossFade() throws {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()
        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()
        XCTAssertNil(view.flick.animationKeys["arm"], "the first Tip is there at once")
        XCTAssertTrue(view.leavingWords.isEmpty)

        let star = Tip(title: "It learns your picks", text: "Choose a Result once.", sign: .star)
        view.show(ShownTip(tip: star, changesInMotion: true, number: 2), moves: true)

        // The new Tip is what the views hold at once; only the motion runs on.
        XCTAssertEqual(view.flick.pose, FlickPose(for: .star))
        XCTAssertEqual(view.title.stringValue, "It learns your picks")
        XCTAssertEqual(view.flick.animationKeys["arm"], ["raise"])
        XCTAssertEqual(view.flick.leaving.count, 2, "the old arm with its sign, and the old face")
        // Nothing fades in or rises as a whole.
        XCTAssertNil(view.stage.layer?.animationKeys())
        XCTAssertEqual(view.leavingWords.count, 2, "a copy of the old title and of the old text")
        let fadingOut = try XCTUnwrap(
            view.leavingWords[0].layer?.animation(forKey: "wordsOut") as? CAKeyframeAnimation)
        XCTAssertEqual(fadingOut.duration, 0.16, accuracy: 0.001)
        XCTAssertEqual(view.leavingWords[0].layer?.opacity, 0)
        let fadingIn = try XCTUnwrap(view.title.layer?.animation(forKey: "wordsIn") as? CAKeyframeAnimation)
        XCTAssertEqual(fadingIn.duration, 0.24 + 0.16, accuracy: 0.001, "in once the old sign is down")

        // Redrawn with the same Tip, nothing starts again.
        view.title.layer?.removeAllAnimations()
        view.show(ShownTip(tip: star, changesInMotion: true, number: 2), moves: true)
        XCTAssertNil(view.title.layer?.animation(forKey: "wordsIn"))
        withExtendedLifetime(window) {}
    }

    func testWithoutMotionTheNextTipIsThereAtOnce() {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()
        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: false)
        view.layoutSubtreeIfNeeded()

        let star = Tip(title: "It learns your picks", text: "Choose a Result once.", sign: .star)
        view.show(ShownTip(tip: star, changesInMotion: true, number: 2), moves: false)

        XCTAssertEqual(view.flick.pose, FlickPose(for: .star))
        XCTAssertEqual(view.flick.animationKeys, [:])
        XCTAssertTrue(view.flick.leaving.isEmpty)
        XCTAssertTrue(view.leavingWords.isEmpty)
        XCTAssertNil(view.title.layer?.animation(forKey: "wordsIn"))
        withExtendedLifetime(window) {}
    }

    func testTheGlowFadesToNothingAtItsEdgeAndIsStrongestAtItsCentre() throws {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip(appearance: .darkAqua)
        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: false)
        view.layoutSubtreeIfNeeded()

        let glow = view.glowView
        let picture = try XCTUnwrap(glow.bitmapImageRepForCachingDisplay(in: glow.bounds))
        glow.cacheDisplay(in: glow.bounds, to: picture)
        func alpha(_ x: CGFloat, _ y: CGFloat) -> CGFloat {
            // The bitmap's rows run down, as the glow's own y does.
            picture.colorAt(x: Int(x * CGFloat(picture.pixelsWide)), y: Int(y * CGFloat(picture.pixelsHigh)))?
                .alphaComponent ?? -1
        }
        XCTAssertGreaterThan(alpha(0.5, 0.56), 0.2, "Molten at about a quarter at the centre")
        XCTAssertEqual(alpha(0.01, 0.01), 0, accuracy: 0.01, "nothing in the corners: no box to see")
        XCTAssertEqual(alpha(0.5, 0.99), 0, accuracy: 0.02, "nothing at its foot")
        XCTAssertGreaterThan(alpha(0.5, 0.56), alpha(0.5, 0.3), "fading out from the centre")
        withExtendedLifetime(window) {}
    }

    func testFlicksEyesFollowThePointerOnlyWhileItIsOverThePanelAndFlickMoves() {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()
        let pointer = PanelPointer()
        view.pointer = pointer
        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()

        // Far to the left of Flick, level with its eyes.
        let eyes = view.flick.convert(
            NSPoint(x: view.flick.bounds.midX, y: view.flick.bounds.midY), to: nil)
        pointer.location = NSPoint(x: eyes.x - 300, y: eyes.y)

        XCTAssertLessThan(view.flick.pupilOffset.dx, -3.5)
        pointer.location = nil
        XCTAssertEqual(view.flick.pupilOffset, CGVector(dx: 0, dy: 0), "ahead once it leaves")

        // Still, as under Reduce Motion: the eyes stay ahead.
        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: false)
        pointer.location = NSPoint(x: eyes.x - 300, y: eyes.y)
        XCTAssertEqual(view.flick.pupilOffset, CGVector(dx: 0, dy: 0))
        XCTAssertFalse(view.flick.isMoving)
        withExtendedLifetime(window) {}
    }

    func testWithoutATipNothingShows() {
        let (view, window) = makeTip()
        view.show(ShownTip(tip: slash, changesInMotion: false, number: 1), moves: true)

        view.show(nil, moves: false)

        XCTAssertTrue(view.stage.isHidden)
        XCTAssertFalse(view.flick.isMoving)
        withExtendedLifetime(window) {}
    }
}
