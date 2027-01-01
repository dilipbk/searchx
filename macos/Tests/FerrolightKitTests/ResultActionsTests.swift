import XCTest

@testable import FerrolightKit

/// What can be done with each Result besides what Return does, how each is
/// worded, and the keys shown beside it; and how Open With orders the apps
/// macOS offers.
final class ResultActionsTests: XCTestCase {
    private func result(
        _ kind: Kind, name: String = "Report.pdf", locator: String = "/Users/ana/Report.pdf",
        copied: String = "", clipboard: ClipboardDetails? = nil, isChoosable: Bool = true
    ) -> SearchResult {
        SearchResult(
            name: name, locator: locator, kind: kind, tier: nil, copied: copied,
            clipboard: clipboard, isChoosable: isChoosable)
    }

    private func entry(
        _ content: ClipboardContentKind, pinned: Bool = false, type: ClipboardEntryType = .text
    ) -> SearchResult {
        result(
            .clipboard, name: "Invoice 2291", locator: "",
            clipboard: ClipboardDetails(
                entryID: 7, copiedAt: Date(), sourceApp: "Mail", content: content, type: type,
                isPinned: pinned))
    }

    func testAFileOrFolderCanBeOpenedRevealedCopiedAndOpenedWithAnotherApp() {
        for kind in [Kind.file, .folder] {
            XCTAssertEqual(
                ResultAction.actions(for: result(kind)),
                [
                    .choose, .revealInFinder, .copyPath, .copyName, .openWith, .setKeys,
                    .togglePreview,
                ],
                "\(kind)")
        }
    }

    func testAnAppCanBeOpenedRevealedAndCopiedButNotOpenedWithAnotherApp() {
        let safari = result(.app, name: "Safari", locator: "/Applications/Safari.app")

        XCTAssertEqual(
            ResultAction.actions(for: safari),
            [.choose, .revealInFinder, .copyPath, .copyName, .setKeys, .togglePreview])
    }

    func testASettingsPageAndACommandCanBeGivenAKeywordOrAHotkey() {
        let sound = result(
            .settingsPage, name: "Sound", locator: "x-apple.systempreferences:Sound")
        let restart = result(.command, name: "Restart", locator: "restart")

        XCTAssertEqual(ResultAction.actions(for: sound), [.choose, .setKeys])
        XCTAssertEqual(ResultAction.actions(for: restart), [.choose, .setKeys])
        XCTAssertEqual(
            ResultAction.setKeys.title(for: restart, showsPreview: false),
            "Set Keyword or Hotkey…")
        XCTAssertNil(ResultAction.setKeys.shortcut)
    }

    func testAClipboardEntryCanBePastedPinnedAndDeletedAndRichTextPastedWithItsFormatting() {
        XCTAssertEqual(ResultAction.actions(for: entry(.text)),
            [.choose, .togglePin, .delete, .saveAsSnippet, .togglePreview])
        XCTAssertEqual(
            ResultAction.actions(for: entry(.richText)),
            [.choose, .pasteWithFormatting, .togglePin, .delete, .saveAsSnippet, .togglePreview])
        XCTAssertEqual(
            ResultAction.actions(for: entry(.image)),
            [.choose, .togglePin, .delete, .togglePreview])
    }

    func testAColourCanAlsoBeCopiedEachWayItIsWritten() {
        let colour = entry(.text, type: .colour(0xF5A5_24FF))

        XCTAssertEqual(
            ResultAction.actions(for: colour),
            [
                .choose, .copyAs(.hex), .copyAs(.rgb), .copyAs(.hsl), .copyAs(.oklch),
                .togglePin, .delete, .saveAsSnippet, .togglePreview,
            ])
        XCTAssertEqual(
            ColourNotation.allCases.map {
                ResultAction.copyAs($0).title(for: colour, showsPreview: false)
            }, ["Copy as HEX", "Copy as RGB", "Copy as HSL", "Copy as OKLCH"])
        XCTAssertNil(ResultAction.copyAs(.hex).shortcut)
    }

    func testEveryOtherResultListsOnlyWhatReturnDoes() {
        let others = [
            result(.answer, name: "138", locator: "120 + 15%", copied: "138"),
            result(.suggestion, name: "saf", locator: "saf"),
            result(.scope, name: "Files", locator: "/file "),
            result(.webSearch, name: "rust", locator: "https://www.google.com/search?q=rust"),
        ]
        for other in others {
            XCTAssertEqual(ResultAction.actions(for: other), [.choose], "\(other.kind)")
        }
    }

    func testAQuicklinkOffersItsAddressOnceItHasItsWordsAndEditingAlways() {
        let ready = result(.quicklink, name: "Google", locator: "https://www.google.com/search?q=rust")
        let waiting = SearchResult(
            name: "Google", locator: "https://www.google.com/search?q={query}", kind: .quicklink,
            tier: nil, fill: "g ")

        XCTAssertEqual(ResultAction.actions(for: ready), [.choose, .copyPath, .setKeys, .editInSettings])
        XCTAssertEqual(ResultAction.actions(for: waiting), [.choose, .setKeys, .editInSettings])
        XCTAssertEqual(ResultAction.copyPath.title(for: ready, showsPreview: false), "Copy Address")
        XCTAssertEqual(
            ResultAction.editInSettings.title(for: ready, showsPreview: false), "Edit in Settings")
        XCTAssertNil(ResultAction.editInSettings.shortcut)
    }

    func testANoticeThatCannotBeChosenHasNoActions() {
        let noCalculations = result(
            .answer, name: "No calculations yet", locator: "=", isChoosable: false)
        let historyOff = result(
            .clipboard, name: "Clipboard history is off", locator: "", isChoosable: false)

        XCTAssertEqual(ResultAction.actions(for: noCalculations), [])
        XCTAssertEqual(ResultAction.actions(for: historyOff), [])
        let gone = result(.app, name: "Photoshop was not found", locator: "", isChoosable: false)
        XCTAssertEqual(ResultAction.actions(for: gone), [])
    }

    func testWhatReturnDoesIsWordedForEachKind() {
        let worded: [(SearchResult, String)] = [
            (result(.app, name: "Safari", locator: "/Applications/Safari.app"), "Open"),
            (result(.file), "Open"),
            (result(.folder, name: "Taxes", locator: "/Users/ana/Taxes"), "Open"),
            (
                result(.settingsPage, name: "Displays", locator: "x-apple.systempreferences:D"),
                "Open in System Settings"
            ),
            (result(.command, name: "Restart", locator: "restart"), "Run"),
            (result(.answer, name: "138", locator: "120 + 15%", copied: "138"), "Copy Answer"),
            (entry(.text), "Paste"),
            (result(.snippet, name: "Address", locator: "Address"), "Paste"),
            (result(.window, name: "Let Ferrolight list your windows", locator: ""), "Allow in System Settings"),
            (result(.suggestion, name: "saf", locator: "saf"), "Use Suggestion"),
            (result(.scope, name: "Files", locator: "/file "), "Search in It"),
            (result(.webSearch, name: "rust", locator: "https://www.google.com/"), "Search the Web"),
            (result(.quicklink, name: "Notes", locator: "https://notes.example/"), "Open"),
            (
                SearchResult(
                    name: "Google", locator: "https://www.google.com/search?q={query}",
                    kind: .quicklink, tier: nil, fill: "g "), "Use Quicklink"
            ),
        ]
        for (result, title) in worded {
            XCTAssertEqual(ResultAction.choose.title(for: result, showsPreview: false), title, "\(result.kind)")
        }
    }

    func testEachSecondaryActionIsWordedTheSameForEveryResult() {
        let file = result(.file)

        XCTAssertEqual(ResultAction.revealInFinder.title(for: file, showsPreview: false), "Reveal in Finder")
        XCTAssertEqual(ResultAction.copyPath.title(for: file, showsPreview: false), "Copy Path")
        XCTAssertEqual(ResultAction.copyName.title(for: file, showsPreview: false), "Copy Name")
        XCTAssertEqual(ResultAction.openWith.title(for: file, showsPreview: false), "Open With…")
        XCTAssertEqual(
            ResultAction.pasteWithFormatting.title(for: entry(.richText), showsPreview: false), "Paste with Formatting")
        XCTAssertEqual(ResultAction.delete.title(for: entry(.text), showsPreview: false), "Delete")
    }

    func testPinIsWordedUnpinForAPinnedEntry() {
        XCTAssertEqual(ResultAction.togglePin.title(for: entry(.text), showsPreview: false), "Pin")
        XCTAssertEqual(ResultAction.togglePin.title(for: entry(.text, pinned: true), showsPreview: false), "Unpin")
    }

    func testThePreviewIsWordedShowWhileItIsOffAndHideWhileItIsOn() {
        let file = result(.file)

        XCTAssertEqual(
            ResultAction.togglePreview.title(for: file, showsPreview: false), "Show Preview")
        XCTAssertEqual(
            ResultAction.togglePreview.title(for: file, showsPreview: true), "Hide Preview")
    }

    func testEachActionShowsTheKeysThatDoItAtOnceAndOpenWithNone() {
        let shortcuts: [(ResultAction, String?)] = [
            (.choose, "↩"), (.revealInFinder, "⌘↩"), (.copyPath, "⌥⌘C"), (.copyName, "⇧⌘C"),
            (.openWith, nil), (.pasteWithFormatting, "⌥↩"), (.togglePin, "⌘P"),
            (.delete, "⌘⌫"), (.togglePreview, "⌘Y"),
        ]
        for (action, shortcut) in shortcuts {
            XCTAssertEqual(action.shortcut, shortcut, "\(action)")
        }
    }

    func testOpenWithListsTheDefaultAppFirstThenTheOthersByNameEachOnce() {
        let textEdit = OpenWithApp(
            name: "TextEdit", path: "/System/Applications/TextEdit.app", isDefault: true)
        let preview = OpenWithApp(
            name: "Preview", path: "/System/Applications/Preview.app", isDefault: false)
        let code = OpenWithApp(
            name: "Visual Studio Code", path: "/Applications/Visual Studio Code.app",
            isDefault: false)
        let books = OpenWithApp(
            name: "books", path: "/System/Applications/Books.app", isDefault: false)

        XCTAssertEqual(
            OpenWithApp.ordered([code, preview, textEdit, books, preview]),
            [textEdit, books, preview, code])
    }
}
