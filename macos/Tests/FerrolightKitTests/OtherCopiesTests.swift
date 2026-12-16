import XCTest

@testable import FerrolightKit

/// Which other copies of Ferrolight the one just opened asks to quit (#186).
final class OtherCopiesTests: XCTestCase {
    private func copy(
        _ processID: pid_t, started: TimeInterval, _ arguments: [String] = ["Ferrolight"]
    ) -> OtherCopies.Copy {
        OtherCopies.Copy(processID: processID, started: started, arguments: arguments)
    }

    func testACopyThatStartedEarlierIsAskedToQuit() {
        let old = copy(10, started: 100)
        XCTAssertEqual(OtherCopies.toQuit([old], for: copy(20, started: 200)), [old])
    }

    func testOfTwoOpenedTogetherOnlyTheEarlierQuits() {
        let first = copy(20, started: 100.1)
        let second = copy(10, started: 100.2)
        XCTAssertEqual(OtherCopies.toQuit([second], for: first), [])
        XCTAssertEqual(OtherCopies.toQuit([first], for: second), [first])
    }

    func testOfTwoStartedAtTheSameMomentExactlyOneQuits() {
        let one = copy(10, started: 100)
        let other = copy(20, started: 100)
        XCTAssertEqual(OtherCopies.toQuit([other], for: one), [])
        XCTAssertEqual(OtherCopies.toQuit([one], for: other), [one])
    }

    func testACopyNeverAsksItself() {
        let me = copy(10, started: 100)
        XCTAssertEqual(OtherCopies.toQuit([me], for: me), [])
    }

    func testRunsThatOnlyCheckOrMeasureAreLeftAlone() {
        let check = copy(10, started: 100, ["Ferrolight", "--self-check"])
        let measure = copy(11, started: 100, ["Ferrolight", "--measure", "--quick"])
        let old = copy(12, started: 100, ["Ferrolight", "-NSDocumentRevisionsDebugMode", "YES"])
        XCTAssertEqual(
            OtherCopies.toQuit([check, measure, old], for: copy(20, started: 200)), [old])
    }

    func testReadsThisProcessFromTheKernel() throws {
        let me = try XCTUnwrap(OtherCopies.Copy(processID: getpid()))
        XCTAssertEqual(me.arguments, CommandLine.arguments)
        XCTAssertLessThanOrEqual(me.started, Date().timeIntervalSince1970)
        XCTAssertGreaterThan(me.started, Date().timeIntervalSince1970 - 24 * 3600)
    }

    func testAProcessThatHasEndedIsNotRead() {
        XCTAssertNil(OtherCopies.Copy(processID: pid_t.max))
    }
}
