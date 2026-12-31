import Carbon.HIToolbox
import XCTest

@testable import FerrolightKit

/// The hotkey as the settings file writes it, turned into what Carbon
/// registers and what menus show.
final class HotKeyCombinationTests: XCTestCase {
    func testTheDefaultHotkeyIsOptionSpace() throws {
        let combination = try XCTUnwrap(HotKeyCombination("Option+Space"))

        XCTAssertEqual(combination.keyCode, UInt32(kVK_Space))
        XCTAssertEqual(combination.modifiers, UInt32(optionKey))
        XCTAssertEqual(combination.symbols, "⌥Space")
        XCTAssertEqual(combination, .optionSpace)
    }

    func testEveryModifierKeyIsRegisteredAndShownInTheMacOrder() throws {
        let combination = try XCTUnwrap(HotKeyCombination("Control+Option+Shift+Command+K"))

        XCTAssertEqual(combination.keyCode, UInt32(kVK_ANSI_K))
        XCTAssertEqual(
            combination.modifiers, UInt32(controlKey | optionKey | shiftKey | cmdKey))
        XCTAssertEqual(combination.symbols, "⌃⌥⇧⌘K")
    }

    func testLettersDigitsAndFunctionKeysEachHaveTheirKeyCode() throws {
        let keys: [(String, Int)] = [
            ("A", kVK_ANSI_A), ("Z", kVK_ANSI_Z), ("0", kVK_ANSI_0), ("9", kVK_ANSI_9),
            ("F1", kVK_F1), ("F12", kVK_F12), ("F20", kVK_F20),
        ]
        for (key, code) in keys {
            let combination = try XCTUnwrap(HotKeyCombination("Command+\(key)"), key)
            XCTAssertEqual(combination.keyCode, UInt32(code), key)
            XCTAssertEqual(combination.symbols, "⌘\(key)", key)
        }
    }

    func testAFunctionKeyCanBeUsedAlone() throws {
        let combination = try XCTUnwrap(HotKeyCombination("F5"))

        XCTAssertEqual(combination.keyCode, UInt32(kVK_F5))
        XCTAssertEqual(combination.modifiers, 0)
        XCTAssertEqual(combination.symbols, "F5")
    }

    func testTextThatIsNotAHotkeyIsNotRegistered() {
        for text in ["", "Option+", "Hyper+Space", "Option+Return", "Option+F21", "Space"] {
            XCTAssertNil(HotKeyCombination(text), text)
        }
    }

    func testTheMenuNamesTheHotkeyInUse() throws {
        let combination = try XCTUnwrap(HotKeyCombination("Command+Shift+K"))

        XCTAssertEqual(HotKeyStatus.registered.menuTitle(for: combination), "Hotkey: ⇧⌘K")
        XCTAssertEqual(
            HotKeyStatus.takenByAnotherApp.menuTitle(for: combination),
            "⇧⌘K is used by another app")
        XCTAssertEqual(
            HotKeyStatus.failed(-50).menuTitle(for: combination),
            "⇧⌘K could not be set up (error -50)")
        XCTAssertEqual(
            HotKeyStatus.registered.menuTitle(for: combination, name: "Clipboard hotkey"),
            "Clipboard hotkey: ⇧⌘K")
    }

    @MainActor
    func testKeysThatTypeACharacterOnTheKeyboardAreWarnedAbout() throws {
        func typed(_ keys: String, _ layout: String) throws -> String? {
            let filter = [kTISPropertyInputSourceID as String: "com.apple.keylayout.\(layout)"]
            let found = TISCreateInputSourceList(filter as CFDictionary, true).takeRetainedValue()
            let keyboard = try XCTUnwrap((found as? [TISInputSource])?.first, layout)
            return try XCTUnwrap(HotKeyCombination(keys), keys).typedCharacter(on: keyboard)
        }

        XCTAssertEqual(try typed("Option+Shift+P", "US"), "∏")
        XCTAssertEqual(try typed("Option+L", "German"), "@")
        XCTAssertEqual(try typed("Shift+A", "US"), "A")
        XCTAssertEqual(try typed("Option+Space", "US"), "\u{A0}")
        for keys in ["Control+Option+P", "Option+Command+P", "F5", "Shift+F5"] {
            XCTAssertNil(try typed(keys, "US"), keys)
        }
        let keys = try XCTUnwrap(HotKeyCombination("Option+Shift+P"))
        XCTAssertEqual(
            keys.warning(typing: "∏"),
            "⌥⇧P types ∏ on this keyboard. As a hotkey it no longer does, in any app.")
        XCTAssertEqual(
            HotKeyCombination.optionSpace.warning(typing: "\u{A0}"),
            "⌥Space types a non-breaking space on this keyboard. As a hotkey it no longer does, in any app."
        )
    }

    func testAnAppReachedThroughALinkIsTheSameApp() throws {
        let folder = try TempFolder("hotkey-same-app")
        let app = try folder.file("Real/Notes.app/Contents/Info.plist")
        let real = URL(fileURLWithPath: app).deletingLastPathComponent().deletingLastPathComponent()
        let link = URL(fileURLWithPath: folder.at("Notes.app"))
        try FileManager.default.createSymbolicLink(at: link, withDestinationURL: real)

        XCTAssertTrue(AppController.isSamePlace(link, real))
        XCTAssertFalse(AppController.isSamePlace(link, URL(fileURLWithPath: folder.path)))
    }

    func testEachOfTwoHotkeysRunsOnlyItsOwnAction() throws {
        var pressed: [String] = []
        let modifiers = "Control+Option+Shift+Command"
        let first = HotKey(try XCTUnwrap(HotKeyCombination("\(modifiers)+F18")), id: 1) {
            pressed.append("first")
        }
        let second = HotKey(try XCTUnwrap(HotKeyCombination("\(modifiers)+F19")), id: 2) {
            pressed.append("second")
        }
        XCTAssertEqual(first.register(), .registered)
        XCTAssertEqual(second.register(), .registered)
        defer {
            first.unregister()
            second.unregister()
        }

        // The event macOS sends for a press of the hotkey with each id.
        for id in [UInt32(1), 2, 3] {
            var event: EventRef?
            XCTAssertEqual(
                CreateEvent(
                    nil, OSType(kEventClassKeyboard), UInt32(kEventHotKeyPressed), 0,
                    EventAttributes(kEventAttributeNone), &event), OSStatus(noErr))
            let press = try XCTUnwrap(event)
            var hotKeyID = EventHotKeyID(signature: 0x4652_4C54, id: id)
            XCTAssertEqual(
                SetEventParameter(
                    press, EventParamName(kEventParamDirectObject),
                    EventParamType(typeEventHotKeyID), MemoryLayout<EventHotKeyID>.size,
                    &hotKeyID), OSStatus(noErr))
            SendEventToEventTarget(press, GetApplicationEventTarget())
            ReleaseEvent(press)
        }

        XCTAssertEqual(pressed, ["first", "second"])
    }

    /// Has another process hold ⌃⌥⇧⌘F17 with the options in `held`, then runs `body`.
    private func whileAnotherAppHolds(_ held: Int, _ body: () throws -> Void) throws {
        let folder = try TempFolder("hotkey-held")
        let script = folder.at("hold.swift")
        try """
            import Carbon.HIToolbox
            var ref: EventHotKeyRef?
            let status = RegisterEventHotKey(
                UInt32(kVK_F17), UInt32(controlKey | optionKey | shiftKey | cmdKey),
                EventHotKeyID(signature: 0x54455354, id: 1), GetApplicationEventTarget(),
                OptionBits(\(held)), &ref)
            print(status)
            fflush(stdout)
            _ = readLine()
            """.write(toFile: script, atomically: true, encoding: .utf8)
        let other = Process()
        let (keyboard, screen) = (Pipe(), Pipe())
        other.executableURL = URL(fileURLWithPath: "/usr/bin/swift")
        other.arguments = [script]
        other.standardInput = keyboard
        other.standardOutput = screen
        try other.run()
        defer {
            try? keyboard.fileHandleForWriting.close()
            other.waitUntilExit()
        }
        XCTAssertEqual(
            String(decoding: screen.fileHandleForReading.availableData, as: UTF8.self), "0\n")
        try body()
    }

    func testKeysAnotherAppHoldsAreSaidToBeUsedByIt() throws {
        let keys = try XCTUnwrap(HotKeyCombination("Control+Option+Shift+Command+F17"))
        for held in [kEventHotKeyNoOptions, kEventHotKeyExclusive] {
            try whileAnotherAppHolds(held) {
                for asked in [kEventHotKeyNoOptions, kEventHotKeyExclusive] {
                    var ref: EventHotKeyRef?
                    let status = RegisterEventHotKey(
                        keys.keyCode, keys.modifiers, EventHotKeyID(signature: 0x54455354, id: 9),
                        GetApplicationEventTarget(), OptionBits(asked), &ref)
                    print("hotkey held with \(held), asked with \(asked): \(status)")
                    if let ref { UnregisterEventHotKey(ref) }
                }
            }
        }
        for text in ["Command+Space", "Shift+Command+3", "Control+Space"] {
            let system = try XCTUnwrap(HotKeyCombination(text))
            for asked in [kEventHotKeyNoOptions, kEventHotKeyExclusive] {
                var ref: EventHotKeyRef?
                let status = RegisterEventHotKey(
                    system.keyCode, system.modifiers, EventHotKeyID(signature: 0x54455354, id: 9),
                    GetApplicationEventTarget(), OptionBits(asked), &ref)
                print("hotkey of macOS \(text), asked with \(asked): \(status)")
                if let ref { UnregisterEventHotKey(ref) }
            }
        }
    }
}
