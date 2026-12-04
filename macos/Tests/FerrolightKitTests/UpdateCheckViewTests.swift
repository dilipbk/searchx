import AppKit
import XCTest

@testable import FerrolightKit

/// What the "Check for Updates…" window says in each state, and what its
/// buttons do.
@MainActor
final class UpdateCheckViewTests: XCTestCase {
    private typealias Content = UpdateCheckView.Content

    func testWhileCheckingItSaysSoAndOffersOnlyToCancel() {
        let content = Content(.checking, current: "0.1.0")

        XCTAssertEqual(content.symbol, .progress)
        XCTAssertEqual(content.title, "Checking for updates…")
        XCTAssertNil(content.secondary)
        XCTAssertEqual(content.primary.title, "Cancel")
        XCTAssertEqual(content.primary.action, .close)
    }

    func testUpToDateNamesTheVersionYouHave() {
        let same = Content(.finished(.upToDate(latest: "0.2.0")), current: "0.2.0")
        XCTAssertEqual(same.title, "Ferrolight is up to date")
        XCTAssertEqual(
            same.detail, "You have version 0.2.0, and no newer version has been released.")
        XCTAssertEqual(same.primary.title, "OK")

        let ahead = Content(.finished(.upToDate(latest: "0.2.0")), current: "0.3.0-dev")
        XCTAssertEqual(ahead.detail, "You have version 0.3.0-dev. The newest release is 0.2.0.")

        let unknown = Content(.finished(.upToDate(latest: nil)), current: "0.2.0")
        XCTAssertEqual(
            unknown.detail, "You have version 0.2.0, and no newer version has been released.")
    }

    func testANewerVersionOffersItsReleasePageAndNoInstall() {
        let page = "https://github.com/dilipbk/searchx/releases/tag/v0.2.0"
        let content = Content(.finished(.newer(version: "0.2.0", page: page)), current: "0.1.0")

        XCTAssertEqual(content.symbol, .newer)
        XCTAssertEqual(content.title, "Ferrolight 0.2.0 is available")
        XCTAssertTrue(content.detail.contains("You have version 0.1.0."), content.detail)
        XCTAssertTrue(content.detail.contains("doesn't download or install"), content.detail)
        XCTAssertEqual(content.primary.title, "Open Release Page")
        XCTAssertEqual(content.primary.action, .openPage(page))
        XCTAssertEqual(content.secondary?.title, "Later")
    }

    func testNoReleaseYetSaysSoPlainly() {
        let content = Content(.finished(.noReleaseYet), current: "0.0.0")

        XCTAssertEqual(content.symbol, .noRelease)
        XCTAssertEqual(content.title, "No release yet")
        XCTAssertTrue(content.detail.contains("hasn't published a release"), content.detail)
        XCTAssertTrue(content.detail.contains("(0.0.0)"), content.detail)
    }

    func testAProblemShowsTheCoresReasonAndOffersToTryAgain() {
        let reason = "Ferrolight couldn't reach GitHub. Check that this Mac is connected."
        let content = Content(
            .finished(.couldNotCheck(.unreachable, reason: reason)), current: "0.1.0")

        XCTAssertEqual(content.symbol, .problem)
        XCTAssertEqual(content.title, "Couldn't check for updates")
        XCTAssertEqual(content.detail, reason)
        XCTAssertEqual(content.primary.title, "Try Again")
        XCTAssertEqual(content.primary.action, .tryAgain)
        XCTAssertEqual(content.secondary?.title, "Close")
    }

    func testChoosingTheMenuItemChecksOnceShowsTheWindowAndClosingItDropsTheAnswer() throws {
        var asked = 0
        var answer: (@Sendable (Int, Data) -> Void)?
        let checker = UpdateChecker(currentVersion: "0.1.0") { _, done in
            asked += 1
            answer = done
        }
        _ = NSApplication.shared
        let window = UpdateCheckWindow(checker: checker, openPage: { _ in })

        XCTAssertEqual(asked, 0, "nothing is asked before the item is chosen")
        window.checkForUpdates(nil)
        XCTAssertEqual(asked, 1)
        XCTAssertTrue(window.isVisible)
        XCTAssertEqual(checker.state, .checking)

        window.checkForUpdates(nil)
        XCTAssertEqual(asked, 1, "choosing it again while checking asks nothing more")

        window.close()
        XCTAssertFalse(window.isVisible)
        try XCTUnwrap(answer)(200, try sampleRelease())
        XCTAssertEqual(checker.state, .idle)
    }
}
