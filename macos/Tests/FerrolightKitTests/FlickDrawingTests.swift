import CoreGraphics
import XCTest

@testable import FerrolightKit

/// Flick, Ferrolight's character, as brand/tools/flick.py draws it for the Mac
/// (ADR 0013, issue #194): every part a path in a 200 × 200 box, y down.
final class FlickDrawingTests: XCTestCase {
    func testTheFlameRunsFromItsTipToItsRoundBaseAndIsFilledWithHeat() {
        let box = FlickDrawing.body.path.boundingBoxOfPath
        XCTAssertEqual(box.minX, 48, accuracy: 0.05)
        XCTAssertEqual(box.minY, 26, accuracy: 0.05)
        XCTAssertEqual(box.maxX, 152, accuracy: 0.05)
        XCTAssertEqual(box.maxY, 180, accuracy: 0.05)
        XCTAssertEqual(FlickDrawing.body.paint, .flame)
        XCTAssertEqual(FlickDrawing.flickerAnchor, CGPoint(x: 100, y: 180))
    }

    func testEachPartThatMovesIsItsOwnPath() {
        let rest = FlickDrawing.parts(face: .awake, arm: .rest, sign: nil).map(\.name)
        XCTAssertEqual(
            rest,
            ["shadow", "body", "highlight", "armLeft", "armRightRest", "cheeks",
             "eyeLeft", "eyeRight", "pupils", "glints", "mouth"])
        let asleep = FlickDrawing.parts(face: .asleep, arm: .rest, sign: nil).map(\.name)
        XCTAssertTrue(asleep.contains("zLarge") && asleep.contains("zSmall"))
        let clock = FlickDrawing.parts(face: .awake, arm: .raised, sign: .clock).map(\.name)
        XCTAssertTrue(clock.contains("armRightRaised"))
        XCTAssertEqual(Array(clock.suffix(4)), ["signCard", "clockFace", "clockHand", "clockShortHand"])
    }

    func testEverySignOfTheTipsIsDrawnInsideItsCard() {
        XCTAssertEqual(FlickDrawing.Sign.allCases.count, 12)
        let card = FlickDrawing.signCard.path.boundingBoxOfPath
        XCTAssertEqual(card.minX, 141, accuracy: 0.001)
        XCTAssertEqual(card.minY, 74, accuracy: 0.001)
        XCTAssertEqual(card.width, 44, accuracy: 0.001)
        XCTAssertEqual(card.height, 44, accuracy: 0.001)
        for sign in FlickDrawing.Sign.allCases {
            let parts = FlickDrawing.signParts(sign)
            XCTAssertFalse(parts.isEmpty, "\(sign)")
            for part in parts {
                let box = part.path.boundingBoxOfPath
                XCTAssertTrue(
                    box.minX >= card.minX && box.minY >= card.minY && box.maxX <= card.maxX
                        && box.maxY <= card.maxY,
                    "\(sign): \(part.name)")
            }
        }
    }

    func testThePupilsRestLowInTheEyesAndTurnUpTo4Points() {
        XCTAssertEqual(FlickDrawing.pupilsRest, [CGPoint(x: 84, y: 127), CGPoint(x: 116, y: 127)])
        XCTAssertEqual(FlickDrawing.pupilTravel, 4)
        let pupils = FlickDrawing.pupils.path.boundingBoxOfPath
        XCTAssertEqual(pupils.midY, 127, accuracy: 0.01)
        XCTAssertEqual(pupils.minX, 84 - 6.05, accuracy: 0.01)
    }

    func testTheRaisedArmTurnsAboutTheShoulderAndTheClocksHandAboutItsCentre() {
        XCTAssertEqual(FlickDrawing.waveAnchor, CGPoint(x: 148, y: 138))
        XCTAssertEqual(FlickDrawing.clockHandAnchor, CGPoint(x: 163, y: 96))
        let hand = FlickDrawing.clockHand.path.boundingBoxOfPath
        XCTAssertEqual(hand.midX, 163, accuracy: 0.001)
        XCTAssertEqual(hand.maxY, 96, accuracy: 0.001, "the hand starts at the clock's centre")
        XCTAssertEqual(hand.minY, 86, accuracy: 0.001)
    }

    /// Drawn into a bitmap, the parts land where the prototype has them: the
    /// white of the left eye, a pupil, the flame's Heat and the empty corner.
    func testThePartsDrawWhereThePrototypeHasThem() {
        let side = 200
        let context = CGContext(
            data: nil, width: side, height: side, bitsPerComponent: 8, bytesPerRow: side * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        // y down, as the paths are drawn.
        context.translateBy(x: 0, y: CGFloat(side))
        context.scaleBy(x: 1, y: -1)
        for part in FlickDrawing.parts(face: .awake, arm: .rest, sign: nil) {
            context.saveGState()
            context.setAlpha(part.opacity)
            context.addPath(part.path)
            switch part.paint {
            case let .fill(rgb):
                context.setFillColor(color(rgb))
                context.fillPath()
            case .flame, .heat:
                context.setFillColor(color(0xD9481F))
                context.fillPath()
            case let .stroke(rgb, width):
                context.setStrokeColor(color(rgb))
                context.setLineWidth(width)
                context.setLineCap(.round)
                context.strokePath()
            case let .filledAndStroked(fill, _, _):
                context.setFillColor(color(fill))
                context.fillPath()
            }
            context.restoreGState()
        }
        let data = context.data!.assumingMemoryBound(to: UInt8.self)
        func pixel(_ x: Int, _ y: Int) -> (UInt8, UInt8, UInt8, UInt8) {
            // The bitmap's first row is the top of the drawing.
            let i = (y * side + x) * 4
            return (data[i], data[i + 1], data[i + 2], data[i + 3])
        }
        XCTAssertEqual(pixel(78, 122).0, 255, "the white of the left eye")
        XCTAssertLessThan(pixel(84, 127).0, 40, "the left pupil")
        XCTAssertEqual(pixel(100, 165).0, 0xD9, "the flame")
        XCTAssertEqual(pixel(5, 5).3, 0, "the empty corner")
    }

    private func color(_ rgb: UInt32) -> CGColor {
        CGColor(
            srgbRed: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
            blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }
}
