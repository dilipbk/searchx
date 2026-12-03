import AppKit
import XCTest

@testable import FerrolightKit

/// The window is checked by screenshots and on a real Mac; these only guard how
/// the panel is built, as they did before it showed real Results.
@MainActor
final class SearchPanelTests: XCTestCase {
    private func makePanel(apps: [String] = []) throws -> (SearchPanel, SearchModel) {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        return (SearchPanel(model: model, icons: .placeholder), model)
    }

    func testIsABorderlessFloatingPanelThatCanTakeTheKeyboard() throws {
        let (panel, _) = try makePanel()
        XCTAssertTrue(panel.styleMask.contains(.borderless))
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertTrue(panel.isFloatingPanel)
        XCTAssertEqual(panel.level, .floating)
        XCTAssertTrue(panel.canBecomeKey)
        XCTAssertTrue(panel.collectionBehavior.contains(.canJoinAllSpaces))
        XCTAssertTrue(panel.collectionBehavior.contains(.fullScreenAuxiliary))
        XCTAssertFalse(panel.isVisible)
    }

    func testIsSizedToItsContent() throws {
        let (panel, _) = try makePanel()
        XCTAssertEqual(panel.frame.width, SearchView.width)
        XCTAssertGreaterThan(panel.frame.height, 0)
    }

    func testGrowsWithItsRows() throws {
        let (panel, model) = try makePanel(apps: ["App 1", "App 2", "App 3"])
        let empty = panel.frame.height

        model.query = "app"

        XCTAssertGreaterThan(panel.frame.height, empty)
    }

    func testTakesNoRowForAnInstantAnswerDrawnInTheField() throws {
        let (panel, model) = try makePanel(apps: ["App 1"])

        model.query = "120 + 15%"

        XCTAssertEqual(model.results.map(\.kind), [.answer])
        XCTAssertEqual(panel.frame.height, SearchView.fieldHeight)
    }
}

// The usual text shortcuts in the search field. The app has no Edit menu, so the
// panel turns them into the standard text actions itself.
extension SearchPanelTests {
    private func keyDown(_ characters: String, _ modifiers: NSEvent.ModifierFlags) throws
        -> NSEvent
    {
        try XCTUnwrap(
            NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: modifiers, timestamp: 0,
                windowNumber: 0, context: nil, characters: characters,
                charactersIgnoringModifiers: characters, isARepeat: false, keyCode: 0))
    }

    /// Types `query` into the model and makes the panel's search field the
    /// first responder, as showing the panel does, with the caret after the
    /// Query; returns the field editor. The panel is never shown.
    private func editQuery(_ query: String, in panel: SearchPanel, model: SearchModel) throws
        -> NSTextView
    {
        model.query = query
        panel.contentView?.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        let field = try XCTUnwrap(panel.queryField, "the panel has no search field")
        XCTAssertTrue(panel.makeFirstResponder(field))
        let editor = try XCTUnwrap(field.currentEditor() as? NSTextView)
        XCTAssertEqual(editor.string, query)
        editor.setSelectedRange(NSRange(location: (query as NSString).length, length: 0))
        return editor
    }

    func testTheTextShortcutsStandForTheStandardTextActions() throws {
        let shortcuts: [(String, NSEvent.ModifierFlags, Selector?)] = [
            ("a", [.command], #selector(NSText.selectAll(_:))),
            ("c", [.command], #selector(NSText.copy(_:))),
            ("x", [.command], #selector(NSText.cut(_:))),
            ("v", [.command], #selector(NSText.paste(_:))),
            ("z", [.command], Selector(("undo:"))),
            ("Z", [.command, .shift], Selector(("redo:"))),
            ("k", [.command], nil),
            ("a", [], nil),
            ("a", [.control], nil),
            ("c", [.command, .option], nil),
        ]
        for (key, modifiers, action) in shortcuts {
            let event = try keyDown(key, modifiers)
            XCTAssertEqual(
                SearchPanel.textAction(for: event), action, "\(key) with \(modifiers.rawValue)")
        }
    }

    func testCommandASelectsTheWholeQuery() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        let editor = try editQuery("saf", in: panel, model: model)
        let commandA = try keyDown("a", [.command])

        XCTAssertTrue(panel.performKeyEquivalent(with: commandA))

        XCTAssertEqual(editor.selectedRange(), NSRange(location: 0, length: 3))
    }

    func testCommandZUndoesTypingAndShiftCommandZRedoesIt() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        let editor = try editQuery("saf", in: panel, model: model)
        editor.insertText("e", replacementRange: editor.selectedRange())
        // The typing's undo group closes at the end of the run loop's pass, as
        // after each key pressed.
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        XCTAssertEqual(model.query, "safe")
        let commandZ = try keyDown("z", [.command])
        let shiftCommandZ = try keyDown("Z", [.command, .shift])

        XCTAssertTrue(panel.performKeyEquivalent(with: commandZ))
        XCTAssertEqual(editor.string, "saf")
        XCTAssertEqual(model.query, "saf")

        XCTAssertTrue(panel.performKeyEquivalent(with: shiftCommandZ))
        XCTAssertEqual(editor.string, "safe")
        XCTAssertEqual(model.query, "safe")
    }

    func testOtherCommandKeysAreLeftToTheRestOfTheApp() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        let editor = try editQuery("saf", in: panel, model: model)
        let commandK = try keyDown("k", [.command])

        XCTAssertFalse(panel.performKeyEquivalent(with: commandK))

        XCTAssertEqual(editor.string, "saf")
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 3, length: 0))
    }
}

// Command-P and Command-Delete on a selected clipboard entry.
extension SearchPanelTests {
    func testCommandPAndCommandDeleteStandForPinningAndDeleting() throws {
        let keys: [(String, NSEvent.ModifierFlags, SearchPanel.ClipboardKey?)] = [
            ("p", [.command], .pin),
            ("\u{7F}", [.command], .delete),
            ("p", [], nil),
            ("p", [.command, .shift], nil),
            ("\u{7F}", [], nil),
            ("\u{7F}", [.command, .option], nil),
        ]
        for (key, modifiers, expected) in keys {
            let event = try keyDown(key, modifiers)
            XCTAssertEqual(
                SearchPanel.clipboardKey(for: event), expected,
                "\(key.unicodeScalars.first!.value) with \(modifiers.rawValue)")
        }
    }

    func testShiftCommandDeleteIsTheForgetKey() throws {
        let keys: [(String, NSEvent.ModifierFlags, Bool)] = [
            ("\u{7F}", [.command, .shift], true),
            ("\u{7F}", [.command], false),
            ("\u{7F}", [.command, .shift, .option], false),
            ("\u{7F}", [.shift], false),
            ("d", [.command, .shift], false),
        ]
        for (key, modifiers, expected) in keys {
            let event = try keyDown(key, modifiers)
            XCTAssertEqual(
                SearchPanel.isForgetKey(event), expected,
                "\(key.unicodeScalars.first!.value) with \(modifiers.rawValue)")
        }
    }

    func testShiftCommandDeleteForgetsThePickOfTheSelection() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Helper"].map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "notes"
        model.selectNext()
        model.openSelection()
        model.query = "notes"
        XCTAssertEqual(model.results.first?.name, "Notes Helper")

        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("\u{7F}", [.command, .shift])))

        XCTAssertEqual(model.results.map(\.name), ["Notes", "Notes Helper"])
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")
    }

    /// The search field's keys, as its field editor hands them to the model.
    private func command(
        _ selector: Selector, model: SearchModel, caretAt location: Int = 0
    ) -> Bool {
        let editor = NSTextView()
        editor.string = model.fieldText
        editor.setSelectedRange(NSRange(location: location, length: 0))
        return QueryField.Coordinator(model: model).control(
            NSTextField(), textView: editor, doCommandBy: selector)
    }

    func testBackspaceAtTheStartOfTheFieldRemovesTheScopeChip() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "/app saf"

        // Not at the start: the field deletes a character as usual.
        XCTAssertFalse(
            command(#selector(NSResponder.deleteBackward(_:)), model: model, caretAt: 3))
        XCTAssertEqual(model.query, "/app saf")

        XCTAssertTrue(command(#selector(NSResponder.deleteBackward(_:)), model: model))
        XCTAssertEqual(model.query, "saf")
        // With no chip, Backspace is the field's own.
        XCTAssertFalse(command(#selector(NSResponder.deleteBackward(_:)), model: model))
    }

    func testTabAcceptsTheCompletionAndOtherwiseDoesNothing() throws {
        let core = try XCTUnwrap(Core())
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "/fi"

        XCTAssertTrue(command(#selector(NSResponder.insertTab(_:)), model: model, caretAt: 3))
        XCTAssertEqual(model.query, "/file ")
        XCTAssertTrue(command(#selector(NSResponder.insertTab(_:)), model: model))
        XCTAssertEqual(model.query, "/file ")
    }

    func testCommandPPinsAndCommandDeleteDeletesTheSelectedClipboardEntry() throws {
        let folder = try TempFolder("panel-clip")
        let core = try coreWithClipboardHistory(in: folder)
        recordText("older", in: "Notes", secondsAgo: 20, core: core)
        recordText("newer", in: "Notes", secondsAgo: 10, core: core)
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "/clipboard"
        model.select(at: 1)

        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("p", [.command])))
        XCTAssertEqual(model.results.map(\.name), ["older", "newer"])
        XCTAssertEqual(model.selectedResult?.clipboard?.isPinned, true)

        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("\u{7F}", [.command])))
        XCTAssertEqual(model.results.map(\.name), ["newer"])
    }

    func testCommandDeleteWithAnAppSelectedIsLeftToTheSearchField() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        let editor = try editQuery("saf", in: panel, model: model)

        XCTAssertFalse(panel.performKeyEquivalent(with: try keyDown("\u{7F}", [.command])))

        XCTAssertEqual(editor.string, "saf")
        XCTAssertEqual(model.results.map(\.name), ["Safari"])
    }
}

// A click on the Instant Answer drawn in the search field. Only the panel's own
// handling is exercised: the events never reach AppKit's mouse tracking, which
// would wait for real events.
extension SearchPanelTests {
    private func mouse(_ type: NSEvent.EventType, at point: NSPoint) throws -> NSEvent {
        try XCTUnwrap(
            NSEvent.mouseEvent(
                with: type, location: point, modifierFlags: [], timestamp: 0, windowNumber: 0,
                context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
    }

    func testAClickOnTheAnswerDrawnInTheFieldCopiesItAndAsksToBeDismissed() throws {
        let core = try XCTUnwrap(Core())
        var copied: [String] = []
        var dismissals = 0
        let model = SearchModel(core: core, open: { _ in }, copy: { copied.append($0) })
        model.onDismiss = { dismissals += 1 }
        let panel = SearchPanel(model: model, icons: .placeholder)
        _ = try editQuery("120 + 15%", in: panel, model: model)
        let field = try XCTUnwrap(panel.queryField)
        // Just inside the end of "120 + 15%  = 138", on the answer.
        let answerEnd = SearchView.answerEnd(
            query: "120 + 15%", answer: "138", font: SearchView.fieldFont)
        let onAnswer = field.convert(NSPoint(x: answerEnd - 10, y: field.bounds.midY), to: nil)
        let press = try mouse(.leftMouseDown, at: onAnswer)
        let release = try mouse(.leftMouseUp, at: onAnswer)

        panel.sendEvent(press)
        panel.sendEvent(release)

        XCTAssertEqual(copied, ["138"])
        XCTAssertEqual(dismissals, 1)
    }
}
