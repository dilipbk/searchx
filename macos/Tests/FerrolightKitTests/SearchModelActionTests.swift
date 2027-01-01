import XCTest

@testable import FerrolightKit

/// The list Command-K opens in place of the Results, of what can be done with
/// the selected Result, and the keys that do some of it at once. Revealing,
/// copying and opening with another app are stand-ins that record what they
/// were asked to do.
@MainActor
final class SearchModelActionTests: XCTestCase {
    private var opened: [SearchResult] = []
    private var copied: [String] = []
    private var revealed: [String] = []
    /// Each Item opened with another app, as its path and the app's name.
    private var openedWith: [String] = []
    private var pasted: [ClipboardPaste] = []
    private var dismissals = 0
    /// The folders indexed or holding a clipboard history, kept until the test
    /// ends: one freed sooner is deleted while the core still reads it.
    private var folders: [TempFolder] = []
    /// The apps macOS is said to offer for opening any file or folder.
    private var apps: [OpenWithApp] = [
        OpenWithApp(name: "TextEdit", path: "/System/Applications/TextEdit.app", isDefault: true),
        OpenWithApp(name: "Preview", path: "/System/Applications/Preview.app", isDefault: false),
    ]

    private func makeModel(core: Core) -> SearchModel {
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) },
            copy: { [unowned self] in self.copied.append($0) },
            paste: { [unowned self] in self.pasted.append($0) },
            reveal: { [unowned self] in self.revealed.append($0.locator) },
            appsToOpen: { [unowned self] _ in self.apps },
            openWith: { [unowned self] in self.openedWith.append("\($0.locator) with \($1.name)") })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        return model
    }

    /// A model over the apps given and, indexed, `tree`.
    private func makeModel(apps: [String] = ["Safari"], indexing tree: TempFolder? = nil) throws
        -> SearchModel
    {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        if let tree {
            XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)
            waitUntilWatching(core)
        }
        return makeModel(core: core)
    }

    /// A model with `report.pdf` indexed and found, selected, by "report";
    /// and the file's full path.
    private func modelWithReport() throws -> (SearchModel, String) {
        let tree = try TempFolder("model-actions")
        folders.append(tree)
        // In a folder whose name does not match "report", so the file is first.
        let report = try tree.file("Documents/report.pdf")
        let model = try makeModel(indexing: tree)
        model.query = "report"
        XCTAssertEqual(model.selectedResult?.locator, report)
        return (model, report)
    }

    func testCommandKListsWhatCanBeDoneWithTheSelectedResultWhatReturnDoesFirstAndSelected() throws {
        let (model, report) = try modelWithReport()

        XCTAssertTrue(model.toggleActions())

        let list = try XCTUnwrap(model.actionList)
        XCTAssertEqual(list.result.locator, report)
        XCTAssertEqual(
            list.actions,
            [
                .choose, .revealInFinder, .copyPath, .copyName, .openWith, .setKeys,
                .togglePreview,
            ])
        XCTAssertFalse(list.isOpenWith)
        XCTAssertEqual(list.selectedIndex, 0)
        XCTAssertEqual(list.count, 7)
    }

    func testCommandKAgainClosesTheListAndLeavesTheResultsAsTheyWere() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()
        model.toggleActions()

        XCTAssertTrue(model.toggleActions())

        XCTAssertNil(model.actionList)
        XCTAssertEqual(model.selectedIndex, 1)
        XCTAssertEqual(dismissals, 0)
    }

    func testNothingSelectedOrANoticeHasNoList() throws {
        let model = try makeModel()
        XCTAssertFalse(model.toggleActions())
        model.query = "="

        XCTAssertFalse(model.toggleActions())

        XCTAssertNil(model.actionList)
    }

    func testTheArrowsMoveThroughTheListNotTheResults() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.toggleActions()

        model.selectNext()
        model.selectNext()
        model.selectPrevious()

        XCTAssertEqual(model.actionList?.selectedIndex, 1)
        XCTAssertEqual(model.selectedIndex, 0)
        for _ in 0..<10 { model.selectNext() }
        XCTAssertEqual(model.actionList?.selectedIndex, 5)
        for _ in 0..<10 { model.selectPrevious() }
        XCTAssertEqual(model.actionList?.selectedIndex, 0)
    }

    func testReturnOnWhatReturnDoesDoesItAsIfTheListWereNotThere() throws {
        let model = try makeModel()
        model.query = "saf"
        model.toggleActions()

        model.openSelection()

        XCTAssertEqual(opened.map(\.name), ["Safari"])
        XCTAssertEqual(dismissals, 1)
        XCTAssertNil(model.actionList)
    }

    func testRevealInFinderRevealsTheItemTellsTheCoreItWasChosenAndAsksToBeDismissed() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()
        model.toggleActions()
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(revealed, ["/Applications/Notes Helper.app"])
        XCTAssertEqual(dismissals, 1)
        XCTAssertNil(model.actionList)
        XCTAssertEqual(opened, [])
        model.query = ""
        model.query = "notes"
        XCTAssertEqual(model.results.first?.name, "Notes Helper")
    }

    func testCopyPathAndCopyNameCopyTheItemsFullPathAndItsName() throws {
        let (model, report) = try modelWithReport()
        model.toggleActions()
        model.selectNext()
        model.selectNext()

        model.openSelection()
        model.query = "report"
        model.toggleActions()
        for _ in 0..<3 { model.selectNext() }
        model.openSelection()

        XCTAssertEqual(copied, [report, "report.pdf"])
        XCTAssertEqual(dismissals, 2)
        XCTAssertEqual(opened, [])
    }

    func testOpenWithListsTheAppsInPlaceOfTheActionsTheDefaultFirst() throws {
        let (model, _) = try modelWithReport()
        model.toggleActions()
        for _ in 0..<4 { model.selectNext() }

        model.openSelection()

        let list = try XCTUnwrap(model.actionList)
        XCTAssertTrue(list.isOpenWith)
        XCTAssertEqual(list.apps.map(\.name), ["TextEdit", "Preview"])
        XCTAssertEqual(list.selectedIndex, 0)
        XCTAssertEqual(list.count, 2)
        XCTAssertEqual(dismissals, 0)
    }

    func testReturnOnAnAppOpensTheItemWithItAndTellsTheCoreItWasChosen() throws {
        let (model, report) = try modelWithReport()
        model.toggleActions()
        for _ in 0..<4 { model.selectNext() }
        model.openSelection()
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(openedWith, ["\(report) with Preview"])
        XCTAssertEqual(dismissals, 1)
        XCTAssertNil(model.actionList)
        XCTAssertEqual(opened, [])
        model.query = ""
        XCTAssertEqual(model.results.map(\.locator), [report])
    }

    func testEscFromTheAppsGoesBackToTheActionsWithOpenWithSelectedThenClosesTheList() throws {
        let (model, _) = try modelWithReport()
        model.toggleActions()
        for _ in 0..<4 { model.selectNext() }
        model.openSelection()

        model.cancel()

        XCTAssertEqual(model.actionList?.isOpenWith, false)
        XCTAssertEqual(model.actionList?.selectedIndex, 4)
        model.cancel()
        XCTAssertNil(model.actionList)
        XCTAssertEqual(dismissals, 0)
        model.cancel()
        XCTAssertEqual(dismissals, 1)
    }

    func testOpenWithIsNotListedWhenMacOSOffersNoApp() throws {
        apps = []
        let (model, _) = try modelWithReport()

        model.toggleActions()

        XCTAssertEqual(
            model.actionList?.actions,
            [.choose, .revealInFinder, .copyPath, .copyName, .setKeys, .togglePreview])
    }

    func testTypingClosesTheList() throws {
        let model = try makeModel()
        model.query = "sa"
        model.toggleActions()

        model.query = "saf"

        XCTAssertNil(model.actionList)
    }

    func testAClickOnAnEntryChoosesIt() throws {
        let model = try makeModel()
        model.query = "saf"
        model.toggleActions()

        model.selectEntry(at: 3)
        XCTAssertEqual(model.actionList?.selectedIndex, 3)
        model.chooseEntry(at: 3)

        XCTAssertEqual(copied, ["Safari"])
        XCTAssertEqual(dismissals, 1)
    }

    func testTheListOfACommandThatAsksFirstRunsNothingAndTheCommandAsks() throws {
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        var ran: [SystemCommand] = []
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in }, run: { ran.append($0) })
        model.query = "restart"
        model.toggleActions()
        XCTAssertEqual(model.actionList?.actions, [.choose, .setKeys])

        model.openSelection()

        XCTAssertNil(model.actionList)
        XCTAssertEqual(model.confirming?.name, "Restart")
        XCTAssertEqual(ran, [])
    }

    func testOpeningTheListStopsACommandAsking() throws {
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "restart"
        model.openSelection()
        XCTAssertNotNil(model.confirming)

        model.toggleActions()

        XCTAssertNil(model.confirming)
    }

    func testCloseActionsClosesTheListAsHidingThePanelDoes() throws {
        let model = try makeModel()
        model.query = "saf"
        model.toggleActions()

        model.closeActions()

        XCTAssertNil(model.actionList)
    }
}

// The keys that do an action at once, with or without the list open.
extension SearchModelActionTests {
    func testRevealCopyPathAndCopyNameActOnTheSelectedResultAtOnce() throws {
        let (model, report) = try modelWithReport()

        XCTAssertTrue(model.perform(.copyName))
        model.query = "report"
        XCTAssertTrue(model.perform(.copyPath))
        model.query = "report"
        XCTAssertTrue(model.perform(.revealInFinder))

        XCTAssertEqual(copied, ["report.pdf", report])
        XCTAssertEqual(revealed, [report])
        XCTAssertEqual(dismissals, 3)
    }

    func testCopyAddressCopiesWhatAQuicklinkOpensWithItsWords() throws {
        let model = try makeModel()
        model.query = "g rust tauri"

        XCTAssertTrue(model.perform(.copyPath))

        XCTAssertEqual(copied, ["https://www.google.com/search?q=rust%20tauri"])
        XCTAssertEqual(dismissals, 1)
        model.query = "google"
        XCTAssertFalse(model.perform(.copyPath), "it has no words yet")
    }

    func testEditInSettingsAsksForTheQuicklinkAsTheSettingsHaveIt() throws {
        let model = try makeModel()
        var edited: [String] = []
        model.onEditQuicklink = { edited.append($0) }

        for query in ["g rust tauri", "google"] {
            model.query = query
            XCTAssertTrue(model.perform(.editInSettings))
        }

        let google = "https://www.google.com/search?q={query}"
        XCTAssertEqual(edited, [google, google])
        XCTAssertEqual(dismissals, 2)
        XCTAssertEqual(opened, [])
    }

    func testSetKeywordOrHotkeyAsksForTheItemAndForAQuicklinkOnItsOwnForm() throws {
        let model = try makeModel()
        var edited: [String] = []
        var asked: [SearchResult] = []
        model.onEditQuicklink = { edited.append($0) }
        model.onSetKeys = { asked.append($0) }

        for query in ["saf", "google"] {
            model.query = query
            XCTAssertTrue(model.perform(.setKeys))
        }

        XCTAssertEqual(asked.map(\.locator), ["/Applications/Safari.app"])
        XCTAssertEqual(edited, ["https://www.google.com/search?q={query}"])
        XCTAssertEqual(dismissals, 2)
        XCTAssertEqual(opened, [])
    }

    func testAnActionTheSelectedResultDoesNotHaveDoesNothing() throws {
        let model = try makeModel()
        model.query = "120 + 15%"

        XCTAssertFalse(model.perform(.revealInFinder))
        XCTAssertFalse(model.perform(.copyPath))

        XCTAssertEqual(revealed, [])
        XCTAssertEqual(copied, [])
        XCTAssertEqual(dismissals, 0)
        model.query = ""
        XCTAssertFalse(model.perform(.copyName))
    }

    func testAnActionWithTheListOpenActsOnItsResultAndClosesIt() throws {
        let model = try makeModel()
        model.query = "saf"
        model.toggleActions()

        XCTAssertTrue(model.perform(.copyName))

        XCTAssertEqual(copied, ["Safari"])
        XCTAssertNil(model.actionList)
    }

    func testPerformingOpenWithOpensTheListOfApps() throws {
        let (model, _) = try modelWithReport()

        XCTAssertTrue(model.perform(.openWith))

        XCTAssertEqual(model.actionList?.isOpenWith, true)
        XCTAssertEqual(dismissals, 0)
    }
}

// The clipboard entries' own actions, listed with their keys.
extension SearchModelActionTests {
    private func modelWithClipboard() throws -> SearchModel {
        let folder = try TempFolder("model-actions-clipboard")
        folders.append(folder)
        let core = try coreWithClipboardHistory(in: folder)
        recordText("ssh deploy@build-server.local", in: "Terminal", secondsAgo: 60, core: core)
        let model = makeModel(core: core)
        model.query = SearchModel.clipboardHistoryQuery
        XCTAssertEqual(model.results.count, 1)
        return model
    }

    func testPinFromTheListPinsTheEntryAndClosesTheList() throws {
        let model = try modelWithClipboard()
        model.toggleActions()
        XCTAssertEqual(
            model.actionList?.actions,
            [.choose, .togglePin, .delete, .saveAsSnippet, .togglePreview])
        model.selectNext()

        model.openSelection()

        XCTAssertNil(model.actionList)
        XCTAssertEqual(model.selectedResult?.clipboard?.isPinned, true)
        XCTAssertEqual(dismissals, 0)
    }

    func testAColourIsCopiedTheWayChosenAndSaidToBe() throws {
        let folder = try TempFolder("model-actions-colour")
        folders.append(folder)
        let core = try coreWithClipboardHistory(in: folder)
        recordText("#F5A524", in: "Figma", secondsAgo: 60, core: core)
        var copied: [String] = []
        let model = SearchModel(core: core, open: { _ in }, copy: { copied.append($0) })
        var said: [String] = []
        model.onCopied = { said.append($0) }
        model.query = SearchModel.clipboardHistoryQuery

        XCTAssertTrue(model.perform(.copyAs(.oklch)))

        XCTAssertEqual(copied, ["oklch(78.2% 0.158 72.3)"])
        XCTAssertEqual(said, copied)
    }

    func testDeleteFromTheListDeletesTheEntry() throws {
        let model = try modelWithClipboard()
        model.toggleActions()
        model.selectNext()
        model.selectNext()

        model.openSelection()

        XCTAssertNil(model.actionList)
        XCTAssertNil(model.selectedResult?.clipboard)
    }

    func testPasteFromTheListPastesAsReturnDoes() throws {
        let model = try modelWithClipboard()
        let entry = try XCTUnwrap(model.selectedResult?.clipboard)
        model.toggleActions()

        model.openSelection()

        XCTAssertEqual(pasted, [ClipboardPaste(entryID: entry.entryID, keepsFormatting: false)])
        XCTAssertEqual(dismissals, 1)
    }

    func testCommandPWithTheListOpenPinsAndClosesIt() throws {
        let model = try modelWithClipboard()
        model.toggleActions()

        XCTAssertTrue(model.togglePinOfSelection())

        XCTAssertNil(model.actionList)
    }
}

// The Preview, turned on and off by Command-Y and from the list, and which
// Result it shows (ADR 0012).
extension SearchModelActionTests {
    func testThePreviewIsTurnedOnAndOffAndKeptForTheNextStart() throws {
        let data = try TempFolder("model-preview")
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        XCTAssertFalse(model.showsPreview)

        model.togglePreview()

        XCTAssertTrue(model.showsPreview)
        let next = try XCTUnwrap(Core())
        XCTAssertTrue(next.setDataDirectory(data.path))
        XCTAssertTrue(SearchModel(core: next, open: { _ in }, copy: { _ in }).showsPreview)
        model.togglePreview()
        XCTAssertFalse(model.showsPreview)
        XCTAssertFalse(core.showsPreview)
    }

    // The core learns where its settings are only after the model is made, and
    // a person can change the settings file by hand.
    func testShowingThePanelReadsAgainWhetherThePreviewIsOn() throws {
        let core = try XCTUnwrap(Core())
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        core.setShowsPreview(true)

        model.panelShowing()

        XCTAssertTrue(model.showsPreview)
    }

    func testShowPreviewInTheListTurnsItOnClosesTheListAndKeepsThePanel() throws {
        let data = try TempFolder("model-preview-pick")
        folders.append(data)
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        core.replaceItems(
            kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])
        let model = makeModel(core: core)
        model.query = "saf"
        model.toggleActions()
        let entry = try XCTUnwrap(model.actionList?.actions.firstIndex(of: .togglePreview))

        model.chooseEntry(at: entry)

        XCTAssertTrue(model.showsPreview)
        XCTAssertNil(model.actionList)
        XCTAssertEqual(dismissals, 0)
        // Nothing was chosen, so nothing is learned from it.
        model.refresh()
        XCTAssertEqual(model.selectedResult?.isForgettable, false)
    }

    func testThePreviewShowsTheSelectedResultOnlyWhileItIsOn() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        XCTAssertNil(model.previewedResult)

        model.togglePreview()

        XCTAssertEqual(model.previewedResult?.name, "Notes")
        model.selectNext()
        XCTAssertEqual(model.previewedResult?.name, "Notes Helper")
    }

    func testThereIsNoPreviewWithNoResultListedAsARow() throws {
        let model = try makeModel()
        model.togglePreview()
        XCTAssertNil(model.previewedResult)
        XCTAssertFalse(model.hasPreviewPane)
        model.query = "/app zqxw"
        XCTAssertNil(model.previewedResult)
        XCTAssertFalse(model.hasPreviewPane)

        // Drawn in the field, not as a row.
        model.query = "120 + 15%"

        XCTAssertEqual(model.selectedResult?.kind, .answer)
        XCTAssertNil(model.previewedResult)
        XCTAssertFalse(model.hasPreviewPane)
    }

    // So the panel keeps its width (ADR 0012) until the down arrow selects one;
    // a Tip shows in its place meanwhile (ADR 0013, SearchModelTipTests).
    func testWithNothingTypedAndNothingSelectedThePreviewKeepsItsPlace() throws {
        let model = try makeModel()
        model.query = "saf"
        model.openSelection()
        model.query = ""
        model.togglePreview()

        XCTAssertEqual(model.results.map(\.name), ["Safari"])
        XCTAssertTrue(model.hasPreviewPane)
        XCTAssertNil(model.previewedResult)
        model.selectNext()
        XCTAssertEqual(model.previewedResult?.name, "Safari")
    }

    func testThePreviewStaysOnTheResultTheListIsAbout() throws {
        let (model, report) = try modelWithReport()
        model.togglePreview()
        model.toggleActions()

        model.selectNext()
        XCTAssertEqual(model.previewedResult?.locator, report)
        model.perform(.openWith)

        XCTAssertEqual(model.previewedResult?.locator, report)
    }
}
