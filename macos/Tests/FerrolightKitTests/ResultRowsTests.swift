import AppKit
import XCTest

@testable import FerrolightKit

/// What each row of the Results list shows, decided without a window from the
/// model's Results, and what changes between two keystrokes' rows.
@MainActor
final class ResultRowsTests: XCTestCase {
    private let home = "/Users/ana"
    private let now = Date(timeIntervalSince1970: 1_800_000_000)

    private func app(_ name: String, forgettable: Bool = false) -> SearchResult {
        SearchResult(
            name: name, locator: "/Applications/\(name).app", kind: .app, tier: .namePrefix,
            isForgettable: forgettable)
    }

    private func file(_ path: String) -> SearchResult {
        SearchResult(
            name: (path as NSString).lastPathComponent, locator: path, kind: .file,
            tier: .substring)
    }

    /// An answer as the core gives it, which the core marks as one that may be
    /// drawn in the field unless `inField` is false.
    private func answer(
        _ text: String, to query: String, lead: String? = nil, inField: Bool = true
    ) -> SearchResult {
        SearchResult(
            name: text, locator: query, kind: .answer, tier: nil, copied: text, lead: lead,
            mayShowInField: inField)
    }

    private func rows(
        _ results: [SearchResult], query: String = "x", selected: Int? = 0,
        confirming: SearchResult? = nil, failure: ActionFailure? = nil, shortcuts: Bool = false
    ) -> [ResultRow] {
        ResultRows.make(
            results: results, query: query, selectedIndex: selected, confirming: confirming,
            failure: failure, showsShortcuts: shortcuts, home: home, now: now)
    }

    // What each Kind of row says, and beside which icon.

    func testAnAppIsItsNameCutAtItsEndBesideItsIcon() throws {
        let row = try XCTUnwrap(rows([app("Safari")]).first)

        XCTAssertEqual(row.title, .plain("Safari"))
        XCTAssertNil(row.subtitle)
        XCTAssertEqual(row.truncation, .tail)
        XCTAssertEqual(row.kindLabel, "App")
        XCTAssertEqual(row.icon, .workspace(.app, "/Applications/Safari.app"))
        XCTAssertEqual(row.accessibilityLabel, "Safari, App")
    }

    func testAnItemSaysItsKeywordBeforeWhereItIs() throws {
        func result(_ kind: Kind, _ name: String, _ locator: String) -> SearchResult {
            SearchResult(name: name, locator: locator, kind: kind, tier: .exactName, keyword: "ps")
        }
        let made = rows([
            result(.app, "Photoshop", "/Applications/Adobe/Photoshop.app"),
            result(.file, "Plan.md", home + "/Documents/Plan.md"),
            result(.settingsPage, "Printers", "x-apple.systempreferences:Printers"),
            result(.command, "Sleep", "sleep"),
        ])

        XCTAssertEqual(
            made.map(\.subtitle),
            ["ps · Adobe", "ps · ~/Documents", "ps · Settings", "ps · Command"])
        XCTAssertEqual(made[0].accessibilityLabel, "Photoshop, ps · Adobe, App")
        XCTAssertEqual(made[3].accessibilityLabel, "Sleep, ps · Command", "its Kind once")
    }

    func testANoticeOfAnItemThatIsGoneSaysWhyBesideAWarning() throws {
        let gone = SearchResult(
            name: "Photoshop was not found", locator: "", kind: .app, tier: nil,
            note: "It was moved or removed, or its drive is not connected", isChoosable: false)
        let row = try XCTUnwrap(rows([gone]).first)

        XCTAssertEqual(row.title, .notice("Photoshop was not found"))
        XCTAssertEqual(row.subtitle, gone.note)
        XCTAssertEqual(row.icon, .symbol(ResultRows.failureSymbol))
        XCTAssertNil(row.keyHint)
    }

    func testAFileKeepsBothEndsOfItsNameAndSaysWhichFolderItIsIn() throws {
        let row = try XCTUnwrap(rows([file("/Users/ana/Documents/Taxes/2025 return.pdf")]).first)

        XCTAssertEqual(row.title, .plain("2025 return.pdf"))
        XCTAssertEqual(row.subtitle, "~/Documents/Taxes")
        XCTAssertEqual(row.truncation, .middle)
        XCTAssertEqual(row.kindLabel, "File")
        XCTAssertEqual(row.accessibilityLabel, "2025 return.pdf, ~/Documents/Taxes, File")
    }

    /// Every key compares every row; Foundation's own path string is slow to compare.
    func testTheFolderOfAFileOutsideTheHomeFolderIsQuickToCompare() throws {
        let row = try XCTUnwrap(rows([file("/Volumes/Backup/Taxes 2025/Receipts/2025 return.pdf")]).first)

        let folder = try XCTUnwrap(row.subtitle)
        XCTAssertEqual(folder, "/Volumes/Backup/Taxes 2025/Receipts")
        XCTAssertTrue(folder.isContiguousUTF8)
    }

    func testAFolderAndASettingsPageTakeTheirWorkspaceIcons() {
        let folder = SearchResult(
            name: "Notes", locator: "/Users/ana/Notes", kind: .folder, tier: .exactName)
        let page = SearchResult(
            name: "Sound", locator: "x-apple.systempreferences:Sound", kind: .settingsPage,
            tier: .exactName)

        let made = rows([folder, page])

        XCTAssertEqual(made.map(\.icon), [
            .workspace(.folder, "/Users/ana/Notes"),
            .workspace(.settingsPage, "x-apple.systempreferences:Sound"),
        ])
        XCTAssertEqual(made.map(\.kindLabel), ["Folder", "Settings"])
        XCTAssertEqual(made[0].subtitle, "~")
        XCTAssertNil(made[1].subtitle)
    }

    func testALiveAnswerThatDoesNotFitTheFieldIsLargeBesideItsSymbol() throws {
        let long = String(repeating: "9", count: 80)
        let row = try XCTUnwrap(rows([answer(long, to: "9^80")], query: "9^80").first)

        XCTAssertEqual(row.title, .answer(long))
        XCTAssertEqual(row.icon, .answerSymbol)
        XCTAssertEqual(row.truncation, .middle)
    }

    func testARecalledCalculationLeadsWithItsQuery() throws {
        let row = try XCTUnwrap(
            rows([answer("138", to: "120 + 15%", lead: "120 + 15% =", inField: false)], query: "=")
                .first)

        XCTAssertEqual(row.title, .lead("120 + 15% =", "138"))
        XCTAssertEqual(row.accessibilityLabel, "120 + 15% = 138, Answer")
    }

    func testANoticeIsPlainTextNeverSelectedAndHasNoShortcut() throws {
        let notice = SearchResult(
            name: "No calculations yet", locator: "=", kind: .answer, tier: nil,
            note: "Press Return on an answer to keep it", isChoosable: false)
        let row = try XCTUnwrap(rows([notice], query: "=", shortcuts: true).first)

        XCTAssertEqual(row.title, .notice("No calculations yet"))
        XCTAssertEqual(row.subtitle, "Press Return on an answer to keep it")
        XCTAssertFalse(row.isSelected)
        XCTAssertNil(row.shortcut)
        XCTAssertTrue(row.showsShortcutColumn)
    }

    func testASuggestionTakesItsSymbol() throws {
        let past = SearchResult(name: "saf", locator: "saf", kind: .suggestion, tier: nil)
        XCTAssertEqual(rows([past]).first?.icon, .suggestionSymbol)
    }

    func testACommandAndTheWebSearchTakeTheirSymbols() {
        let lock = SearchResult(
            name: "Lock Screen", locator: "lock-screen", kind: .command, tier: .namePrefix)
        let web = SearchResult(
            name: "rust tauri", locator: "https://www.google.com/search?q=rust+tauri",
            kind: .webSearch, tier: nil, note: "Google", lead: "Search the web for")

        let made = rows([lock, web])

        XCTAssertEqual(made[0].icon, .symbol(SystemCommand.lockScreen.symbol))
        XCTAssertEqual(made[1].icon, .symbol(IconProvider.webSearchSymbolName))
        XCTAssertEqual(made[1].title, .lead("Search the web for", "rust tauri"))
        XCTAssertEqual(made[1].subtitle, "Google")
    }

    func testAQuicklinkShowsItsWordsAfterItsNameItsSiteUnderItAndAGlobe() throws {
        let google = SearchResult(
            name: "Google", locator: "https://www.google.com/search?q=rust", kind: .quicklink,
            tier: nil, note: "google.com", words: "rust")
        let waiting = SearchResult(
            name: "Google", locator: "https://www.google.com/search?q={query}", kind: .quicklink,
            tier: nil, note: "g · google.com", fill: "g ")

        let made = rows([google])

        XCTAssertEqual(made[0].title, .words("Google", "rust"))
        XCTAssertEqual(made[0].title.text, "Google  rust")
        XCTAssertEqual(made[0].subtitle, "google.com")
        XCTAssertEqual(made[0].icon, .symbol(IconProvider.webSearchSymbolName))
        XCTAssertEqual(ResultRows.keyHint(for: google), "↵ Open · ⌘K Actions")
        XCTAssertEqual(ResultRows.keyHint(for: waiting), "↵ Use · ⌘K Actions")
    }

    func testEveryScopeTheCoreOffersHasASymbolOfItsOwnThatThisMacHas() throws {
        let core = try XCTUnwrap(Core())
        let symbols = core.search("/", limit: 50).filter { $0.kind == .scope }
            .map { ResultRows.scopeSymbol($0.name) }

        XCTAssertEqual(symbols.count, 12)
        XCTAssertEqual(Set(symbols).count, 12)
        XCTAssertFalse(symbols.contains(ResultRows.unknownScopeSymbol))
        for symbol in symbols {
            XCTAssertNotNil(
                NSImage(systemSymbolName: symbol, accessibilityDescription: nil), symbol)
        }
    }

    func testAScopeOfferedIsCalledACommandOnceWithItsSymbol() throws {
        let clipboard = SearchResult(
            name: "Clipboard history", locator: "/clipboard ", kind: .scope, tier: nil)
        let row = try XCTUnwrap(rows([clipboard]).first)

        XCTAssertEqual(row.title, .plain("Clipboard history"))
        XCTAssertEqual(row.subtitle, "Command")
        XCTAssertEqual(row.icon, .symbol("doc.on.doc"))
        XCTAssertEqual(row.accessibilityLabel, "Clipboard history, Command")
    }

    func testTheScopeTabWouldEnterSaysSoWhetherOrNotItIsSelected() {
        let files = SearchResult(name: "Files", locator: "/file ", kind: .scope, tier: nil)
        let folders = SearchResult(name: "Folders", locator: "/folder ", kind: .scope, tier: nil)
        let results = [files, folders, app("Safari")]
        let tab = "⇥ Search in it"

        XCTAssertEqual(
            rows(results, selected: 2).map(\.keyHint), [tab, nil, "↵ Open · ⌘K Actions"])
        XCTAssertEqual(rows(results, selected: 1).map(\.keyHint), [nil, tab, nil])
        XCTAssertEqual(rows(results, selected: 0).map(\.keyHint), [tab, nil, nil])
    }

    func testEachTypeOfClipboardEntryHasItsOwnIcon() {
        func icon(_ type: ClipboardEntryType) -> ResultRow.Icon {
            let details = ClipboardDetails(
                entryID: 1, copiedAt: now, sourceApp: nil, content: .text, type: type,
                isPinned: false)
            let icon = ResultRows.icon(
                of: SearchResult(
                    name: "x", locator: "", kind: .clipboard, tier: nil, clipboard: details))
            if case .clipboard(details, let symbol) = icon {
                // Every one of them is a symbol macOS has.
                XCTAssertNotNil(NSImage(systemSymbolName: symbol, accessibilityDescription: nil), symbol)
                return .symbol(symbol)
            }
            return icon
        }

        XCTAssertEqual(icon(.text), .symbol("text.alignleft"))
        XCTAssertEqual(icon(.link), .symbol("link"))
        XCTAssertEqual(icon(.email), .symbol("envelope"))
        XCTAssertEqual(icon(.colour(0xF5A5_24FF)), .swatch(0xF5A5_24FF))
        XCTAssertEqual(icon(.code), .symbol("chevron.left.forwardslash.chevron.right"))
        XCTAssertEqual(icon(.archive), .symbol("doc.zipper"))
        // What a Scope lists has the Scope's icon.
        for (type, scope) in [
            (.image, "Images"), (.video, "Videos"), (.audio, "Audio"), (.document, "Documents"),
            (.folder, "Folders"), (.app, "Apps"), (.file, "Files"),
        ] as [(ClipboardEntryType, String)] {
            XCTAssertEqual(icon(type), .symbol(ResultRows.scopeSymbol(scope)))
        }
    }

    func testAClipboardEntryTakesItsPictureOrElseASymbolForWhatItHolds() {
        let details = ClipboardDetails(
            entryID: 3, copiedAt: now.addingTimeInterval(-300), sourceApp: "Preview",
            content: .image, type: .image, hasPicture: true, isPinned: false)
        let image = SearchResult(
            name: "Image 1200 × 800", locator: "", kind: .clipboard, tier: nil,
            clipboard: details)
        let off = SearchResult(
            name: "Clipboard history is off", locator: "", kind: .clipboard, tier: nil,
            note: "Turn it on from the Ferrolight menu in the menu bar", isChoosable: false)

        let made = rows([image, off], query: "/clipboard ")

        XCTAssertEqual(made[0].icon, .clipboard(details, fallback: "photo"))
        XCTAssertEqual(made[0].subtitle, "Preview · 5 min ago")
        XCTAssertEqual(made[1].icon, .clipboard(nil, fallback: "doc.on.clipboard"))
        XCTAssertEqual(made[1].title, .notice("Clipboard history is off"))
    }

    // Which rows are listed, selected and numbered.

    func testAnAnswerDrawnInTheFieldTakesNoRow() {
        let budget = file("/Users/ana/Budget 120 + 15%.pdf")
        let made = rows([answer("138", to: "120 + 15%"), budget], query: "120 + 15%", selected: 1)

        XCTAssertEqual(made.map(\.offset), [1])
        XCTAssertTrue(made[0].isSelected)
    }

    func testOnlyTheSelectedRowIsDrawnSelected() {
        let made = rows([app("Safari"), app("Safari Technology Preview")], selected: 1)
        XCTAssertEqual(made.map(\.isSelected), [false, true])
        XCTAssertEqual(rows([app("Safari")], selected: nil).map(\.isSelected), [false])
    }

    func testShortcutsNumberTheFirstNineRowsFromTheFirstRowUnderAnAnswerInTheField() {
        let apps = (1...11).map { app("App \($0)") }
        let made = rows(apps, shortcuts: true)
        XCTAssertEqual(made.map(\.shortcut), (1...9).map { "⌘\($0)" } + [nil, nil])
        XCTAssertTrue(made.allSatisfy(\.showsShortcutColumn))

        let underAnswer = rows(
            [answer("138", to: "120 + 15%"), file("/Users/ana/a.txt")], query: "120 + 15%",
            shortcuts: true)
        XCTAssertEqual(underAnswer.map(\.shortcut), ["⌘1"])

        XCTAssertEqual(rows(apps).map(\.shortcut), Array(repeating: nil, count: 11))
        XCTAssertFalse(rows(apps).contains(where: \.showsShortcutColumn))
    }

    // The Key Hint at the right of the Selected Result.

    func testOnlyTheSelectedResultShowsItsKeyHint() {
        let results = [app("Safari"), app("Notes")]

        XCTAssertEqual(
            rows(results, selected: 0).map(\.keyHint), ["↵ Open · ⌘K Actions", nil])
        XCTAssertEqual(
            rows(results, selected: 1).map(\.keyHint), [nil, "↵ Open · ⌘K Actions"])
        XCTAssertEqual(rows(results, selected: nil).map(\.keyHint), [nil, nil])
    }

    func testTheKeyHintSaysWhatReturnDoesAndOffersCommandKOnlyWhenItListsMore() {
        let folder = SearchResult(
            name: "Notes", locator: "/Users/ana/Notes", kind: .folder, tier: .exactName)
        let page = SearchResult(
            name: "Sound", locator: "x-apple.systempreferences:Sound", kind: .settingsPage,
            tier: .exactName)
        let lock = SearchResult(
            name: "Lock Screen", locator: "lock-screen", kind: .command, tier: .namePrefix)
        let past = SearchResult(name: "saf", locator: "saf", kind: .suggestion, tier: nil)
        let web = SearchResult(
            name: "rust tauri", locator: "https://www.google.com/search?q=rust+tauri",
            kind: .webSearch, tier: nil, note: "Google", lead: "Search the web for")
        let text = SearchResult(
            name: "Invoice 42", locator: "", kind: .clipboard, tier: nil,
            clipboard: ClipboardDetails(
                entryID: 1, copiedAt: now, sourceApp: "Mail", content: .text, type: .text, isPinned: false))

        func hint(_ result: SearchResult, query: String = "x") -> String? {
            rows([result], query: query).first?.keyHint
        }

        XCTAssertEqual(hint(file("/Users/ana/a.txt")), "↵ Open · ⌘K Actions")
        XCTAssertEqual(hint(folder), "↵ Open · ⌘K Actions")
        XCTAssertEqual(hint(text, query: "/clipboard "), "↵ Paste · ⌘K Actions")
        XCTAssertEqual(hint(page), "↵ Open · ⌘K Actions")
        XCTAssertEqual(hint(lock), "↵ Run · ⌘K Actions")
        XCTAssertEqual(hint(past), "↵ Use")
        XCTAssertEqual(hint(web), "↵ Search")
    }

    func testAnInstantAnswerInARowHintsThatReturnCopiesIt() throws {
        let long = String(repeating: "9", count: 80)
        let row = try XCTUnwrap(rows([answer(long, to: "9^80")], query: "9^80").first)

        XCTAssertEqual(row.keyHint, "↵ Copy")
    }

    func testTheKeyHintFollowsTheActionsCommandKLists() {
        let results: [SearchResult] = [
            app("Safari"), file("/Users/ana/a.txt"), answer("138", to: "1", inField: false),
            SearchResult(name: "Lock Screen", locator: "lock-screen", kind: .command, tier: nil),
        ]
        for result in results {
            let actions = ResultAction.actions(for: result)
            let hint = rows([result]).first?.keyHint ?? ""
            XCTAssertTrue(hint.hasPrefix("↵ "), "\(result.name): \(hint)")
            XCTAssertEqual(hint.contains("⌘K Actions"), actions.count > 1, result.name)
        }
    }

    func testTheKeyHintAddsTheForgetKeyOnALearnedResult() {
        let results = [app("Safari", forgettable: true), app("Notes", forgettable: true)]

        XCTAssertEqual(
            rows(results, selected: 1).map(\.keyHint),
            [nil, "↵ Open · ⌘K Actions · ⇧⌘⌫ Forget"])
        XCTAssertEqual(rows([app("Safari")]).first?.keyHint, "↵ Open · ⌘K Actions")
    }

    func testNoKeyHintWhileCommandIsHeldOrOnANotice() {
        let notice = SearchResult(
            name: "No calculations yet", locator: "=", kind: .answer, tier: nil,
            note: "Press Return on an answer to keep it", isChoosable: false)

        XCTAssertEqual(rows([app("Safari", forgettable: true)], shortcuts: true).first?.keyHint, nil)
        XCTAssertNil(rows([notice], query: "=").first?.keyHint)
    }

    func testTheKindIsNoLongerDrawnButIsStillReadAloud() throws {
        let row = try XCTUnwrap(rows([app("Safari")]).first)

        XCTAssertEqual(row.kindLabel, "App")
        XCTAssertTrue(row.accessibilityLabel.hasSuffix(", App"), row.accessibilityLabel)
    }

    func testACommandAskingBeforeItRunsSaysItsQuestionAndWhatReturnDoesWithoutAKeyHint()
        throws
    {
        let restart = SearchResult(
            name: "Restart", locator: "restart", kind: .command, tier: .exactName,
            isForgettable: true)
        let confirmation = try XCTUnwrap(SystemCommand.restart.confirmation)

        let row = try XCTUnwrap(rows([restart], confirming: restart).first)

        XCTAssertEqual(row.title, .question(confirmation.question))
        XCTAssertEqual(row.subtitle, confirmation.hint)
        XCTAssertNil(row.keyHint)
        XCTAssertEqual(rows([restart]).first?.title, .plain("Restart"))
    }

    func testOnlyTheSelectedRowSaysWhatFailedAndWhyBesideAWarningWithoutAKeyHint() {
        let failure = ActionFailure.gone("Couldn't open Notes")

        let made = rows([app("Safari"), app("Notes")], selected: 1, failure: failure)

        XCTAssertEqual(made[1].title, .question("Couldn't open Notes"))
        XCTAssertEqual(made[1].subtitle, "It was moved or deleted")
        XCTAssertEqual(made[1].icon, .symbol(ResultRows.failureSymbol))
        XCTAssertNil(made[1].keyHint)
        XCTAssertEqual(made[0].title, .plain("Safari"))
    }

    func testTheRowsFollowTheModelsResultsInItsOrder() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Safari", "Safari Technology Preview", "Notes"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "saf"
        model.selectNext()

        let made = ResultRows.make(
            results: model.results, query: model.query, selectedIndex: model.selectedIndex,
            confirming: model.confirming, showsShortcuts: model.showsRowShortcuts, home: home)

        XCTAssertEqual(made.map(\.title.text), model.results.map(\.name))
        XCTAssertEqual(made.map(\.offset), Array(model.results.indices))
        XCTAssertEqual(made.firstIndex(where: \.isSelected), model.selectedIndex)
    }

    // What changes from one keystroke's rows to the next.

    func testIdenticalRowsChangeNothing() {
        let made = rows([app("Safari"), app("Notes")])
        XCTAssertEqual(ResultRows.changedRows(from: made, to: made), [])
    }

    func testMovingTheSelectionChangesExactlyTwoRows() {
        let results = (1...6).map { app("App \($0)") }
        XCTAssertEqual(
            ResultRows.changedRows(
                from: rows(results, selected: 2), to: rows(results, selected: 3)), [2, 3])
    }

    func testNewRowsAreChangedAndRowsGoneAreNot() {
        let three = rows([app("A"), app("B"), app("C")])
        let five = rows([app("A"), app("B"), app("C"), app("D"), app("E")])

        XCTAssertEqual(ResultRows.changedRows(from: three, to: five), [3, 4])
        XCTAssertEqual(ResultRows.changedRows(from: five, to: three), [])
        XCTAssertEqual(ResultRows.changedRows(from: [], to: three), [0, 1, 2])
    }

    // Which row the list scrolls to.

    func testTheListScrollsToANewSelectionMadeByTheKeyboard() {
        let made = rows((1...20).map { app("App \($0)") })

        XCTAssertEqual(
            ResultRows.rowToReveal(selected: 12, previousSelected: 11, pointerSelection: nil, rows: made),
            12)
    }

    func testTheListStaysPutForASelectionThePointerMadeOrNoChange() {
        let made = rows((1...20).map { app("App \($0)") })

        XCTAssertNil(
            ResultRows.rowToReveal(selected: 5, previousSelected: 4, pointerSelection: 5, rows: made))
        XCTAssertNil(
            ResultRows.rowToReveal(selected: 5, previousSelected: 5, pointerSelection: nil, rows: made))
        XCTAssertNil(
            ResultRows.rowToReveal(selected: nil, previousSelected: 5, pointerSelection: nil, rows: made))
    }

    func testSelectingTheAnswerDrawnInTheFieldScrollsTheListToItsTop() {
        let made = rows(
            [answer("138", to: "120 + 15%"), file("/Users/ana/a.txt"), file("/Users/ana/b.txt")],
            query: "120 + 15%")

        XCTAssertEqual(
            ResultRows.rowToReveal(selected: 0, previousSelected: 1, pointerSelection: nil, rows: made),
            0)
    }
}
