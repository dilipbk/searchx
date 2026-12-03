import AppKit
import XCTest

@testable import FerrolightKit

/// The search window's own decisions about drawing, made by plain functions so
/// they need no window: whether an Instant Answer is drawn in the search field
/// after the Query instead of as a row, and which row the pointer is over. The
/// drawing itself is checked by screenshots and on a real Mac.
@MainActor
final class SearchViewTests: XCTestCase {
    private var font: NSFont { SearchView.fieldFont }
    private var width: CGFloat { SearchView.fieldWidth }

    private func answer(
        _ text: String, to query: String, note: String? = nil, lead: String? = nil
    ) -> SearchResult {
        SearchResult(
            name: text, locator: query, kind: .answer, tier: nil, copied: text, note: note,
            lead: lead)
    }

    private let budget = SearchResult(
        name: "Budget 120 + 15%.pdf", locator: "/Users/me/Budget 120 + 15%.pdf", kind: .file,
        tier: .substring)

    // Whether an answer fits after the Query, measured in the field's font.

    func testAShortAnswerFitsAfterTheQuery() {
        XCTAssertTrue(
            SearchView.answerFits(query: "120 + 15%", answer: "138", font: font, width: width))
    }

    func testAVeryLongAnswerDoesNotFit() {
        let long = String(repeating: "1,234,567,890 ", count: 6)

        XCTAssertFalse(
            SearchView.answerFits(query: "120 + 15%", answer: long, font: font, width: width))
    }

    func testAnEmptyQueryNeverShowsAnInlineAnswer() {
        XCTAssertFalse(SearchView.answerFits(query: "", answer: "1", font: font, width: width))
    }

    func testANoteFitsAtTheRightOfAShortAnswer() {
        XCTAssertTrue(
            SearchView.noteFits(
                query: "100 usd to npr", answer: "14,849.79 NPR",
                note: "Exchange rates from 3 Dec 2026 · Frankfurter", font: font,
                noteFont: SearchView.noteFont, width: width))
    }

    func testANoteThatWouldRunIntoALongerAnswerIsLeftOutWhileTheAnswerFits() {
        let query = "1234567 + 2345678 + 3456789"
        let note = "Exchange rates from 3 Dec 2026 · Frankfurter"

        XCTAssertTrue(
            SearchView.answerFits(query: query, answer: "7,037,034", font: font, width: width))
        XCTAssertFalse(
            SearchView.noteFits(
                query: query, answer: "7,037,034", note: note, font: font,
                noteFont: SearchView.noteFont, width: width))
    }

    // Which Result, if any, is drawn in the field.

    func testAnInstantAnswerFirstThatFitsIsDrawnInTheField() {
        let results = [answer("138", to: "120 + 15%"), budget]

        XCTAssertEqual(SearchView.inlineAnswer(in: results, query: "120 + 15%"), results[0])
    }

    func testNothingIsDrawnInTheFieldWhenTheFirstResultIsNotAnAnswer() {
        let results = [budget, answer("138", to: "120 + 15%")]

        XCTAssertNil(SearchView.inlineAnswer(in: results, query: "120 + 15%"))
    }

    func testAnAnswerThatDoesNotFitStaysARow() {
        let results = [answer(String(repeating: "9", count: 80), to: "9^80")]

        XCTAssertNil(SearchView.inlineAnswer(in: results, query: "9^80"))
    }

    func testAnAnswerWarningThatAnExchangeRateIsOldStaysARow() {
        let results = [
            answer(
                "14,699.13 NPR", to: "100 usd to npr",
                note: "Rate for NPR from 25 Nov 2026, older than the others · Frankfurter")
        ]

        XCTAssertNil(SearchView.inlineAnswer(in: results, query: "100 usd to npr"))
    }

    func testRecalledCalculationsStayRows() {
        let results = [
            answer("12", to: "15% of 80", lead: "15% of 80 ="),
            answer("138", to: "120 + 15%", lead: "120 + 15% ="),
        ]

        XCTAssertNil(SearchView.inlineAnswer(in: results, query: "="))
    }

    func testTheRowsLeaveOutAnAnswerDrawnInTheField() {
        let results = [answer("138", to: "120 + 15%"), budget]

        XCTAssertEqual(
            SearchView.listedRows(results, query: "120 + 15%").map { $0.offset }, [1])
    }

    func testTheRowsKeepAnAnswerThatStaysARow() {
        let results = [answer(String(repeating: "9", count: 80), to: "9^80"), budget]

        XCTAssertEqual(SearchView.listedRows(results, query: "9^80").map { $0.offset }, [0, 1])
    }

    // Which row the pointer is over.

    func testThePointerIsOverTheRowWhoseHeightItFallsIn() {
        let row = SearchView.rowHeight

        XCTAssertEqual(SearchView.row(atY: 0, rowCount: 3), 0)
        XCTAssertEqual(SearchView.row(atY: row - 0.5, rowCount: 3), 0)
        XCTAssertEqual(SearchView.row(atY: row, rowCount: 3), 1)
        XCTAssertEqual(SearchView.row(atY: 3 * row - 0.5, rowCount: 3), 2)
    }

    func testThePointerIsOverNoRowAboveTheFirstOrBelowTheLast() {
        XCTAssertNil(SearchView.row(atY: -1, rowCount: 3))
        XCTAssertNil(SearchView.row(atY: 3 * SearchView.rowHeight, rowCount: 3))
        XCTAssertNil(SearchView.row(atY: 0, rowCount: 0))
    }

    // The line under a clipboard entry.

    private let now = Date(timeIntervalSince1970: 1_800_000_000)

    private func clipboardEntry(app: String?, secondsBefore seconds: TimeInterval, pinned: Bool)
        -> SearchResult
    {
        SearchResult(
            name: "invoice 2291", locator: "", kind: .clipboard, tier: nil,
            clipboard: ClipboardDetails(
                entryID: 7, copiedAt: now.addingTimeInterval(-seconds), sourceApp: app,
                content: .text, isPinned: pinned))
    }

    func testAClipboardEntrySaysWhichAppItWasCopiedFromAndHowLongAgo() {
        let entry = clipboardEntry(app: "Mail", secondsBefore: 5 * 60, pinned: false)

        XCTAssertEqual(SearchView.subtitle(for: entry, home: "/Users/ana", now: now), "Mail · 5 min ago")
    }

    func testAPinnedClipboardEntrySaysSoFirstAndAnUnknownAppIsLeftOut() {
        let pinned = clipboardEntry(app: "Mail", secondsBefore: 2 * 3600, pinned: true)
        let unknown = clipboardEntry(app: nil, secondsBefore: 30, pinned: false)

        XCTAssertEqual(
            SearchView.subtitle(for: pinned, home: "/Users/ana", now: now),
            "Pinned · Mail · 2 hours ago")
        XCTAssertEqual(SearchView.subtitle(for: unknown, home: "/Users/ana", now: now), "just now")
    }

    func testAClipboardNoticeShowsItsHint() {
        let notice = SearchResult(
            name: "Clipboard history is off", locator: "", kind: .clipboard, tier: nil,
            note: "Turn it on from the Ferrolight menu in the menu bar")

        XCTAssertEqual(
            SearchView.subtitle(for: notice, home: "/Users/ana"),
            "Turn it on from the Ferrolight menu in the menu bar")
        XCTAssertNil(SearchView.inlineAnswer(in: [notice], query: "/clipboard"))
    }

    func testTimeAgoIsWordedByMinutesHoursAndDays() {
        let cases: [(TimeInterval, String)] = [
            (-30, "just now"), (0, "just now"), (59, "just now"), (60, "1 min ago"),
            (59 * 60 + 59, "59 min ago"), (3600, "1 hour ago"), (23 * 3600, "23 hours ago"),
            (24 * 3600, "yesterday"), (47 * 3600, "yesterday"), (48 * 3600, "2 days ago"),
            (30 * 86_400, "30 days ago"),
        ]
        for (seconds, worded) in cases {
            XCTAssertEqual(
                SearchView.timeAgo(now.addingTimeInterval(-seconds), now: now), worded,
                "\(seconds) seconds")
        }
    }
}

// The line under a Result while the reasons are shown (Command-I).
extension SearchViewTests {
    func testWhileTheReasonsAreShownAFileSaysWhyInPlaceOfItsFolder() {
        let file = SearchResult(
            name: "notes-2024.md", locator: "/Users/me/Documents/notes-2024.md", kind: .file,
            tier: .namePrefix, why: "Its name starts with “notes” · opened before")

        XCTAssertEqual(
            SearchView.line(for: file, home: "/Users/me", showsWhy: false), "~/Documents")
        XCTAssertEqual(
            SearchView.line(for: file, home: "/Users/me", showsWhy: true),
            "Its name starts with “notes” · opened before")
    }

    func testAResultPickedForTheQuerySaysWhichKeyForgetsIt() {
        let app = SearchResult(
            name: "Tex Studio", locator: "/Applications/Tex Studio.app", kind: .app,
            tier: .namePrefix, why: "You chose it for “tex” · its name starts with “tex”",
            isPicked: true)

        XCTAssertNil(SearchView.line(for: app, home: "/Users/me", showsWhy: false))
        XCTAssertEqual(
            SearchView.line(for: app, home: "/Users/me", showsWhy: true),
            "You chose it for “tex” · its name starts with “tex” · ⇧⌘⌫ forgets this")
    }

    func testAnAnswerKeepsItsNoteWhileTheReasonsAreShown() {
        let shown = answer("91.87 EUR", to: "100 usd to eur", note: "Rates of 2 Dec 2026")

        XCTAssertEqual(
            SearchView.line(for: shown, home: "/Users/me", showsWhy: true), "Rates of 2 Dec 2026")
    }
}
