import AppKit
import ApplicationServices
import FerrolightCore
import os

/// An open window of another app, as the core takes it (ADR 0022).
public struct OpenWindow: Equatable, Sendable {
    /// Where it is.
    public enum Place: Equatable, Sendable {
        case here
        case minimized
        case onAnotherDesktop

        var code: UInt32 {
            switch self {
            case .here: return UInt32(FERROLIGHT_WINDOW_HERE)
            case .minimized: return UInt32(FERROLIGHT_WINDOW_MINIMIZED)
            case .onAnotherDesktop: return UInt32(FERROLIGHT_WINDOW_ON_ANOTHER_DESKTOP)
            }
        }
    }

    /// What the app knows it by while it is open; never 0.
    public let id: UInt64
    /// Never logged or kept.
    public let title: String
    public let appName: String
    public let appPath: String
    public let place: Place

    public init(id: UInt64, title: String, appName: String, appPath: String, place: Place = .here) {
        self.id = id
        self.title = title
        self.appName = appName
        self.appPath = appPath
        self.place = place
    }
}

extension Core {
    /// Replaces the open windows by `windows`, front to back, with `current` the
    /// id of the one the person is in; nil when they are in none. They are held in
    /// memory alone.
    @discardableResult
    public func setWindows(_ windows: [OpenWindow], current: UInt64? = nil) -> Bool {
        let parts = windows.flatMap { [$0.title, $0.appName, $0.appPath] }
        return Self.withTexts(parts) { texts, _ in
            guard let texts else {
                return ferrolight_core_set_windows(handle, nil, 0, 0)
            }
            let given = windows.enumerated().map { index, window in
                let (title, name, path) = (
                    texts[3 * index], texts[3 * index + 1], texts[3 * index + 2]
                )
                return FerrolightWindow(
                    id: window.id, title: title.text, title_len: title.len,
                    app_name: name.text, app_name_len: name.len,
                    app: path.text, app_len: path.len, place: window.place.code)
            }
            return ferrolight_core_set_windows(handle, given, given.count, current ?? 0)
        }
    }

    /// Says that macOS does not let Ferrolight read the open windows, so their
    /// Scope offers to ask.
    public func hideWindows() {
        ferrolight_core_hide_windows(handle)
    }
}

/// What is done with an open window, by its id.
public struct WindowActions {
    /// Brings it to the front; false if it is gone.
    public var bringForward: @MainActor (UInt64) -> Bool = { _ in false }
    /// Asks its app to close it, and calls back once it has, or with false once it
    /// is still open after a moment. The core has the windows anew by then.
    public var close: @MainActor (UInt64, @escaping @MainActor (Bool) -> Void) -> Void = { _, _ in }
    /// Minimizes it, and calls back once the core has the windows anew.
    public var minimize: @MainActor (UInt64, @escaping @MainActor () -> Void) -> Void = { _, _ in }
    /// Asks the person to let Ferrolight read the windows.
    public var askToRead: @MainActor () -> Void = {}

    public init() {}
}

/// Reads the open windows of the other apps and gives them to the core, which
/// decides what is shown of them; brings one to the front, and closes and
/// minimizes it. All of it needs the Accessibility permission.
///
/// macOS lists only the windows of the desktop in sight and those minimized, so
/// the windows are also read whenever another app or desktop comes to the front:
/// one seen once is still known, in memory, once its desktop is out of sight.
@MainActor
public final class OpenWindows {
    /// How long an app has to close a window before it is taken to be asking
    /// something.
    static let closesWithin: TimeInterval = 1
    private static let looksEvery: TimeInterval = 0.05

    private let core: Core
    private let reader = WindowReader()
    /// Reading waits for each app to answer, so it is done off the main thread.
    private let queue = DispatchQueue(
        label: "io.github.dilipbk.ferrolight.windows", qos: .userInteractive)
    private var observers: [NSObjectProtocol] = []

    public init(core: Core) {
        self.core = core
    }

    /// What the search model does with them.
    public var actions: WindowActions {
        var actions = WindowActions()
        actions.bringForward = { [reader] in reader.bringForward($0) }
        actions.close = { [weak self] in self?.close($0, then: $1) }
        actions.minimize = { [weak self] id, then in
            self?.reader.minimize(id)
            self?.read(then: then)
        }
        actions.askToRead = { Self.askToRead() }
        return actions
    }

    /// Reads the windows each time another app or desktop comes to the front.
    public func follow() {
        guard observers.isEmpty else { return }
        observers = [
            NSWorkspace.didActivateApplicationNotification,
            NSWorkspace.activeSpaceDidChangeNotification,
        ].map { name in
            NSWorkspace.shared.notificationCenter.addObserver(
                forName: name, object: nil, queue: .main
            ) { [weak self] _ in MainActor.assumeIsolated { self?.read() } }
        }
        read()
    }

    /// Reads the windows, gives them to the core and then calls `then`.
    public func read(then: @escaping @MainActor () -> Void = {}) {
        let core = self.core
        let reader = self.reader
        queue.async {
            if AXIsProcessTrusted() {
                let (windows, current) = reader.read()
                core.setWindows(windows, current: current)
            } else {
                core.hideWindows()
            }
            DispatchQueue.main.async { MainActor.assumeIsolated { then() } }
        }
    }

    private func close(_ id: UInt64, then: @escaping @MainActor (Bool) -> Void) {
        reader.close(id)
        answer(id, until: Date(timeIntervalSinceNow: Self.closesWithin), then: then)
    }

    /// Looks again and again whether window `id` has closed, until `deadline`.
    private func answer(
        _ id: UInt64, until deadline: Date, then: @escaping @MainActor (Bool) -> Void
    ) {
        if !reader.isOpen(id) {
            read { then(true) }
        } else if Date() >= deadline {
            then(false)
        } else {
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.looksEvery) { [weak self] in
                MainActor.assumeIsolated { self?.answer(id, until: deadline, then: then) }
            }
        }
    }

    /// Has macOS ask the person to let Ferrolight read the windows, which also lists
    /// Ferrolight where that is allowed; asked before, it opens that list.
    private static func askToRead() {
        if ClipboardPaster.asksForAccessibility() { return }
        let address = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        if let url = URL(string: address) { NSWorkspace.shared.open(url) }
    }
}

/// The windows macOS lets an app with the Accessibility permission read, by
/// public functions alone. Used from any thread.
final class WindowReader: @unchecked Sendable {
    /// A window seen before.
    private struct Known: @unchecked Sendable {
        let id: UInt64
        let element: AXUIElement
        let pid: pid_t
        /// As last read.
        var title: String
        /// Whether it is a tab behind the one in front, which alone is a row.
        var isTabBehind = false
    }

    /// A window as its app describes it now.
    private struct Seen: @unchecked Sendable {
        let element: AXUIElement
        let title: String
        let frame: CGRect?
        let isMinimized: Bool
        /// Whether its app lists it: false for one on another desktop.
        let isListed: Bool
        var isTabBehind = false
    }

    /// How long an app has to answer each question, in seconds: one that hangs must
    /// not keep the others from being listed.
    private static let patience: Float = 0.25

    private let lock = NSLock()
    private var known: [Known] = []
    private var lastID: UInt64 = 0

    init() {
        // For every app this process asks, as the system-wide element stands for all.
        AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), Self.patience)
    }

    /// Every window, the front ones first, and the id of the one the person is in.
    func read() -> (windows: [OpenWindow], current: UInt64?) {
        let apps = NSWorkspace.shared.runningApplications.filter {
            $0.activationPolicy == .regular && $0.processIdentifier != getpid()
        }
        let before = lock.withLock { known }
        // Each app is asked at the same time as the others.
        let answers = OSAllocatedUnfairLock<[Int: [Seen]]>(uncheckedState: [:])
        DispatchQueue.concurrentPerform(iterations: apps.count) { index in
            let pid = apps[index].processIdentifier
            let seen = Self.windows(of: pid, before: before.filter { $0.pid == pid })
            answers.withLockUnchecked { $0[index] = seen }
        }
        let seen = answers.withLockUnchecked { $0 }

        var now: [Known] = []
        var found: [(window: OpenWindow, depth: Int)] = []
        var frames = Self.framesInSight()
        for (index, app) in apps.enumerated() {
            for window in seen[index] ?? [] {
                let id = before.first { CFEqual($0.element, window.element) }?.id ?? newID()
                now.append(
                    Known(
                        id: id, element: window.element, pid: app.processIdentifier,
                        title: window.title, isTabBehind: window.isTabBehind))
                if window.isTabBehind { continue }
                let place: OpenWindow.Place =
                    window.isMinimized
                    ? .minimized : window.isListed || app.isHidden ? .here : .onAnotherDesktop
                found.append(
                    (
                        OpenWindow(
                            id: id, title: window.title, appName: app.localizedName ?? "",
                            appPath: (app.bundleURL ?? app.executableURL)?.path ?? "", place: place),
                        place == .here
                            ? Self.depth(of: window, in: &frames, of: app.processIdentifier) : .max
                    ))
            }
        }
        lock.withLock { known = now }
        // Sorted as it is read among those at the same depth, as all out of sight are.
        let ordered = found.enumerated().sorted {
            ($0.element.depth, $0.offset) < ($1.element.depth, $1.offset)
        }
        return (ordered.map(\.element.window), Self.current(among: now))
    }

    private func newID() -> UInt64 {
        lock.withLock {
            lastID += 1
            return lastID
        }
    }

    private func element(_ id: UInt64) -> Known? {
        lock.withLock { known.first { $0.id == id } }
    }

    /// Whether the window `id` is still open, as far as its app says.
    func isOpen(_ id: UInt64) -> Bool {
        guard let window = element(id), NSRunningApplication(processIdentifier: window.pid) != nil
        else { return false }
        return Self.value(window.element, kAXRoleAttribute).error != .invalidUIElement
    }

    /// Brings the window `id` to the front, from the Dock or another desktop; false
    /// if it is gone.
    func bringForward(_ id: UInt64) -> Bool {
        guard isOpen(id), let window = element(id),
            let app = NSRunningApplication(processIdentifier: window.pid)
        else { return false }
        if app.isHidden { app.unhide() }
        if Self.value(window.element, kAXMinimizedAttribute).value as? Bool == true {
            Self.set(window.element, kAXMinimizedAttribute, kCFBooleanFalse)
        }
        Self.set(window.element, kAXMainAttribute, kCFBooleanTrue)
        AXUIElementPerformAction(window.element, kAXRaiseAction as CFString)
        app.activate()
        // macOS may refuse an app behind another to activate a third; this it allows.
        Self.set(AXUIElementCreateApplication(window.pid), kAXFrontmostAttribute, kCFBooleanTrue)
        return true
    }

    func minimize(_ id: UInt64) {
        guard let window = element(id) else { return }
        Self.set(window.element, kAXMinimizedAttribute, kCFBooleanTrue)
    }

    /// Presses the close button of the window `id`, so that its app can ask first.
    func close(_ id: UInt64) {
        guard let window = element(id),
            let button = Self.value(window.element, kAXCloseButtonAttribute).value,
            CFGetTypeID(button) == AXUIElementGetTypeID()
        else { return }
        AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString)
    }

    /// The windows of the app `pid`: those it lists, and those of `before` it does
    /// not, which are on another desktop or a tab behind another.
    private static func windows(of pid: pid_t, before: [Known]) -> [Seen] {
        let listed = value(AXUIElementCreateApplication(pid), kAXWindowsAttribute)
        if listed.error == .cannotComplete {
            // It hangs, and has the windows it had.
            return before.map {
                Seen(
                    element: $0.element, title: $0.title, frame: nil, isMinimized: false,
                    isListed: true, isTabBehind: $0.isTabBehind)
            }
        }
        let elements = listed.value as? [AXUIElement] ?? []
        var windows = elements.compactMap(describe)
        let missing = before.filter { known in
            !elements.contains { CFEqual($0, known.element) }
        }
        if missing.isEmpty { return windows }
        let behind = elements.flatMap(tabsBehind)
        for known in missing {
            let title = value(known.element, kAXTitleAttribute)
            guard title.error == .success || title.error == .cannotComplete else { continue }
            let now = title.value as? String ?? known.title
            // One behind another tab stays so until it is listed again, also once both
            // are out of sight.
            windows.append(
                Seen(
                    element: known.element, title: now, frame: nil, isMinimized: false,
                    isListed: false,
                    isTabBehind: known.isTabBehind || behind.contains { isTab($0, titled: now) }))
        }
        return windows
    }

    /// What its app says of `window`; nil if it is not one a person switches to, such
    /// as a palette or Finder's desktop.
    private static func describe(_ window: AXUIElement) -> Seen? {
        let names = [
            kAXRoleAttribute, kAXSubroleAttribute, kAXTitleAttribute, kAXMinimizedAttribute,
            kAXPositionAttribute, kAXSizeAttribute,
        ]
        var answer: CFArray?
        guard
            AXUIElementCopyMultipleAttributeValues(
                window, names as CFArray, AXCopyMultipleAttributeOptions(), &answer) == .success,
            let values = answer as? [AnyObject], values.count == names.count,
            values[0] as? String == kAXWindowRole,
            // A minimized window is a dialog to macOS, whatever it was before.
            [kAXStandardWindowSubrole, kAXDialogSubrole].contains(values[1] as? String)
        else { return nil }
        return Seen(
            element: window, title: values[2] as? String ?? "",
            frame: frame(position: values[4], size: values[5]),
            isMinimized: values[3] as? Bool ?? false, isListed: true)
    }

    private static func frame(position: AnyObject, size: AnyObject) -> CGRect? {
        var frame = CGRect.zero
        guard CFGetTypeID(position) == AXValueGetTypeID(), CFGetTypeID(size) == AXValueGetTypeID(),
            AXValueGetValue(position as! AXValue, .cgPoint, &frame.origin),
            AXValueGetValue(size as! AXValue, .cgSize, &frame.size)
        else { return nil }
        return frame
    }

    /// The titles of the tabs of `window` that are not in front, each of which is a
    /// window of its own to macOS.
    private static func tabsBehind(_ window: AXUIElement) -> [String] {
        let children = value(window, kAXChildrenAttribute).value as? [AXUIElement] ?? []
        return children.filter { value($0, kAXRoleAttribute).value as? String == kAXTabGroupRole }
            .flatMap { value($0, kAXTabsAttribute).value as? [AXUIElement] ?? [] }
            .filter { value($0, kAXValueAttribute).value as? Int != 1 }
            .compactMap { value($0, kAXTitleAttribute).value as? String }
    }

    /// Whether the tab called `tab` is the window called `title`, which can say more,
    /// such as that it was edited.
    static func isTab(_ tab: String, titled title: String) -> Bool {
        title == tab || title.hasPrefix(tab + " — ") || tab.hasPrefix(title + " — ")
    }

    /// The windows on the screen, front to back. Where they are needs no permission.
    private static func framesInSight() -> [(pid: pid_t, frame: CGRect)?] {
        let list = CGWindowListCopyWindowInfo(
            [.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
        return (list as? [[String: Any]] ?? []).map { window in
            guard window[kCGWindowLayer as String] as? Int == 0,
                let pid = window[kCGWindowOwnerPID as String] as? pid_t,
                let bounds = window[kCGWindowBounds as String] as? NSDictionary,
                let frame = CGRect(dictionaryRepresentation: bounds as CFDictionary)
            else { return nil }
            return (pid, frame)
        }
    }

    /// How many windows are in front of `window`, taking it from `frames` so that
    /// another with the same frame gets the next place.
    private static func depth(
        of window: Seen, in frames: inout [(pid: pid_t, frame: CGRect)?], of pid: pid_t
    ) -> Int {
        guard let frame = window.frame,
            let depth = frames.firstIndex(where: { $0.map { $0.pid == pid && $0.frame == frame } ?? false })
        else { return .max - 1 }
        frames[depth] = nil
        return depth
    }

    /// The id of the window the person is in: the one with the keyboard in the app in
    /// front, or the one it belongs to, as of a palette or a sheet.
    private static func current(among known: [Known]) -> UInt64? {
        guard let app = NSWorkspace.shared.frontmostApplication else { return nil }
        let element = AXUIElementCreateApplication(app.processIdentifier)
        for attribute in [kAXFocusedWindowAttribute, kAXMainWindowAttribute] {
            if let window = value(element, attribute).value,
                let match = known.first(where: { CFEqual($0.element, window) })
            {
                return match.id
            }
        }
        return nil
    }

    private static func value(
        _ element: AXUIElement, _ attribute: String
    ) -> (error: AXError, value: CFTypeRef?) {
        var value: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(element, attribute as CFString, &value)
        return (error, value)
    }

    private static func set(_ element: AXUIElement, _ attribute: String, _ value: CFTypeRef) {
        AXUIElementSetAttributeValue(element, attribute as CFString, value)
    }
}
