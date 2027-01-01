import AppKit
import Carbon.HIToolbox
import SwiftUI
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

    func testHidingThePanelDropsTheQuestionACommandAsked() throws {
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        var ran: [SystemCommand] = []
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in }, run: { ran.append($0) })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "restart"
        model.openSelection()
        XCTAssertNotNil(model.confirming)

        panel.hide()

        XCTAssertNil(model.confirming)
        model.openSelection()
        XCTAssertEqual(ran, [])
    }

    func testIsSizedToItsContent() throws {
        let (panel, _) = try makePanel()
        XCTAssertEqual(panel.frame.width, SearchView.width)
        XCTAssertGreaterThan(panel.frame.height, 0)
    }

    // The look (ADR 0010).

    func testIsRegularUntintedGlassWithRoundCornersHoldingTheSearchView() throws {
        let (panel, _) = try makePanel()
        let glass = try XCTUnwrap(panel.glass)
        XCTAssertEqual(glass.style, .regular)
        XCTAssertNil(glass.tintColor)
        XCTAssertEqual(glass.cornerRadius, 28)
        let veil = try XCTUnwrap(glass.contentView as? LegibilityVeil)
        XCTAssertTrue(veil.content is NSHostingView<SearchView>)
    }

    // The SearchView lies on a veil inside the glass, which keeps its text
    // readable over a bright wallpaper, and fills it as the panel grows.
    func testTheSearchViewLiesOnAVeilThatFillsTheGlass() throws {
        let (panel, model) = try makePanel(apps: ["Safari", "Safari Technology Preview"])
        let glass = try XCTUnwrap(panel.glass)
        let veil = try XCTUnwrap(glass.contentView as? LegibilityVeil)
        model.query = "saf"
        panel.contentView?.layoutSubtreeIfNeeded()
        XCTAssertEqual(veil.frame, glass.bounds)
        XCTAssertEqual(veil.content.frame, veil.bounds)
        XCTAssertTrue(veil.wantsLayer)
    }

    // Bare glass as a borderless window's content view leaves the window
    // square: macOS shades the corners outside the glass and shadows the
    // square outline. A view clipped to the glass's shape holds it instead,
    // so the window is transparent outside the round corners.
    func testTheWindowIsCutToTheGlassShapeSoItsCornersAreClear() throws {
        let (panel, _) = try makePanel()
        let content = try XCTUnwrap(panel.contentView)
        XCTAssertFalse(content is NSGlassEffectView)
        let layer = try XCTUnwrap(content.layer)
        XCTAssertTrue(layer.masksToBounds)
        XCTAssertEqual(layer.cornerRadius, SearchView.cornerRadius)
        XCTAssertEqual(layer.cornerCurve, .continuous)
        let glass = try XCTUnwrap(panel.glass)
        XCTAssertTrue(glass.superview === content)
        XCTAssertFalse(panel.isOpaque)
        XCTAssertEqual(panel.backgroundColor, .clear)
    }

    // The window's shadow draws a dark hairline round the glass's edge.
    func testCastsNoWindowShadow() throws {
        let (panel, _) = try makePanel()
        XCTAssertFalse(panel.hasShadow)
    }

    func testTheGlassFillsTheWindowAsItsHeightChanges() throws {
        let (panel, model) = try makePanel(apps: ["Safari", "Safari Technology Preview"])
        let content = try XCTUnwrap(panel.contentView)
        let glass = try XCTUnwrap(panel.glass)
        XCTAssertEqual(glass.frame, content.bounds)

        model.query = "saf"

        XCTAssertGreaterThan(content.bounds.height, SearchView.height(resultCount: 0, showsNoMatches: false))
        XCTAssertEqual(glass.frame, content.bounds)
    }

    func testTheCaretIsHeat() throws {
        let (panel, model) = try makePanel()
        let editor = try editQuery("saf", in: panel, model: model)
        XCTAssertEqual(editor.insertionPointColor, Heat.color)
    }

    func testEveryKeyTypedAsThePanelIsSummonedLandsInTheField() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        defer { panel.hide() }

        panel.show()
        // Typed at once, with no pass of the run loop between the summon and the keys.
        for character in "safari" {
            panel.sendEvent(try keyDown(String(character), []))
        }

        XCTAssertEqual(model.fieldText, "safari")
        XCTAssertEqual(panel.frame.width, SearchView.width)
    }

    func testGrowsWithItsRows() throws {
        let (panel, model) = try makePanel(apps: ["App 1", "App 2", "App 3"])
        let empty = panel.frame.height

        model.query = "ap"

        XCTAssertGreaterThan(panel.frame.height, empty)
    }

    func testRunsEachResizeThroughItsResizingSoTheMeasurementCanTimeIt() throws {
        let (panel, model) = try makePanel(apps: ["App 1", "App 2", "App 3"])
        var resizes = 0
        panel.resizing = { resize in
            resizes += 1
            resize()
        }
        let empty = panel.frame.height

        model.query = "ap"
        XCTAssertEqual(resizes, 1)
        XCTAssertGreaterThan(panel.frame.height, empty)

        // The same three rows: the height is unchanged, so nothing is resized.
        model.query = "ap"
        XCTAssertEqual(resizes, 1)

        model.query = ""
        XCTAssertEqual(resizes, 2)
        XCTAssertEqual(panel.frame.height, empty)
    }

    func testATypedQueryResizesTheWindowOnceToItsResults() throws {
        let (panel, model) = try makePanel(apps: ["App 1", "App 2", "App 3"])
        var heights: [CGFloat] = []
        panel.resizing = { [unowned panel] resize in
            resize()
            heights.append(panel.frame.height)
        }

        model.query = "ap"

        // Not first to the height that says nothing was found, then to the rows:
        // the three apps, and Google Maps, a Quicklink with "ap" in its name.
        XCTAssertEqual(heights, [SearchView.height(resultCount: 4, showsNoMatches: false)])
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
    private func editQuery(
        _ query: String, expecting text: String? = nil, in panel: SearchPanel, model: SearchModel
    ) throws -> NSTextView {
        model.query = query
        panel.contentView?.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        let field = try XCTUnwrap(panel.queryField, "the panel has no search field")
        XCTAssertTrue(panel.makeFirstResponder(field))
        let editor = try XCTUnwrap(field.currentEditor() as? NSTextView)
        XCTAssertEqual(editor.string, text ?? query)
        editor.setSelectedRange(NSRange(location: (editor.string as NSString).length, length: 0))
        return editor
    }

    /// The greys of the search field of `panel` as it is drawn now.
    private func fieldPixels(of panel: SearchPanel) throws -> [CGFloat] {
        let field = try XCTUnwrap(panel.queryField)
        // The caret would blink in some pictures and not in others.
        (field.currentEditor() as? NSTextView)?.insertionPointColor = .clear
        panel.contentView?.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        let bitmap = try XCTUnwrap(field.bitmapImageRepForCachingDisplay(in: field.bounds))
        field.cacheDisplay(in: field.bounds, to: bitmap)
        // The words' own width: the field's changes with what is at its right.
        return (0..<min(bitmap.pixelsWide, 300)).flatMap { x in
            (0..<bitmap.pixelsHigh).map { y in
                (bitmap.colorAt(x: x, y: y)?.usingColorSpace(.sRGB)).map {
                    $0.alphaComponent * (1 - $0.brightnessComponent / 2)
                } ?? 0
            }
        }
    }

    /// Checks that `panel` draws the placeholder of `query`, as a panel opened
    /// on it does, and not the one of `other`.
    private func assertPlaceholder(
        drawnIn panel: SearchPanel, isThatOf query: String, not other: String,
        line: UInt = #line
    ) throws {
        func opened(on query: String) throws -> [CGFloat] {
            let (panel, model) = try makePanel()
            _ = try editQuery(query, expecting: "", in: panel, model: model)
            return try fieldPixels(of: panel)
        }
        func difference(_ one: [CGFloat], _ other: [CGFloat]) -> CGFloat {
            zip(one, other).reduce(0) { $0 + abs($1.0 - $1.1) }
        }
        let expected = try opened(on: query)
        let apart = difference(expected, try opened(on: other))
        XCTAssertGreaterThan(apart, 50, "the two placeholders look alike", line: line)
        XCTAssertLessThan(
            difference(try fieldPixels(of: panel), expected), apart / 10,
            "another placeholder is drawn", line: line)
    }

    func testThePlaceholderDrawnFollowsAScopeEnteredWithTab() throws {
        let (panel, model) = try makePanel()
        _ = try editQuery("clip", in: panel, model: model)

        XCTAssertTrue(model.enterScope())

        try assertPlaceholder(drawnIn: panel, isThatOf: "/clipboard ", not: "")
    }

    func testThePlaceholderDrawnFollowsAScopeLeftWithWordsInTheField() throws {
        let (panel, model) = try makePanel()
        let editor = try editQuery("/clipboard x", expecting: "x", in: panel, model: model)
        XCTAssertTrue(model.removeScope())
        panel.contentView?.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))

        editor.selectAll(nil)
        editor.insertText("", replacementRange: editor.selectedRange())

        try assertPlaceholder(drawnIn: panel, isThatOf: "", not: "/clipboard ")
    }

    func testTheQueryStartsWhereTheNamesUnderItDo() throws {
        let (panel, model) = try makePanel()
        let editor = try editQuery("notes", in: panel, model: model)
        let container = try XCTUnwrap(editor.textContainer)

        // Where AppKit draws the Query from, from the panel's left edge (rule L1).
        let start = editor.convert(
            NSPoint(x: editor.textContainerOrigin.x + container.lineFragmentPadding, y: 0), to: nil)
        XCTAssertEqual(start.x, SearchView.textColumn, accuracy: 0.5)
    }

    func testTheSearchFieldIsEditedWithNoTextChecking() throws {
        let (panel, model) = try makePanel()
        let editor = try editQuery("teh", in: panel, model: model)

        let own = try XCTUnwrap(editor as? QueryFieldEditor, "the field has the window's editor")
        XCTAssertTrue(own.isFieldEditor)
        XCTAssertFalse(own.isContinuousSpellCheckingEnabled)
        XCTAssertFalse(own.isGrammarCheckingEnabled)
        XCTAssertFalse(own.isAutomaticSpellingCorrectionEnabled)
        XCTAssertFalse(own.isAutomaticQuoteSubstitutionEnabled)
        XCTAssertFalse(own.isAutomaticDashSubstitutionEnabled)
        XCTAssertFalse(own.isAutomaticTextReplacementEnabled)
        XCTAssertFalse(own.isAutomaticTextCompletionEnabled)
        XCTAssertFalse(own.isAutomaticLinkDetectionEnabled)
        XCTAssertFalse(own.isAutomaticDataDetectionEnabled)
        XCTAssertFalse(own.smartInsertDeleteEnabled)
        XCTAssertEqual(own.enabledTextCheckingTypes, 0)
        XCTAssertEqual(own.inlinePredictionType, .no)
        XCTAssertEqual(own.mathExpressionCompletionType, .no)
        XCTAssertEqual(own.writingToolsBehavior, NSWritingToolsBehavior.none)
        XCTAssertFalse(try XCTUnwrap(panel.queryField).isAutomaticTextCompletionEnabled)

        // Typing a misspelling and a quote leaves them as typed.
        editor.insertText(" \"x", replacementRange: editor.selectedRange())
        XCTAssertEqual(model.fieldText, "teh \"x")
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
        let commandJ = try keyDown("j", [.command])

        XCTAssertFalse(panel.performKeyEquivalent(with: commandJ))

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

    func testCommandPPinsAndCommandDeleteDeletesTheSelectedClipboardEntry() throws {
        let folder = try TempFolder("panel-clip")
        let core = try coreWithClipboardHistory(in: folder)
        recordText("older", in: "Notes", secondsAgo: 20, core: core)
        recordText("newer", in: "Notes", secondsAgo: 10, core: core)
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "/clipboard "
        model.select(at: 1)

        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("p", [.command])))
        XCTAssertEqual(model.results.map(\.name), ["older", "newer"])
        XCTAssertEqual(model.selectedResult?.clipboard?.isPinned, true)

        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("\u{7F}", [.command])))
        XCTAssertEqual(model.results.map(\.name), ["newer"])
    }

    func testCommandZPutsADeletedEntryBackAndIsTheFieldsAgainOnceItHas() throws {
        let folder = try TempFolder("panel-undo")
        let core = try coreWithClipboardHistory(in: folder)
        recordText("older", in: "Notes", secondsAgo: 20, core: core)
        recordText("newer", in: "Notes", secondsAgo: 10, core: core)
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "/clipboard "
        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("\u{7F}", [.command])))
        XCTAssertEqual(model.results.map(\.name), ["older"])

        XCTAssertTrue(panel.performKeyEquivalent(with: try keyDown("z", [.command])))

        XCTAssertEqual(model.results.map(\.name), ["newer", "older"])
        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.deletedToUndo, 0)
        XCTAssertEqual(model.query, "/clipboard ")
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

// Command-1 to Command-9 open the first nine rows; their shortcuts show on the
// rows while Command alone is held.
extension SearchPanelTests {
    /// A key pressed with `modifiers`: the key at `keyCode`, typing `characters`.
    private func key(_ keyCode: Int, _ characters: String, _ modifiers: NSEvent.ModifierFlags)
        throws -> NSEvent
    {
        try XCTUnwrap(
            NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: modifiers, timestamp: 0,
                windowNumber: 0, context: nil, characters: characters,
                charactersIgnoringModifiers: characters, isARepeat: false,
                keyCode: UInt16(keyCode)))
    }

    /// The modifier keys held changing to `modifiers`.
    private func modifiersChanged(to modifiers: NSEvent.ModifierFlags) throws -> NSEvent {
        try XCTUnwrap(
            NSEvent.keyEvent(
                with: .flagsChanged, location: .zero, modifierFlags: modifiers, timestamp: 0,
                windowNumber: 0, context: nil, characters: "", charactersIgnoringModifiers: "",
                isARepeat: false, keyCode: UInt16(kVK_Command)))
    }

    func testCommandAndEachDigitKeyStandForThatRow() throws {
        let digits = [
            kVK_ANSI_1, kVK_ANSI_2, kVK_ANSI_3, kVK_ANSI_4, kVK_ANSI_5, kVK_ANSI_6, kVK_ANSI_7,
            kVK_ANSI_8, kVK_ANSI_9,
        ]
        let keypad = [
            kVK_ANSI_Keypad1, kVK_ANSI_Keypad2, kVK_ANSI_Keypad3, kVK_ANSI_Keypad4,
            kVK_ANSI_Keypad5, kVK_ANSI_Keypad6, kVK_ANSI_Keypad7, kVK_ANSI_Keypad8,
            kVK_ANSI_Keypad9,
        ]
        for (offset, (digit, pad)) in zip(digits, keypad).enumerated() {
            let number = offset + 1
            XCTAssertEqual(
                SearchPanel.rowNumber(for: try key(digit, "\(number)", .command)), number)
            XCTAssertEqual(
                SearchPanel.rowNumber(for: try key(pad, "\(number)", [.command, .numericPad])),
                number)
        }
    }

    func testTheDigitKeyIsFoundByWhereItIsSoItWorksOnEveryKeyboardLayout() throws {
        // On a French keyboard the key of 1 types "&" unless Shift is held.
        XCTAssertEqual(SearchPanel.rowNumber(for: try key(kVK_ANSI_1, "&", .command)), 1)
        XCTAssertEqual(
            SearchPanel.rowNumber(for: try key(kVK_ANSI_2, "2", [.command, .capsLock])), 2)
    }

    func testOtherKeysAndModifiersStandForNoRow() throws {
        let others: [(Int, String, NSEvent.ModifierFlags)] = [
            (kVK_ANSI_0, "0", .command),
            (kVK_ANSI_1, "1", []),
            (kVK_ANSI_1, "!", [.command, .shift]),
            (kVK_ANSI_1, "1", [.command, .option]),
            (kVK_ANSI_1, "1", [.command, .control]),
            (kVK_ANSI_A, "a", .command),
        ]
        for (code, characters, modifiers) in others {
            XCTAssertNil(
                SearchPanel.rowNumber(for: try key(code, characters, modifiers)),
                "\(characters) with \(modifiers.rawValue)")
        }
    }

    func testCommandAndADigitOpensTheResultOnThatRowThenAsksToBeDismissed() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Helper", "Notes Archive"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        var opened: [SearchResult] = []
        var dismissals = 0
        let model = SearchModel(core: core, open: { opened.append($0) }, copy: { _ in })
        model.onDismiss = { dismissals += 1 }
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "notes"
        let second = model.results[1]

        XCTAssertTrue(panel.performKeyEquivalent(with: try key(kVK_ANSI_2, "2", .command)))

        XCTAssertEqual(opened, [second])
        XCTAssertEqual(dismissals, 1)
    }

    func testCommandAndADigitPastTheLastRowOpensNothing() throws {
        var opened: [SearchResult] = []
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])
        let model = SearchModel(core: core, open: { opened.append($0) }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "saf"

        _ = panel.performKeyEquivalent(with: try key(kVK_ANSI_5, "5", .command))

        XCTAssertEqual(opened, [])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testCommandAndADigitAsksFirstForACommandThatDoesAndRunsItTheSecondTime() throws {
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        var ran: [SystemCommand] = []
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in }, run: { ran.append($0) })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "re"
        let row = try XCTUnwrap(model.results.firstIndex { $0.name == "Restart" }) + 1
        let digit = [kVK_ANSI_1, kVK_ANSI_2, kVK_ANSI_3, kVK_ANSI_4, kVK_ANSI_5][row - 1]

        XCTAssertTrue(panel.performKeyEquivalent(with: try key(digit, "\(row)", .command)))
        XCTAssertEqual(model.confirming?.name, "Restart")
        XCTAssertEqual(ran, [])
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(digit, "\(row)", .command)))

        XCTAssertEqual(ran, [.restart])
    }

    func testTheRowShortcutsShowOnlyWhileCommandAloneIsHeld() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        XCTAssertFalse(model.showsRowShortcuts)

        panel.sendEvent(try modifiersChanged(to: .command))
        XCTAssertTrue(model.showsRowShortcuts)
        panel.sendEvent(try modifiersChanged(to: [.command, .shift]))
        XCTAssertFalse(model.showsRowShortcuts)
        panel.sendEvent(try modifiersChanged(to: [.command, .capsLock]))
        XCTAssertTrue(model.showsRowShortcuts)
        panel.sendEvent(try modifiersChanged(to: []))

        XCTAssertFalse(model.showsRowShortcuts)
    }

    func testHidingThePanelHidesTheRowShortcuts() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        panel.sendEvent(try modifiersChanged(to: .command))

        panel.hide()

        XCTAssertFalse(model.showsRowShortcuts)
    }
}

// Command-K opens the list of what can be done with the selected Result;
// Command-Return, Option-Command-C and Shift-Command-C do some of it at once.
extension SearchPanelTests {
    func testTheActionKeysStandForTheListAndForWhatTheyDoAtOnce() throws {
        let keys: [(Int, String, NSEvent.ModifierFlags, SearchPanel.ActionKey?)] = [
            (kVK_ANSI_K, "k", .command, .list),
            (kVK_Return, "\r", .command, .action(.revealInFinder)),
            (kVK_ANSI_KeypadEnter, "\u{3}", [.command, .numericPad], .action(.revealInFinder)),
            (kVK_ANSI_C, "c", [.command, .option], .action(.copyPath)),
            (kVK_ANSI_C, "C", [.command, .shift], .action(.copyName)),
            (kVK_ANSI_Y, "y", .command, .preview),
            (kVK_ANSI_W, "w", .command, .action(.closeWindow)),
            (kVK_ANSI_Y, "y", [], nil),
            (kVK_ANSI_Y, "Y", [.command, .shift], nil),
            (kVK_ANSI_C, "c", .command, nil),
            (kVK_ANSI_K, "k", [], nil),
            (kVK_ANSI_K, "k", [.command, .shift], nil),
            (kVK_Return, "\r", [], nil),
            (kVK_Return, "\r", [.command, .shift], nil),
            (kVK_Return, "\r", [.command, .option], nil),
        ]
        for (code, characters, modifiers, expected) in keys {
            XCTAssertEqual(
                SearchPanel.actionKey(for: try key(code, characters, modifiers)), expected,
                "\(code) with \(modifiers.rawValue)")
        }
    }

    func testCommandKOpensTheListInPlaceOfTheResultsAndClosesItAgain() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        model.query = "saf"
        let withResults = panel.frame.height
        let commandK = try key(kVK_ANSI_K, "k", .command)

        XCTAssertTrue(panel.performKeyEquivalent(with: commandK))
        XCTAssertEqual(model.actionList?.actions.count, 6)
        XCTAssertEqual(panel.frame.height, SearchView.height(actionEntries: 6))
        XCTAssertGreaterThan(panel.frame.height, withResults)
        XCTAssertTrue(panel.performKeyEquivalent(with: commandK))

        XCTAssertNil(model.actionList)
        XCTAssertEqual(panel.frame.height, withResults)
    }

    // Whatever is selected, and with nothing typed: it stays on until changed.
    func testCommandYTurnsThePreviewOnAndOffWhateverIsSelected() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        let commandY = try key(kVK_ANSI_Y, "y", .command)
        for query in ["", "saf", "120 + 15%", "="] {
            model.query = query
            XCTAssertTrue(panel.performKeyEquivalent(with: commandY), query)
            XCTAssertTrue(model.showsPreview, query)
            XCTAssertTrue(panel.performKeyEquivalent(with: commandY), query)
            XCTAssertFalse(model.showsPreview, query)
        }
    }

    func testCommandReturnRevealsTheSelectedResultInFinder() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])
        var revealed: [String] = []
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in },
            reveal: { revealed.append($0.locator) })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "saf"

        XCTAssertTrue(panel.performKeyEquivalent(with: try key(kVK_Return, "\r", .command)))

        XCTAssertEqual(revealed, ["/Applications/Safari.app"])
    }

    func testCommandAndADigitDoNothingWhileTheListIsOpen() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])
        var opened: [SearchResult] = []
        let model = SearchModel(core: core, open: { opened.append($0) }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "saf"
        model.toggleActions()

        _ = panel.performKeyEquivalent(with: try key(kVK_ANSI_1, "1", .command))

        XCTAssertEqual(opened, [])
        XCTAssertNotNil(model.actionList)
    }

    func testHidingThePanelClosesTheList() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        model.query = "saf"
        model.toggleActions()

        panel.hide()

        XCTAssertNil(model.actionList)
    }

    // Tab types the Completion only while it is drawn, after the caret.

    /// A panel whose model completes "ter" as "minal", Terminal having been
    /// chosen for "term", with "ter" being edited and the caret after it.
    private func completingPanel() throws -> (SearchPanel, SearchModel, NSTextView) {
        let (panel, model) = try makePanel(apps: ["Terminal", "TextEdit"])
        model.query = "term"
        model.openSelection()
        let editor = try editQuery("ter", in: panel, model: model)
        XCTAssertEqual(model.completion, "minal")
        return (panel, model, editor)
    }

    func testTabTypesTheCompletionDrawnAfterTheCaret() throws {
        let (panel, model, editor) = try completingPanel()
        XCTAssertTrue(try XCTUnwrap(panel.queryField).drawsCompletion)

        editor.doCommand(by: #selector(NSResponder.insertTab(_:)))

        XCTAssertEqual(model.query, "terminal")
        XCTAssertTrue(panel.firstResponder === editor, "the keyboard stays in the field")
    }

    func testShiftTabTypesItToo() throws {
        let (_, model, editor) = try completingPanel()

        editor.doCommand(by: #selector(NSResponder.insertBacktab(_:)))

        XCTAssertEqual(model.query, "terminal")
    }

    func testTabDoesNothingWithTheCaretMovedBack() throws {
        let (panel, model, editor) = try completingPanel()
        editor.setSelectedRange(NSRange(location: 2, length: 0))
        XCTAssertFalse(try XCTUnwrap(panel.queryField).drawsCompletion)

        editor.doCommand(by: #selector(NSResponder.insertTab(_:)))
        editor.doCommand(by: #selector(NSResponder.insertBacktab(_:)))

        XCTAssertEqual(model.query, "ter")
        XCTAssertEqual(editor.string, "ter")
        XCTAssertTrue(panel.firstResponder === editor, "the keyboard stays in the field")
    }

    func testTabDoesNothingWithTextSelected() throws {
        let (panel, model, editor) = try completingPanel()
        editor.setSelectedRange(NSRange(location: 0, length: 3))
        XCTAssertFalse(try XCTUnwrap(panel.queryField).drawsCompletion)

        editor.doCommand(by: #selector(NSResponder.insertTab(_:)))

        XCTAssertEqual(model.query, "ter")
        XCTAssertTrue(panel.firstResponder === editor, "the keyboard stays in the field")
    }

    func testTabDoesNothingWhileAnInputMethodIsComposing() throws {
        let (panel, model, editor) = try completingPanel()
        // The last letter is still being composed, with the caret after it.
        editor.setMarkedText(
            "r", selectedRange: NSRange(location: 1, length: 0),
            replacementRange: NSRange(location: 2, length: 1))
        XCTAssertTrue(editor.hasMarkedText())
        XCTAssertEqual(editor.string, "ter")
        XCTAssertEqual(model.completion, "minal")
        XCTAssertFalse(try XCTUnwrap(panel.queryField).drawsCompletion)

        editor.doCommand(by: #selector(NSResponder.insertTab(_:)))

        XCTAssertEqual(model.query, "ter")
    }

    func testTheCompletionIsDrawnAgainOnceTheCaretIsBackAtTheEnd() throws {
        let (panel, model, editor) = try completingPanel()
        editor.setSelectedRange(NSRange(location: 1, length: 0))
        editor.setSelectedRange(NSRange(location: 3, length: 0))
        XCTAssertTrue(try XCTUnwrap(panel.queryField).drawsCompletion)

        editor.doCommand(by: #selector(NSResponder.insertTab(_:)))

        XCTAssertEqual(model.query, "terminal")
    }
}

// The room the Preview takes (ADR 0012): while it is on the panel is always
// wider, so that it never changes width while someone types.
extension SearchPanelTests {
    func testTurningThePreviewOnWidensThePanelAboutItsMiddleAndOffNarrowsIt() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        model.query = "saf"
        panel.setFrameOrigin(NSPoint(x: 400, y: 300))
        let before = panel.frame

        model.togglePreview()

        XCTAssertEqual(panel.frame.width, 1020)
        XCTAssertEqual(panel.frame.midX, before.midX)
        XCTAssertEqual(panel.frame.maxY, before.maxY)
        XCTAssertEqual(
            panel.frame.height,
            SearchView.height(resultCount: SearchView.visibleRows, showsNoMatches: false))
        model.togglePreview()
        XCTAssertEqual(panel.frame, before)
    }

    func testThePanelKeepsItsWidthWhileTypingWithThePreviewOn() throws {
        let (panel, model) = try makePanel(apps: ["Safari", "Safari Technology Preview"])
        model.togglePreview()
        XCTAssertEqual(panel.frame.size, NSSize(width: 1020, height: SearchView.fieldHeight))

        for query in ["s", "saf", "safari t", "/app zqxw", "120 + 15%", ""] {
            model.query = query
            XCTAssertEqual(panel.frame.width, 1020, query)
        }
        XCTAssertEqual(panel.frame.height, SearchView.fieldHeight)
    }

    func testTheResultsKeepTheirWidthBesideThePreview() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        model.query = "saf"
        panel.contentView?.layoutSubtreeIfNeeded()
        let fieldAlone = try XCTUnwrap(panel.queryField).frame.width
        model.togglePreview()
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        panel.contentView?.layoutSubtreeIfNeeded()

        let content = try XCTUnwrap(panel.contentView)
        let table = try XCTUnwrap(Self.table(in: content))
        XCTAssertEqual(table.convert(table.bounds, to: content).minX, 0)
        XCTAssertEqual(table.tableColumns.first?.width, SearchView.width)
        let field = try XCTUnwrap(panel.queryField)
        XCTAssertEqual(field.frame.width, fieldAlone + SearchView.previewWidth)
    }

    private static func table(in view: NSView) -> NSTableView? {
        if let table = view as? NSTableView { return table }
        return view.subviews.lazy.compactMap { table(in: $0) }.first
    }

    private static func lists(in view: NSView) -> [NSScrollView] {
        ((view as? NSScrollView).map { [$0] } ?? []) + view.subviews.flatMap { lists(in: $0) }
    }

    /// Lays the panel out and checks that every list in it with any height is
    /// wholly inside it.
    private func checkListsFit(
        _ panel: SearchPanel, _ what: String, line: UInt = #line
    ) throws {
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        let content = try XCTUnwrap(panel.contentView)
        content.layoutSubtreeIfNeeded()
        let lists = Self.lists(in: content).map { $0.convert($0.bounds, to: content) }
            .filter { $0.height > 0 }
        XCTAssertFalse(lists.isEmpty, what, line: line)
        for list in lists {
            XCTAssertTrue(
                content.bounds.insetBy(dx: -0.5, dy: -0.5).contains(list),
                "\(what): \(list) is not inside \(content.bounds)", line: line)
        }
    }

    func testOnANarrowScreenTheListUnderACorrectionFitsThePanel() throws {
        let (panel, model) = try makePanel(apps: (1...10).map { "Safari \($0)" })
        model.widestPanel = 800
        model.togglePreview()
        model.query = "safrai"
        XCTAssertFalse(model.correction.isEmpty)
        XCTAssertEqual(model.results.count, 10)

        try checkListsFit(panel, "the Results")

        XCTAssertEqual(panel.frame.width, 800)
        let table = try XCTUnwrap(Self.table(in: try XCTUnwrap(panel.contentView)))
        XCTAssertEqual(table.tableColumns.first?.width, 580)
    }

    func testALongOpenWithListFitsThePanelBesideThePreview() throws {
        let tree = try TempFolder("panel-open-with")
        _ = try tree.file("Documents/report.pdf")
        let core = try XCTUnwrap(Core())
        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)
        waitUntilWatching(core)
        let apps = (1...12).map {
            OpenWithApp(name: "App \($0)", path: "/no/App \($0).app", isDefault: $0 == 1)
        }
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in }, appsToOpen: { _ in apps })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.togglePreview()
        model.query = "report"

        XCTAssertTrue(model.perform(.openWith))

        try checkListsFit(panel, "Open With")
    }

    func testShowingThePanelTakesTheWidthOfItsScreen() throws {
        let (panel, model) = try makePanel()
        XCTAssertEqual(model.widestPanel, .infinity)

        panel.show()
        defer { panel.hide() }

        XCTAssertTrue(NSScreen.screens.map(\.visibleFrame.width).contains(model.widestPanel))
    }

    func testHoldingCommandYTurnsThePreviewOnOnce() throws {
        let (panel, model) = try makePanel(apps: ["Safari"])
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(kVK_ANSI_Y, "y", .command)))
        let held = try XCTUnwrap(
            NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: .command, timestamp: 0,
                windowNumber: 0, context: nil, characters: "y", charactersIgnoringModifiers: "y",
                isARepeat: true, keyCode: UInt16(kVK_ANSI_Y)))

        XCTAssertTrue(panel.performKeyEquivalent(with: held))

        XCTAssertTrue(model.showsPreview)
    }
}
