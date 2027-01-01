import AppKit
import XCTest

@testable import FerrolightKit

/// Snippets (ADR 0021): kept in the settings, filled in, pasted, copied and made
/// of a copied text. The pasteboard and the app in front are stand-ins. What the
/// core finds and fills in is specified in Rust.
@MainActor
final class SnippetTests: XCTestCase {
    private var data: TempFolder!
    private var core: Core!
    private var model: SearchModel!
    /// What the model asked for, in order.
    private var asked: [String] = []
    private var clipboard: String?
    private var clipboardReads = 0
    private var failing: ActionFailure?
    private var failuresTold = 0

    private let address = Snippet(
        name: "Address", text: "12 Example Street\nKathmandu", keyword: "addr",
        hotkey: "Option+Shift+A")
    private let quote = Snippet(name: "Quote", text: "> {clipboard}", hotkey: "Option+Shift+Q")
    private let log = Snippet(name: "Log entry", text: "{isodate}: ")

    override func setUp() async throws {
        data = try TempFolder("snippets")
        core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        for snippet in [address, quote, log] {
            XCTAssertEqual(core.changeSnippet(named: nil, to: snippet), .saved)
        }
        model = SearchModel(
            core: core, open: { _ in }, copy: { [unowned self] in self.asked.append("copy \($0)") },
            pasteText: { [unowned self] in
                self.asked.append("paste \($0)")
                if let failing = self.failing { self.model.fail(failing) }
            },
            clipboardText: { [unowned self] in
                self.clipboardReads += 1
                return self.clipboard
            })
        model.onDismiss = { [unowned self] in self.asked.append("dismiss") }
        model.onCopied = { [unowned self] in self.asked.append("say \($0)") }
        model.onFailure = { [unowned self] in self.failuresTold += 1 }
        model.onEditSnippet = { [unowned self] in self.asked.append("edit \($0) \($1)") }
        model.onSaveAsSnippet = { [unowned self] in self.asked.append("save \($0)") }
    }

    private func isLearned(_ query: String) -> Bool {
        model.query = ""
        model.query = query
        return model.results.first?.isForgettable == true
    }

    // MARK: The settings

    func testSnippetsAreAddedChangedRemovedAndRefusedWithTheReason() throws {
        XCTAssertEqual(core.settings()?.snippets, [address, log, quote], "by name")

        var home = address
        home.name = "Home"
        home.hotkey = ""
        XCTAssertEqual(core.changeSnippet(named: "Address", to: home), .saved)
        XCTAssertEqual(core.settings()?.snippets, [home, log, quote])

        XCTAssertEqual(core.changeSnippet(named: nil, to: Snippet(name: "home", text: "x")), .invalid)
        XCTAssertNotNil(core.settings()?.refusal)

        XCTAssertEqual(core.changeSnippet(named: "Home", to: nil), .saved)
        XCTAssertEqual(core.settings()?.snippets, [log, quote])
    }

    func testItsHotkeyIsRegisteredWithTheOthers() {
        XCTAssertEqual(core.settings()?.itemHotKeys, ["Option+Shift+A", "Option+Shift+Q"])
        XCTAssertEqual(core.pressed("Option+Shift+A")?.locator, "Address")
        XCTAssertEqual(core.pressed("Option+Shift+A")?.kind, .snippet)
    }

    // MARK: Filling in

    func testDatesAreWrittenAsTheSystemWritesThem() throws {
        let utc = try XCTUnwrap(TimeZone(identifier: "UTC"))
        let new = Date(timeIntervalSince1970: 1_798_815_900)  // 2027-01-01 15:05 UTC
        let british = SnippetFilling(
            now: new, locale: Locale(identifier: "en_GB"), timeZone: utc)
        let american = SnippetFilling(
            now: new, locale: Locale(identifier: "en_US"), timeZone: utc)

        XCTAssertEqual(british.date, "1 Jan 2027")
        XCTAssertEqual(british.time, "15:05")
        XCTAssertEqual(british.isoDate, "2027-01-01")
        XCTAssertEqual(american.date, "Jan 1, 2027")
        XCTAssertEqual(american.time, "3:05 PM", "with a space that every form takes")
        XCTAssertEqual(american.isoDate, "2027-01-01")
        XCTAssertNil(british.clipboard)
    }

    func testTheIsoDateIsTodayHereAndNotInGreenwich() throws {
        let nepal = try XCTUnwrap(TimeZone(identifier: "Asia/Kathmandu"))
        let late = Date(timeIntervalSince1970: 1_798_831_800)  // 2027-01-01 19:30 UTC

        XCTAssertEqual(SnippetFilling(now: late, timeZone: nepal).isoDate, "2027-01-02")
    }

    func testTheCoreFillsInASnippetAndSaysWhetherItAsksForTheClipboard() {
        var filling = SnippetFilling()
        XCTAssertEqual(
            core.fillSnippet(named: "Quote", with: filling),
            FilledSnippet(text: "> {clipboard}", asksForClipboard: true))
        filling.clipboard = "Naïve café"
        XCTAssertEqual(
            core.fillSnippet(named: "Quote", with: filling),
            FilledSnippet(text: "> Naïve café", asksForClipboard: true))
        filling.isoDate = "2027-01-01"
        XCTAssertEqual(
            core.fillSnippet(named: "Log entry", with: filling),
            FilledSnippet(text: "2027-01-01: ", asksForClipboard: false))
        XCTAssertNil(core.fillSnippet(named: "Nothing", with: filling))
    }

    // MARK: What is written to paste it

    func testItIsWrittenAsPlainTextMarkedForEveryHistoryToSkip() {
        let written = ClipboardPaster.items(forSnippet: "12 Example Street\nKathmandu")

        XCTAssertEqual(written.count, 1)
        XCTAssertEqual(written[0].string(forType: .string), "12 Example Street\nKathmandu")
        for mark in [
            PasteboardTypes.ferrolight, PasteboardTypes.transient, PasteboardTypes.autoGenerated,
        ] {
            XCTAssertNotNil(written[0].data(forType: NSPasteboard.PasteboardType(mark)), mark)
        }
    }

    // MARK: Its row

    func testItsRowSaysItsKeywordAndTheStartOfItsText() throws {
        model.query = "addr"
        let result = try XCTUnwrap(model.selectedResult)

        let row = try XCTUnwrap(
            ResultRows.make(
                results: [result], query: "addr", selectedIndex: 0, confirming: nil,
                showsShortcuts: false, home: "/Users/ana"
            ).first)

        XCTAssertEqual(row.title, .plain("Address"))
        XCTAssertEqual(row.subtitle, "addr · 12 Example Street Kathmandu")
        XCTAssertEqual(row.subtitleTruncation, .tail)
        XCTAssertEqual(row.icon, .symbol("text.insert"))
        XCTAssertEqual(row.keyHint, "↵ Paste · ⌘K Actions")
        XCTAssertEqual(row.kindLabel, "Snippet")
    }

    func testTheNoticeThatThereAreNoneIsNoWarning() throws {
        for name in ["Address", "Quote", "Log entry"] {
            XCTAssertEqual(core.changeSnippet(named: name, to: nil), .saved)
        }
        let notice = try XCTUnwrap(core.search("/snippet ", limit: 5).first)

        XCTAssertEqual(notice.name, "No Snippets yet")
        XCTAssertFalse(notice.isChoosable)
        XCTAssertEqual(ResultRows.icon(of: notice), .symbol("text.insert"))
        XCTAssertEqual(ResultAction.actions(for: notice), [])
    }

    // MARK: Pasting

    func testReturnHidesThePanelThenPastesItAndLearnsIt() {
        model.query = "addr"

        model.openSelection()

        XCTAssertEqual(asked, ["dismiss", "paste 12 Example Street\nKathmandu"])
        XCTAssertEqual(clipboardReads, 0, "it does not ask for the clipboard")
        XCTAssertTrue(isLearned("addr"))
    }

    func testTheTextOnTheClipboardIsFilledIn() {
        clipboard = "{date} as copied"
        model.query = "quote"

        model.openSelection()

        XCTAssertEqual(asked, ["dismiss", "paste > {date} as copied"])
    }

    func testWithNoTextOnTheClipboardNothingIsPastedAndItsRowSaysSo() {
        for nothing in [nil, ""] {
            clipboard = nothing
            model.query = "quote"

            model.openSelection()

            XCTAssertEqual(model.failure, .noClipboardText)
            XCTAssertEqual(asked, [])
            XCTAssertFalse(isLearned("quote"))
        }
    }

    func testItsHotkeyPastesItWithoutThePanel() throws {
        model.press(try XCTUnwrap(core.pressed("Option+Shift+A")))

        XCTAssertEqual(asked, ["dismiss", "paste 12 Example Street\nKathmandu"])
        XCTAssertEqual(failuresTold, 0)
        XCTAssertTrue(isLearned("/snippet "), "it was a use of it")
    }

    func testItsHotkeyShowsThePanelOnlyToSayWhatStopsIt() throws {
        model.press(try XCTUnwrap(core.pressed("Option+Shift+Q")))

        XCTAssertEqual(asked, [])
        XCTAssertEqual(failuresTold, 1)
        XCTAssertEqual(model.failure, .noClipboardText)
        XCTAssertEqual(model.results.map(\.name), ["Quote"])
        XCTAssertEqual(model.selectedIndex, 0)

        clipboard = "Now there is"
        model.openSelection()
        XCTAssertEqual(asked, ["dismiss", "paste > Now there is"])
    }

    func testWhatTheClipboardDidNotTakeIsSaidAndNotLearned() {
        failing = ActionFailure(what: "Couldn't paste it", why: "Try again")
        model.query = "addr"

        model.openSelection()

        XCTAssertEqual(model.failure, failing)
        XCTAssertEqual(failuresTold, 1)
        XCTAssertFalse(isLearned("addr"))
    }

    func testOneRemovedSinceItWasListedSaysSo() {
        model.query = "addr"
        XCTAssertEqual(core.changeSnippet(named: "Address", to: nil), .saved)

        XCTAssertTrue(model.perform(.copyText))

        XCTAssertEqual(asked, [])
        XCTAssertEqual(model.failure?.what, "Couldn't find Address")
    }

    // MARK: Command-K

    func testCommandKCopiesItAndChangesItInSettings() {
        model.query = "addr"
        XCTAssertTrue(model.toggleActions())
        XCTAssertEqual(
            model.actionList?.actions,
            [.choose, .copyText, .setKeys, .editInSettings, .togglePreview])
        model.closeActions()

        XCTAssertTrue(model.perform(.copyText))
        XCTAssertTrue(model.perform(.setKeys))
        XCTAssertTrue(model.perform(.editInSettings))

        XCTAssertEqual(
            asked,
            [
                "copy 12 Example Street\nKathmandu", "say Address", "dismiss",
                "dismiss", "edit Address true", "dismiss", "edit Address false",
            ])
    }

    func testACopiedTextIsSavedAsASnippet() throws {
        XCTAssertEqual(
            core.openClipboard(directory: data.path, key: Data(repeating: 7, count: 32)), .opened)
        _ = core.recordClipboard(
            Copied(content: .text("Kind regards,\nAna"), copiedAt: Date()))
        model.query = "/clipboard "
        XCTAssertEqual(
            ResultAction.saveAsSnippet.title(
                for: try XCTUnwrap(model.selectedResult), showsPreview: false), "Save as Snippet…")

        XCTAssertTrue(model.perform(.saveAsSnippet))

        XCTAssertEqual(asked, ["dismiss", "save Kind regards,\nAna"])
    }

    // MARK: The Preview

    func testThePreviewShowsItFilledInButNotWithWhatIsCopied() {
        clipboard = "secret"
        model.togglePreview()
        let loader = PreviewLoader(model: model)
        model.query = "quote"

        loader.begin()

        XCTAssertEqual(
            loader.loaded?.content, .text(LongText("> {clipboard}", isFixedWidth: false)))
        XCTAssertEqual(clipboardReads, 0)
        loader.forget()
    }

    // MARK: Settings

    func testASnippetIsAddedOfACopiedTextAndChanged() throws {
        let settings = try XCTUnwrap(SettingsModel(core: core, home: "/Users/ana"))
        var changes = 0
        settings.onChange = { changes += 1 }

        settings.addSnippet(text: "Kind regards,\nAna")
        settings.saveSnippet()
        XCTAssertEqual(settings.notice?.key, SettingKey.snippets, "it has no name")
        XCTAssertEqual(settings.snippetEdit?.snippet.text, "Kind regards,\nAna", "as it was typed")
        settings.snippetEdit?.snippet.name = "Regards"
        settings.startRecordingHotKey(SettingKey.snippets)
        settings.recordHotKey(keyCode: 15, modifiers: [.option, .shift])  // R
        XCTAssertEqual(settings.hotKey(SettingKey.snippets), "Option+Shift+R")
        settings.saveSnippet()

        let regards = Snippet(
            name: "Regards", text: "Kind regards,\nAna", hotkey: "Option+Shift+R")
        XCTAssertNil(settings.snippetEdit)
        XCTAssertNil(settings.notice)
        XCTAssertEqual(settings.settings.snippets, [address, log, quote, regards])
        XCTAssertEqual(changes, 1)

        settings.editSnippet(named: "Regards", startingAtKeyword: true)
        XCTAssertEqual(settings.snippetEdit?.startsAtKeyword, true)
        settings.removeHotKey(SettingKey.snippets)
        XCTAssertEqual(settings.snippetEdit?.snippet.hotkey, "")
        settings.cancelSnippet()
        XCTAssertEqual(settings.settings.snippets.last, regards)

        settings.editSnippet(named: "Not there")
        XCTAssertNil(settings.snippetEdit)
    }

    func testASnippetBeingTypedIsKeptWhenThePanelAsksForAnother() throws {
        let settings = try XCTUnwrap(SettingsModel(core: core, home: "/Users/ana"))
        settings.addSnippet()
        settings.snippetEdit?.snippet.text = "A long reply"

        settings.addSnippet(text: "copied")
        settings.editSnippet(named: "Address")

        XCTAssertEqual(settings.snippetEdit?.snippet.text, "A long reply")
        XCTAssertEqual(settings.notice?.text, "Save or cancel this one first.")
        settings.cancelSnippet()
        XCTAssertNil(settings.notice)
    }

    func testResettingEndsTheOfferToUndo() throws {
        for name in ["Address", "Quote"] {
            XCTAssertEqual(core.changeSnippet(named: name, to: nil), .saved)
        }
        let settings = try XCTUnwrap(SettingsModel(core: core, home: "/Users/ana"))
        settings.removeSnippet(named: "Log entry")
        XCTAssertNotNil(settings.removedSnippet)

        settings.reset()

        XCTAssertNil(settings.removedSnippet)
    }

    func testOneRemovedIsPutBackByUndoUntilTheListChangesAgain() throws {
        let settings = try XCTUnwrap(SettingsModel(core: core, home: "/Users/ana"))

        settings.removeSnippet(named: "Log entry")
        XCTAssertEqual(settings.settings.snippets, [address, quote])
        XCTAssertEqual(
            settings.removedSnippet, SettingsModel.RemovedSnippet(snippet: log, index: 1))
        settings.setTheme(.dark)
        XCTAssertNotNil(settings.removedSnippet, "the list is as it was")
        settings.undoRemovingSnippet()
        XCTAssertEqual(settings.settings.snippets, [address, log, quote])
        XCTAssertNil(settings.removedSnippet)

        settings.removeSnippet(named: "Log entry")
        settings.removeSnippet(named: "Quote")
        XCTAssertEqual(settings.removedSnippet?.snippet, quote)
        settings.addSnippet(text: "x")
        settings.snippetEdit?.snippet.name = "X"
        settings.saveSnippet()
        XCTAssertNil(settings.removedSnippet)
    }
}
