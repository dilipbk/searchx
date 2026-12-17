import AppKit
import XCTest

@testable import FerrolightKit

/// Flick as Core Animation draws and moves it (ADR 0013, issue #196): the
/// pose for each Tip's sign, the motion on each part, and its eyes on the
/// pointer.
@MainActor
final class FlickViewTests: XCTestCase {
    /// A Flick 200 points square, so that the view's points are the box's,
    /// in a window that is never shown.
    private func makeFlick() -> (FlickView, NSWindow) {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 200), styleMask: [.borderless],
            backing: .buffered, defer: false)
        let flick = FlickView(frame: NSRect(x: 0, y: 0, width: 200, height: 200))
        window.contentView = flick
        flick.layoutSubtreeIfNeeded()
        return (flick, window)
    }

    func testFlickSleepsForTheCommandsTipBeamsWithTheStarAndHoldsUpEveryOtherSign() {
        XCTAssertEqual(FlickPose(for: .none), FlickPose(face: .asleep, arm: .rest, sign: nil))
        XCTAssertEqual(FlickPose(for: .star), FlickPose(face: .beaming, arm: .raised, sign: .star))
        XCTAssertEqual(FlickPose(for: .slash), FlickPose(face: .awake, arm: .raised, sign: .slash))
        for sign in Tip.Sign.allCases where sign != .none && sign != .star {
            let pose = FlickPose(for: sign)
            XCTAssertEqual(pose.face, .awake, "\(sign)")
            XCTAssertEqual(pose.arm, .raised, "\(sign)")
            XCTAssertEqual(pose.sign.map { "\($0)" }, "\(sign)")
        }
    }

    func testThePupilsTurnUpTo4PointsTowardsThePointerAndLookAheadWithoutOne() {
        XCTAssertEqual(FlickMotion.pupilOffset(lookingAt: nil), CGVector(dx: 0, dy: 0))
        let right = FlickMotion.pupilOffset(lookingAt: CGPoint(x: 400, y: 127))
        XCTAssertEqual(right.dx, 4, accuracy: 0.001)
        XCTAssertEqual(right.dy, 0, accuracy: 0.001)
        // Up and to the left, y down.
        let upLeft = FlickMotion.pupilOffset(lookingAt: CGPoint(x: -200, y: -173))
        XCTAssertEqual((upLeft.dx * upLeft.dx + upLeft.dy * upLeft.dy).squareRoot(), 4, accuracy: 0.001)
        XCTAssertLessThan(upLeft.dx, 0)
        XCTAssertLessThan(upLeft.dy, 0)
        let near = FlickMotion.pupilOffset(lookingAt: CGPoint(x: 115, y: 127))
        XCTAssertEqual(near.dx, 1, accuracy: 0.001, "a pointer near the eyes turns them less")
    }

    func testTheMotionIsADR0013sTable() throws {
        let breathing = try XCTUnwrap(FlickMotion.breathing() as? CABasicAnimation)
        XCTAssertEqual(breathing.toValue as? Double, -5, "rises 5 points, y down")
        XCTAssertEqual(breathing.duration * 2, 3.2, accuracy: 0.001)
        XCTAssertTrue(breathing.autoreverses)

        let flicker = FlickMotion.flickerTransform
        XCTAssertEqual(flicker.m11, 0.98, accuracy: 0.0001, "narrows 2%")
        XCTAssertEqual(flicker.m22, 1.04, accuracy: 0.0001, "stretches 4%")
        XCTAssertLessThan(flicker.m21, 0, "its tip, above the base, leans right")
        XCTAssertEqual(FlickMotion.flicker().duration * 2, 1.7, accuracy: 0.001)

        let blink = try XCTUnwrap(FlickMotion.blink() as? CAKeyframeAnimation)
        XCTAssertEqual(blink.duration, 4.6)
        // Core Animation hands the values back as NSNumbers, which `as? [Double]` does not take.
        XCTAssertEqual(
            blink.values?.compactMap { ($0 as? NSNumber)?.doubleValue }, [1, 1, 0.1, 1],
            "values: \(String(describing: blink.values))")
        let closing = try XCTUnwrap(blink.keyTimes).map(\.doubleValue)
        XCTAssertEqual((closing[3] - closing[1]) * 4.6, 0.32, accuracy: 0.01, "closing and opening again")

        XCTAssertEqual(FlickMotion.clockHand().duration, 6)
        XCTAssertEqual(FlickDrawing.Motion.signLowerDegrees, 99)
        XCTAssertEqual(FlickDrawing.Motion.signLower, 0.24)
        XCTAssertEqual(FlickDrawing.Motion.signRaise, 0.38)
        XCTAssertEqual(FlickDrawing.Motion.wordsFade, 0.16)
        XCTAssertEqual(FlickDrawing.Motion.tipPeriod, 7)
        let first = FlickMotion.zDrift(behind: false)
        let second = FlickMotion.zDrift(behind: true)
        XCTAssertEqual(first.duration, 2.6)
        XCTAssertEqual(second.timeOffset, 1.3)
        XCTAssertEqual(first.repeatCount, .infinity)
    }

    func testFlickMovesOnlyWhileToldToAndInAWindow() {
        let (flick, window) = makeFlick()
        flick.pose = FlickPose(for: .clock)
        XCTAssertEqual(flick.animationKeys, [:], "still until told to move")

        flick.isMoving = true

        let keys = flick.animationKeys
        XCTAssertEqual(keys["figure"], ["breathing"])
        XCTAssertEqual(keys["body"], ["flicker"])
        XCTAssertEqual(keys["highlight"], ["flicker"])
        XCTAssertEqual(keys["eyes"], ["blink"])
        XCTAssertEqual(keys["clockHand"], ["turn"])

        flick.isMoving = false
        XCTAssertEqual(flick.animationKeys, [:])

        flick.isMoving = true
        window.contentView = nil
        XCTAssertEqual(flick.animationKeys, [:], "nothing moves out of a window")
    }

    func testAsleepTheZsDriftAndNoEyeBlinks() {
        let (flick, window) = makeFlick()
        flick.pose = FlickPose(for: .none)

        flick.isMoving = true

        let keys = flick.animationKeys
        XCTAssertEqual(keys["zLarge"], ["drift"])
        XCTAssertEqual(keys["zSmall"], ["drift"])
        XCTAssertNil(keys["eyes"])
        XCTAssertNil(keys["clockHand"])
        withExtendedLifetime(window) {}
    }

    func testChangingTipFlickLowersTheOldSignAndRaisesTheNewOneOvershooting() throws {
        let (flick, window) = makeFlick()
        flick.pose = FlickPose(for: .slash)
        flick.isMoving = true

        flick.change(to: FlickPose(for: .percent))

        XCTAssertEqual(flick.pose, FlickPose(for: .percent), "the new pose is there at once")
        XCTAssertEqual(flick.animationKeys["figure"], ["breathing"], "the breathing goes on")
        // The old arm turns down about the shoulder, clockwise as seen, and is
        // gone when it is down; its sign fades on the way.
        XCTAssertEqual(flick.leaving.count, 1, "the same face stays")
        let old = flick.leaving[0]
        XCTAssertEqual(old.opacity, 0)
        let lower = try XCTUnwrap(old.animation(forKey: "lower") as? CAAnimationGroup)
        XCTAssertEqual(lower.duration, 0.24, accuracy: 0.001)
        let turn = try XCTUnwrap(lower.animations?.first as? CABasicAnimation)
        XCTAssertEqual(turn.keyPath, "transform.rotation.z")
        XCTAssertEqual(turn.toValue as? Double ?? 0, 99 * .pi / 180, accuracy: 0.0001)
        XCTAssertEqual(old.anchorPoint, CGPoint(x: 148.0 / 200, y: 138.0 / 200), "about the shoulder")
        // The new one comes up from there once the old is down, past upright
        // a little before it settles.
        let raise = try XCTUnwrap(flick.arm.animation(forKey: "raise") as? CAAnimationGroup)
        XCTAssertEqual(raise.duration, 0.24 + 0.38, accuracy: 0.001)
        let up = try XCTUnwrap(raise.animations?.first as? CAKeyframeAnimation)
        XCTAssertEqual(up.values?.compactMap { ($0 as? NSNumber)?.doubleValue }.last, 0)
        var point: [Float] = [0, 0]
        up.timingFunctions?.last?.getControlPoint(at: 1, values: &point)
        XCTAssertGreaterThan(point[1], 1, "it overshoots")
        XCTAssertNotNil(flick.sign?.animation(forKey: "fade"), "the new sign fades in")
        XCTAssertNil(flick.animationKeys["face"])
        withExtendedLifetime(window) {}
    }

    func testFlickPutsItsArmDownToSleepAndRaisesItAtOnceOnWaking() throws {
        let (flick, window) = makeFlick()
        flick.pose = FlickPose(for: .slash)
        flick.isMoving = true

        flick.change(to: FlickPose(for: .none))

        XCTAssertEqual(flick.leaving.count, 2, "the old arm and the old face")
        XCTAssertEqual(flick.animationKeys["arm"], ["appear"], "the arm at rest once the sign is down")
        XCTAssertEqual(flick.animationKeys["face"], ["fade"])
        XCTAssertEqual(flick.animationKeys["zLarge"], ["drift"])

        flick.change(to: FlickPose(for: .star))

        let raise = try XCTUnwrap(flick.arm.animation(forKey: "raise") as? CAAnimationGroup)
        XCTAssertEqual(raise.duration, 0.38, accuracy: 0.001, "no sign to lower first")
        XCTAssertEqual(flick.leaving.count, 1, "only the sleeping face fades")
        withExtendedLifetime(window) {}
    }

    func testStillFlickChangesPoseAtOnce() {
        let (flick, window) = makeFlick()
        flick.pose = FlickPose(for: .slash)

        flick.change(to: FlickPose(for: .percent))

        XCTAssertEqual(flick.pose, FlickPose(for: .percent))
        XCTAssertEqual(flick.animationKeys, [:])
        XCTAssertTrue(flick.leaving.isEmpty)
        withExtendedLifetime(window) {}
    }

    func testThePupilsLookAtAPointInTheView() {
        let (flick, window) = makeFlick()
        // The view is not flipped: 73 points up from its foot is 127 down from its top.
        flick.look(at: CGPoint(x: 190, y: 73))

        XCTAssertEqual(flick.pupilOffset.dx, 4, accuracy: 0.01)
        XCTAssertEqual(flick.pupilOffset.dy, 0, accuracy: 0.01)
        flick.look(at: nil)
        XCTAssertEqual(flick.pupilOffset, CGVector(dx: 0, dy: 0))
        withExtendedLifetime(window) {}
    }

    /// Drawn as the screenshots draw it, the parts land where the drawing
    /// has them, the right way up.
    func testFlickDrawsTheRightWayUp() throws {
        let (flick, window) = makeFlick()
        flick.pose = FlickPose(face: .awake, arm: .rest, sign: nil)
        flick.layoutSubtreeIfNeeded()
        let bitmap = try XCTUnwrap(flick.bitmapImageRepForCachingDisplay(in: flick.bounds))
        flick.cacheDisplay(in: flick.bounds, to: bitmap)

        // colorAt counts rows from the top.
        func pixel(_ x: Int, _ y: Int) throws -> NSColor {
            let scale = bitmap.pixelsWide / 200
            return try XCTUnwrap(
                bitmap.colorAt(x: x * scale, y: y * scale)?.usingColorSpace(.sRGB))
        }
        XCTAssertGreaterThan(try pixel(78, 120).redComponent, 0.95, "the white of the left eye")
        XCTAssertGreaterThan(try pixel(78, 120).blueComponent, 0.95, "the white of the left eye")
        XCTAssertLessThan(try pixel(84, 127).redComponent, 0.2, "the left pupil")
        XCTAssertGreaterThan(try pixel(100, 165).redComponent, 0.7, "the flame")
        XCTAssertLessThan(try pixel(100, 165).blueComponent, 0.3, "the flame")
        XCTAssertEqual(try pixel(5, 5).alphaComponent, 0, accuracy: 0.01, "the empty corner")
        withExtendedLifetime(window) {}
    }
}
