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
}
