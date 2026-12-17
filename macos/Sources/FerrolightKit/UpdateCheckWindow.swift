import AppKit
import SwiftUI

/// The small window of "Check for Updates…" in the menu-bar menu: choosing the
/// item asks GitHub once (ADR 0006) and shows the outcome here. A newer
/// release's page is opened in the browser; nothing is downloaded or installed.
@MainActor
public final class UpdateCheckWindow: NSObject, NSWindowDelegate {
    public let checker: UpdateChecker
    private let openPage: (URL) -> Void
    private var window: NSWindow?

    /// Checks with `checker`, or one that asks GitHub, for this build's version.
    public init(
        checker: UpdateChecker? = nil,
        openPage: @escaping (URL) -> Void = { NSWorkspace.shared.open($0) }
    ) {
        self.checker = checker ?? UpdateChecker()
        self.openPage = openPage
    }

    /// The menu item's action: checks now, unless a check is under way, and
    /// shows the window in front of every other app's.
    @objc public func checkForUpdates(_ sender: Any?) {
        if checker.state != .checking {
            checker.check()
        }
        let window = self.window ?? makeWindow()
        NSApplication.shared.activate()
        window.makeKeyAndOrderFront(nil)
    }

    public var isVisible: Bool { window?.isVisible ?? false }

    /// Closes the window, dropping the answer to a check under way.
    public func close() {
        window?.close()
    }

    private func makeWindow() -> NSWindow {
        let view = UpdateCheckView(
            checker: checker,
            openPage: { [weak self] page in self?.open(page) },
            close: { [weak self] in self?.close() })
        let window = ControlsWindow(contentViewController: NSHostingController(rootView: view))
        window.title = "Ferrolight Updates"
        window.styleMask = [.titled, .closable]
        window.isReleasedWhenClosed = false
        window.closesOnEscape = true
        window.delegate = self
        window.center()
        self.window = window
        return window
    }

    /// Opens a release page the core gave, which is always on github.com.
    private func open(_ page: String) {
        guard let url = URL(string: page), url.scheme == "https" else { return }
        openPage(url)
    }

    /// Closing the window while checking drops the answer when it comes.
    public func windowWillClose(_ notification: Notification) {
        checker.cancel()
    }
}
