import AppKit
import XCTest

@testable import FerrolightKit

/// The Tip as the Preview draws it (ADR 0013, issue #196): Flick on a pale
/// Heat tint at the top, the title and text under it, the fade, and text
/// alone under Increase Contrast.
@MainActor
final class TipViewTests: XCTestCase {
    private let slash = Tip(
        title: "Narrow with /",
        text: "Type / to see every Scope. /app, /file, /clip and the rest search one kind of thing.",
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

    func testFlickStandsOnATintAtTheTopWithTheTitleAndTextUnderIt() {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()

        view.show(ShownTip(tip: slash, fadesIn: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()

        XCTAssertFalse(view.tintView.isHidden)
        XCTAssertEqual(view.tintView.frame, NSRect(x: 32, y: 16, width: 276, height: 196))
        XCTAssertEqual(view.flick.frame.size, NSSize(width: 176, height: 176))
        XCTAssertEqual(view.flick.frame.midX, view.tintView.frame.midX)
        XCTAssertEqual(view.flick.pose, FlickPose(for: .slash))
        XCTAssertEqual(view.title.stringValue, "Narrow with /")
        XCTAssertEqual(view.title.frame.minX, 32)
        XCTAssertEqual(view.title.frame.minY, 16 + 196 + 12)
        XCTAssertGreaterThan(view.text.frame.minY, view.title.frame.maxY)
        XCTAssertLessThanOrEqual(view.text.frame.maxY, 364, "the text fits in the Preview")
        // As the Tip shows: the tint at the top of the Preview and the title under it.
        XCTAssertEqual(view.convert(view.tintView.frame, from: view.stage).minY, 16)
        XCTAssertEqual(view.convert(view.title.frame, from: view.stage).minY, 16 + 196 + 12)
        // The text is never in Heat (ADR 0010).
        XCTAssertNotEqual(view.title.textColor, Heat.color)
        XCTAssertNotEqual(view.text.textColor, Heat.color)
        XCTAssertTrue(view.flick.isMoving)
        withExtendedLifetime(window) {}
    }

    func testUnderIncreaseContrastTheTipIsTextAloneInTheSystemsColours() {
        Heat.increasesContrast = { true }
        let (view, window) = makeTip(appearance: .darkAqua)

        view.show(ShownTip(tip: slash, fadesIn: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()

        XCTAssertTrue(view.tintView.isHidden)
        XCTAssertTrue(view.flick.isHidden)
        XCTAssertFalse(view.flick.isMoving)
        XCTAssertEqual(view.title.frame.minY, 16)
        XCTAssertEqual(view.title.frame.minX, 16)
        XCTAssertEqual(view.convert(view.title.frame, from: view.stage).minY, 16, "the title is at the top")
        XCTAssertEqual(view.title.textColor, .labelColor)
        XCTAssertEqual(view.text.textColor, .secondaryLabelColor)
        withExtendedLifetime(window) {}
    }

    func testATipTheTimerBroughtFadesInRisingAndOneShownOnOpeningIsThereAtOnce() throws {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()
        view.show(ShownTip(tip: slash, fadesIn: false, number: 1), moves: true)
        XCTAssertNil(view.stage.layer?.animation(forKey: "fadeIn"))

        let star = Tip(title: "It learns your picks", text: "Choose a Result once.", sign: .star)
        view.show(ShownTip(tip: star, fadesIn: true, number: 2), moves: true)

        let fade = try XCTUnwrap(view.stage.layer?.animation(forKey: "fadeIn") as? CAAnimationGroup)
        XCTAssertEqual(fade.duration, 0.6)
        let rise = try XCTUnwrap(
            fade.animations?.first { ($0 as? CABasicAnimation)?.keyPath == "transform.translation.y" }
                as? CABasicAnimation)
        XCTAssertEqual(rise.fromValue as? Double, 8)
        XCTAssertEqual(view.flick.pose, FlickPose(for: .star))
        // Redrawn with the same Tip, it does not fade again.
        view.stage.layer?.removeAllAnimations()
        view.show(ShownTip(tip: star, fadesIn: true, number: 2), moves: true)
        XCTAssertNil(view.stage.layer?.animation(forKey: "fadeIn"))
        withExtendedLifetime(window) {}
    }

    func testFlicksEyesFollowThePointerOnlyWhileItIsOverThePanelAndFlickMoves() {
        Heat.increasesContrast = { false }
        let (view, window) = makeTip()
        let pointer = PanelPointer()
        view.pointer = pointer
        view.show(ShownTip(tip: slash, fadesIn: false, number: 1), moves: true)
        view.layoutSubtreeIfNeeded()

        // Far to the left of Flick, level with its eyes.
        let eyes = view.flick.convert(
            NSPoint(x: view.flick.bounds.midX, y: view.flick.bounds.midY), to: nil)
        pointer.location = NSPoint(x: eyes.x - 300, y: eyes.y)

        XCTAssertLessThan(view.flick.pupilOffset.dx, -3.5)
        pointer.location = nil
        XCTAssertEqual(view.flick.pupilOffset, CGVector(dx: 0, dy: 0), "ahead once it leaves")

        // Still, as under Reduce Motion: the eyes stay ahead.
        view.show(ShownTip(tip: slash, fadesIn: false, number: 1), moves: false)
        pointer.location = NSPoint(x: eyes.x - 300, y: eyes.y)
        XCTAssertEqual(view.flick.pupilOffset, CGVector(dx: 0, dy: 0))
        XCTAssertFalse(view.flick.isMoving)
        withExtendedLifetime(window) {}
    }

    func testWithoutATipNothingShows() {
        let (view, window) = makeTip()
        view.show(ShownTip(tip: slash, fadesIn: false, number: 1), moves: true)

        view.show(nil, moves: false)

        XCTAssertTrue(view.stage.isHidden)
        XCTAssertFalse(view.flick.isMoving)
        withExtendedLifetime(window) {}
    }
}
