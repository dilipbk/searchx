import AppKit
import Carbon.HIToolbox
import XCTest

@testable import FerrolightKit

/// The Heat focus ring of Setup, Settings and the update window (ADR 0010,
/// issue #210): it shows only once Tab or an arrow key has moved the focus,
/// and a click, or the window coming to the front, hides it again.
@MainActor
final class FocusRingTests: XCTestCase {
    private func makeWindow() -> ControlsWindow {
        let window = ControlsWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100), styleMask: [.titled],
            backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        return window
    }

    private func key(_ code: Int, _ characters: String, in window: NSWindow) -> NSEvent {
        NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0,
            windowNumber: window.windowNumber, context: nil, characters: characters,
            charactersIgnoringModifiers: characters, isARepeat: false, keyCode: UInt16(code))!
    }

    private func click(in window: NSWindow) -> NSEvent {
        NSEvent.mouseEvent(
            with: .leftMouseDown, location: NSPoint(x: 10, y: 10), modifierFlags: [], timestamp: 0,
            windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
    }

    func testAWindowOpensWithNoRingAndTabOrAnArrowShowsIt() {
        let window = makeWindow()
        let focus = KeyboardFocus.shared
        window.becomeKey()
        XCTAssertFalse(focus.isShown, "no ring on opening")

        window.sendEvent(key(kVK_ANSI_A, "a", in: window))
        XCTAssertFalse(focus.isShown, "a letter does not move the focus")

        window.sendEvent(key(kVK_Tab, "\t", in: window))
        XCTAssertTrue(focus.isShown, "Tab moves the focus, and shows where it is")

        window.sendEvent(click(in: window))
        XCTAssertFalse(focus.isShown, "a click hides it")

        window.sendEvent(key(kVK_DownArrow, "\u{F701}", in: window))
        XCTAssertTrue(focus.isShown, "so does an arrow key")

        window.becomeKey()
        XCTAssertFalse(focus.isShown, "back at the front, no ring until a key")
    }
}
