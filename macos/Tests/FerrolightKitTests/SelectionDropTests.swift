import AppKit
import XCTest

@testable import FerrolightKit

/// The drop behind the Selected Result (ADR 0010): how its spring moves it
/// from one row to the next, how it stretches on the way, and when it jumps
/// instead.
@MainActor
final class SelectionDropTests: XCTestCase {
    // The spring, without a window.

    /// The drop's middle every hundredth of a second from `0` to `end`.
    private func positions(_ spring: DropSpring, until end: Double = 1) -> [CGFloat] {
        stride(from: 0.0, through: end, by: 0.01).map { spring.position(at: $0) }
    }

    func testTheSpringStartsWhereTheDropWasAndAtRest() {
        let spring = DropSpring(from: 22, to: 66)

        XCTAssertEqual(spring.position(at: 0), 22, accuracy: 0.001)
        XCTAssertEqual(spring.velocity(at: 0), 0, accuracy: 0.001)
        XCTAssertEqual(spring.stretch(at: 0), 0, accuracy: 0.001)
    }

    func testTheSpringSettlesOnTheNextRowWithinHalfASecond() {
        let spring = DropSpring(from: 22, to: 66)

        XCTAssertFalse(spring.isSettled(at: 0))
        XCTAssertFalse(spring.isSettled(at: 0.05))
        XCTAssertTrue(spring.isSettled(at: 0.5))
        XCTAssertEqual(spring.position(at: 0.5), 66, accuracy: 0.25)
    }

    func testTheSpringOvershootsTheRowSlightlyEitherWay() {
        let down = positions(DropSpring(from: 22, to: 66))
        let up = positions(DropSpring(from: 66, to: 22))

        let past = (down.max() ?? 0) - 66
        XCTAssertGreaterThan(past, 0.1, "it does not overshoot going down")
        XCTAssertLessThan(past, 2, "it overshoots too far going down")
        let before = 22 - (up.min() ?? 0)
        XCTAssertGreaterThan(before, 0.1, "it does not overshoot going up")
        XCTAssertLessThan(before, 2, "it overshoots too far going up")
    }

    func testTheDropStretchesSlightlyOnlyWhileItMoves() {
        let spring = DropSpring(from: 22, to: 66)
        let stretches = stride(from: 0.0, through: 1, by: 0.005).map { spring.stretch(at: $0) }

        let most = stretches.max() ?? 0
        XCTAssertGreaterThan(most, 2, "it does not stretch between rows")
        XCTAssertLessThanOrEqual(most, DropSpring.maxStretch)
        XCTAssertEqual(spring.stretch(at: 0.6), 0, accuracy: 0.1)
    }

    func testAFarJumpStretchesNoMoreThanTheMost() {
        let spring = DropSpring(from: 22, to: 22 + 7 * SearchView.rowHeight)
        let most = stride(from: 0.0, through: 1, by: 0.005).map { spring.stretch(at: $0) }.max()

        XCTAssertEqual(most ?? 0, DropSpring.maxStretch, accuracy: 0.001)
    }

    func testASpringStartedOnTheWayKeepsTheDropsSpeed() {
        let first = DropSpring(from: 22, to: 66)
        let midway = first.position(at: 0.04)
        let speed = first.velocity(at: 0.04)

        let second = DropSpring(from: midway, to: 110, velocity: speed)

        XCTAssertEqual(second.position(at: 0), midway, accuracy: 0.001)
        XCTAssertEqual(second.velocity(at: 0), speed, accuracy: 0.001)
        XCTAssertTrue(second.isSettled(at: 1))
        XCTAssertEqual(second.position(at: 1), 110, accuracy: 0.25)
    }

    // The drop as a view.

    private let first = NSRect(x: 8, y: 2, width: 664, height: 40)
    private let second = NSRect(x: 8, y: 46, width: 664, height: 40)

    private func makeDrop(reducesMotion: Bool = false, at time: CFTimeInterval = 100)
        -> SelectionDrop
    {
        let drop = SelectionDrop(frame: .zero)
        drop.reducesMotion = { reducesMotion }
        drop.now = { time }
        return drop
    }

    func testTheDropRestsOnARowAtOnceTheFirstTimeAndHidesWithNoRow() {
        let drop = makeDrop()

        drop.rest(on: first, animated: true)
        XCTAssertEqual(drop.frame, first)
        XCTAssertFalse(drop.isHidden)
        XCTAssertFalse(drop.isMoving)

        drop.rest(on: nil, animated: true)
        XCTAssertTrue(drop.isHidden)

        drop.rest(on: second, animated: true)
        XCTAssertEqual(drop.frame, second, "it slid in from where it was hidden")
        XCTAssertFalse(drop.isMoving)
    }

    func testTheDropSlidesToTheNextRowAndStretchesOnTheWay() {
        let drop = makeDrop()
        drop.rest(on: first, animated: false)

        drop.rest(on: second, animated: true)
        XCTAssertTrue(drop.isMoving)
        XCTAssertEqual(drop.frame, first, "it left its row before its first frame")

        drop.step(at: 100.04)
        XCTAssertGreaterThan(drop.frame.midY, first.midY)
        XCTAssertLessThan(drop.frame.midY, second.midY + 2)
        XCTAssertGreaterThan(drop.frame.height, first.height, "it does not stretch")
        XCTAssertEqual(drop.frame.minX, first.minX)
        XCTAssertEqual(drop.frame.width, first.width)

        drop.step(at: 101)
        XCTAssertFalse(drop.isMoving)
        XCTAssertEqual(drop.frame, second)
    }

    func testUnderReduceMotionTheDropJumpsWithNoMotion() {
        let drop = makeDrop(reducesMotion: true)
        drop.rest(on: first, animated: false)

        drop.rest(on: second, animated: true)

        XCTAssertFalse(drop.isMoving)
        XCTAssertEqual(drop.frame, second)
    }

    func testUnderIncreaseContrastTheDropJumpsAsTheSystemSelectionDoes() {
        let setting = Heat.increasesContrast
        Heat.increasesContrast = { true }
        defer { Heat.increasesContrast = setting }
        let drop = makeDrop()
        drop.rest(on: first, animated: false)

        drop.rest(on: second, animated: true)

        XCTAssertFalse(drop.isMoving)
        XCTAssertEqual(drop.frame, second)
    }

    func testTheDropIsDrawnAsACapsule() throws {
        let drop = makeDrop()
        drop.rest(on: first, animated: false)
        let bitmap = try XCTUnwrap(drop.bitmapImageRepForCachingDisplay(in: drop.bounds))
        drop.cacheDisplay(in: drop.bounds, to: bitmap)
        let scale = CGFloat(bitmap.pixelsWide) / drop.bounds.width
        func alpha(_ x: CGFloat, _ y: CGFloat) -> CGFloat {
            bitmap.colorAt(x: Int(x * scale), y: Int(y * scale))?.alphaComponent ?? 0
        }

        // 4 pt in from a corner is 22.6 pt from its end's centre, outside a
        // 20 pt round end; a corner tighter than a capsule's covers it.
        XCTAssertEqual(alpha(4, 4), 0, "the corner is not round enough")
        XCTAssertEqual(alpha(660, 36), 0, "the corner is not round enough")
        XCTAssertGreaterThan(alpha(332, 20), 0, "the drop is not drawn")
    }

    func testTheDropTakesNoClickAndIsNotReadAloud() {
        let drop = makeDrop()
        drop.rest(on: first, animated: false)

        XCTAssertNil(drop.hitTest(NSPoint(x: first.midX, y: first.midY)))
        XCTAssertFalse(drop.isAccessibilityElement())
    }
}
