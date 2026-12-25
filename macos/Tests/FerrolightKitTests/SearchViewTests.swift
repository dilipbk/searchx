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

    /// An answer as the core gives it, which the core marks as one that may be
    /// drawn in the field unless `inField` is false.
    private func answer(
        _ text: String, to query: String, note: String? = nil, lead: String? = nil,
        inField: Bool = true
    ) -> SearchResult {
        SearchResult(
            name: text, locator: query, kind: .answer, tier: nil, copied: text, note: note,
            lead: lead, mayShowInField: inField)
    }

    private let budget = SearchResult(
        name: "Budget 120 + 15%.pdf", locator: "/Users/me/Budget 120 + 15%.pdf", kind: .file,
        tier: .substring)

    // What the empty field says.

    func testTheEmptyFieldSaysWhatIsSearchedNarrowedByTheScopeEntered() {
        XCTAssertEqual(SearchView.placeholder(chip: nil), "Apps, files, answers…")
        XCTAssertEqual(
            SearchView.placeholder(chip: ChosenScope(label: "Files", prefix: "/file ")),
            "Search files")
        XCTAssertEqual(
            SearchView.placeholder(
                chip: ChosenScope(label: "Clipboard history", prefix: "/c ")),
            "Search clipboard history")
    }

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

    // Whether the Completion is drawn: only after the caret, as on Windows.

    private func drawsCompletion(
        _ completion: String = "minal", caret: Int = 3, selected: Int = 0, in text: String = "ter",
        composing: Bool = false
    ) -> Bool {
        QueryTextField.drawsCompletion(
            completion, selection: NSRange(location: caret, length: selected),
            textLength: (text as NSString).length, composing: composing)
    }

    func testTheCompletionIsDrawnWithTheCaretAfterTheLastLetter() {
        XCTAssertTrue(drawsCompletion())
    }

    func testThereIsNothingToDrawWithoutACompletion() {
        XCTAssertFalse(drawsCompletion(""))
    }

    func testTheCompletionIsNotDrawnWithTheCaretMovedBack() {
        XCTAssertFalse(drawsCompletion(caret: 2))
        XCTAssertFalse(drawsCompletion(caret: 0))
    }

    func testTheCompletionIsNotDrawnWithTextSelected() {
        XCTAssertFalse(drawsCompletion(caret: 2, selected: 1))
        XCTAssertFalse(drawsCompletion(caret: 0, selected: 3))
    }

    func testTheCompletionIsNotDrawnWhileAnInputMethodIsComposing() {
        XCTAssertFalse(drawsCompletion(composing: true))
    }

    func testTheCaretAfterALetterOutsideTheBasicPlaneEndsTheText() {
        // The field's ranges count UTF-16 units, as its length does.
        XCTAssertTrue(drawsCompletion("x", caret: 3, in: "a😀"))
        XCTAssertFalse(drawsCompletion("x", caret: 1, in: "a😀"))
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

    func testAnAnswerTheCoreKeepsAsARowStaysARow() {
        let results = [
            answer(
                "14,699.13 NPR", to: "100 usd to npr",
                note: "Rate for NPR from 25 Nov 2026, older than the others · Frankfurter",
                inField: false)
        ]

        XCTAssertNil(SearchView.inlineAnswer(in: results, query: "100 usd to npr"))
    }

    func testRecalledCalculationsStayRows() {
        let results = [
            answer("12", to: "15% of 80", lead: "15% of 80 =", inField: false),
            answer("138", to: "120 + 15%", lead: "120 + 15% =", inField: false),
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
                content: .text, type: .text, isPinned: pinned))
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
            note: "Turn it on from the Ferrolight menu in the menu bar", isChoosable: false)

        XCTAssertEqual(
            SearchView.subtitle(for: notice, home: "/Users/ana"),
            "Turn it on from the Ferrolight menu in the menu bar")
        XCTAssertNil(SearchView.inlineAnswer(in: [notice], query: "/clipboard "))
    }

    // A Command, and one asking before it runs.

    func testACommandHasNoLineUnderItsName() {
        let lock = SearchResult(
            name: "Lock Screen", locator: "lock-screen", kind: .command, tier: .namePrefix)

        XCTAssertNil(SearchView.subtitle(for: lock, home: "/Users/ana"))
        XCTAssertNil(SearchView.question(for: lock, confirming: nil))
    }

    func testOnlyTheCommandAskingBeforeItRunsSaysItsQuestionAndWhatReturnWillDo() {
        let restart = SearchResult(
            name: "Restart", locator: "restart", kind: .command, tier: .exactName)
        let sleep = SearchResult(name: "Sleep", locator: "sleep", kind: .command, tier: .namePrefix)

        XCTAssertEqual(
            SearchView.question(for: restart, confirming: restart),
            SystemCommand.restart.confirmation)
        XCTAssertNil(SearchView.question(for: sleep, confirming: restart))
        XCTAssertNil(SearchView.question(for: restart, confirming: nil))
    }

    // The offer to search the web.

    func testTheWebSearchSaysUnderTheQueryWhichSearchEngineItUses() {
        let web = SearchResult(
            name: "rust tauri", locator: "https://www.google.com/search?q=rust+tauri",
            kind: .webSearch, tier: nil, note: "Google", lead: "Search the web for")

        XCTAssertEqual(SearchView.subtitle(for: web, home: "/Users/ana"), "Google")
        XCTAssertNil(SearchView.inlineAnswer(in: [web], query: "rust tauri"))
        XCTAssertNil(SearchView.question(for: web, confirming: nil))
    }

    // The shortcuts shown on the rows while Command is held.

    func testTheFirstNineRowsAreNumberedFromCommandOneToCommandNine() {
        XCTAssertEqual(SearchView.rowShortcut(position: 0), "⌘1")
        XCTAssertEqual(SearchView.rowShortcut(position: 4), "⌘5")
        XCTAssertEqual(SearchView.rowShortcut(position: 8), "⌘9")
        XCTAssertNil(SearchView.rowShortcut(position: 9))
        XCTAssertNil(SearchView.rowShortcut(position: -1))
    }

    func testEveryShortcutFitsTheColumnEveryRowKeepsForIt() throws {
        for position in 0..<SearchView.rowsWithShortcuts {
            let shortcut = try XCTUnwrap(SearchView.rowShortcut(position: position))
            XCTAssertLessThanOrEqual(
                SearchView.textWidth(shortcut, font: SearchView.shortcutFont),
                SearchView.shortcutColumnWidth, shortcut)
        }
    }

    func testARowNumberNamesTheResultOnThatRow() {
        let results = (1...12).map {
            SearchResult(
                name: "App \($0)", locator: "/Applications/App \($0).app", kind: .app,
                tier: .wordPrefix)
        }

        XCTAssertEqual(SearchView.resultIndex(ofRow: 1, in: results, query: "app"), 0)
        XCTAssertEqual(SearchView.resultIndex(ofRow: 9, in: results, query: "app"), 8)
        XCTAssertNil(SearchView.resultIndex(ofRow: 10, in: results, query: "app"))
        XCTAssertNil(SearchView.resultIndex(ofRow: 0, in: results, query: "app"))
        XCTAssertNil(SearchView.resultIndex(ofRow: 3, in: Array(results.prefix(2)), query: "app"))
        XCTAssertNil(SearchView.resultIndex(ofRow: 1, in: [], query: "app"))
    }

    func testRowsAreNumberedFromTheFirstRowUnderAnAnswerDrawnInTheField() {
        let results = [answer("138", to: "120 + 15%"), budget]

        XCTAssertEqual(SearchView.resultIndex(ofRow: 1, in: results, query: "120 + 15%"), 1)
        XCTAssertNil(SearchView.resultIndex(ofRow: 2, in: results, query: "120 + 15%"))
    }

    // The list Command-K opens.

    func testTheListIsHeadedByTheResultItIsAbout() {
        let report = SearchResult(
            name: "report.pdf", locator: "/Users/ana/report.pdf", kind: .file, tier: .exactName)
        let preview = OpenWithApp(
            name: "Preview", path: "/System/Applications/Preview.app", isDefault: true)
        var list = ActionList(
            result: report, actions: ResultAction.actions(for: report), apps: [preview])

        XCTAssertEqual(SearchView.title(of: list), "report.pdf")
        list.isOpenWith = true
        XCTAssertEqual(SearchView.title(of: list), "Open “report.pdf” With")
    }

    func testTheWindowFitsTheListUnderItsHeading() {
        XCTAssertEqual(
            SearchView.height(actionEntries: 4),
            SearchView.fieldHeight + SearchView.separatorHeight + SearchView.listHeadingHeight
                + SearchView.listHeight(resultCount: 4))
        XCTAssertEqual(
            SearchView.height(actionEntries: 20),
            SearchView.height(actionEntries: SearchView.visibleRows))
    }

    // Correction.

    func testTheWindowFitsTheLineNamingTheCorrectionAboveTheList() {
        let safari = SearchResult(
            name: "Safari", locator: "/Applications/Safari.app", kind: .app, tier: .exactName)

        XCTAssertEqual(
            SearchView.height(
                results: [safari], query: "safrai", correction: "safari", actionList: nil,
                showsPreview: false),
            SearchView.fieldHeight + SearchView.separatorHeight + SearchView.listHeadingHeight
                + SearchView.listHeight(resultCount: 1))
        XCTAssertEqual(
            SearchView.height(results: [safari], query: "saf", correction: "", actionList: nil,
                showsPreview: false),
            SearchView.height(resultCount: 1, showsNoMatches: false))
        // The line is drawn over Results only, never over "No matches".
        XCTAssertEqual(
            SearchView.height(results: [], query: "safrai", correction: "safari", actionList: nil,
                showsPreview: false),
            SearchView.height(resultCount: 0, showsNoMatches: true))
    }

    // The Preview beside the Results (ADR 0012).

    func testThePreviewAddsItsWidthAndShrinksBeforeTheResultsOnANarrowScreen() {
        let widths = { (widest: CGFloat) -> [CGFloat] in
            let widths = SearchView.widths(showsPreview: true, widest: widest)
            return [widths.results, widths.preview]
        }
        XCTAssertEqual(widths(.infinity), [680, 340])
        XCTAssertEqual(widths(1400), [680, 340])
        XCTAssertEqual(widths(1020), [680, 340])
        XCTAssertEqual(widths(950), [680, 270])
        XCTAssertEqual(widths(900), [680, 220])
        XCTAssertEqual(widths(800), [580, 220])
        let off = SearchView.widths(showsPreview: false, widest: 800)
        XCTAssertEqual([off.results, off.preview], [680, 0])
    }

    func testWithThePreviewOnTheWindowIsAsTallAsEightRowsWhateverIsListed() {
        let eightRows = SearchView.height(
            resultCount: SearchView.visibleRows, showsNoMatches: false)
        let list = ActionList(
            result: budget, actions: ResultAction.actions(for: budget), apps: [])
        let height = { (results: [SearchResult], correction: String, list: ActionList?) in
            SearchView.height(
                results: results, query: "budget", correction: correction, actionList: list,
                showsPreview: true)
        }

        XCTAssertEqual(height([budget], "", nil), eightRows)
        XCTAssertEqual(height(Array(repeating: budget, count: 20), "", nil), eightRows)
        XCTAssertEqual(height([budget], "budget", nil), eightRows)
        XCTAssertEqual(height([budget], "", list), eightRows)
    }

    func testWithThePreviewOnTheWindowIsAsTallAsTodayWithNoResultListedAsARow() {
        let sum = answer("138", to: "120 + 15%")
        let onlyTheAnswer = ActionList(result: sum, actions: [.choose], apps: [])
        for (results, query, list) in [
            ([], "", nil), ([], "zqxw", nil), ([sum], "120 + 15%", nil),
            ([sum], "120 + 15%", onlyTheAnswer),
        ] as [([SearchResult], String, ActionList?)] {
            XCTAssertEqual(
                SearchView.height(
                    results: results, query: query, correction: "", actionList: list,
                    showsPreview: true),
                SearchView.height(
                    results: results, query: query, correction: "", actionList: list,
                    showsPreview: false), query)
        }
    }

    func testAListUnderALineIsShorterWithThePreviewOnSoBothFitInEightRows() {
        let full = SearchView.listHeight(resultCount: SearchView.visibleRows)
        XCTAssertEqual(
            SearchView.listHeight(resultCount: 20, underHeading: true, showsPreview: true),
            full - SearchView.listHeadingHeight)
        XCTAssertEqual(
            SearchView.listHeight(resultCount: 20, underHeading: false, showsPreview: true), full)
        XCTAssertEqual(
            SearchView.listHeight(resultCount: 20, underHeading: true, showsPreview: false), full)
        XCTAssertEqual(
            SearchView.listHeight(resultCount: 2, underHeading: true, showsPreview: true),
            SearchView.listHeight(resultCount: 2))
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
