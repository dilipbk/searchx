import AppKit

/// Keeps one Ferrolight running at a time. Two copies would write the same
/// settings and clipboard history, and after an update the person could go on
/// using the old one without knowing it. The copy just opened takes over, as
/// after an update it is the new one; on Windows the one already running stays.
public enum OtherCopies {
    /// The app's permanent identifier, also asked for by a build run outside a
    /// bundle, which has none of its own.
    static let identifier = "io.github.dilipbk.ferrolight"
    /// The options of runs that only check or measure the app. They never take
    /// over from another copy, and no copy takes over from them.
    static let checkingOptions: Set<String> = ["--self-check", "--measure"]

    /// A running copy.
    struct Copy: Equatable {
        let processID: pid_t
        /// When it started, in seconds since 1970.
        let started: TimeInterval
        let arguments: [String]
    }

    /// The copies among `others` that `me` asks to quit: those that started
    /// before it. A later one takes over from `me` instead, so of two opened
    /// together one is left.
    static func toQuit(_ others: [Copy], for me: Copy) -> [Copy] {
        others.filter {
            ($0.started, $0.processID) < (me.started, me.processID)
                && checkingOptions.isDisjoint(with: $0.arguments)
        }
    }

    /// Asks every copy opened before this one to quit, and waits for them to
    /// end, as each saves its file index first. False if one is still running
    /// after `timeout` seconds; none is ever forced to quit.
    @MainActor
    public static func takeOver(timeout: TimeInterval = 10) -> Bool {
        guard let me = Copy(processID: getpid()) else { return true }
        let running = NSRunningApplication.runningApplications(withBundleIdentifier: identifier)
        let earlier = Set(
            toQuit(running.compactMap { Copy(processID: $0.processIdentifier) }, for: me)
                .map(\.processID))
        let others = running.filter { earlier.contains($0.processIdentifier) }
        others.forEach { $0.terminate() }
        // `isTerminated` changes only while the run loop runs.
        let deadline = Date(timeIntervalSinceNow: timeout)
        while others.contains(where: { !$0.isTerminated }) {
            guard Date() < deadline else { return false }
            RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.05))
        }
        return true
    }

    /// Says that the other copy did not quit, before this one ends.
    @MainActor
    public static func stillRunningAlert() -> NSAlert {
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "Another Ferrolight is still running"
        alert.informativeText = "Quit it from its menu-bar icon, then open this one again."
        return alert
    }
}

extension OtherCopies.Copy {
    /// Reads the process from the kernel; nil if it has ended or is not the
    /// person's own.
    init?(processID: pid_t) {
        var info = proc_bsdinfo()
        let size = Int32(MemoryLayout<proc_bsdinfo>.size)
        guard proc_pidinfo(processID, PROC_PIDTBSDINFO, 0, &info, size) == size,
            let arguments = Self.arguments(of: processID)
        else { return nil }
        self.init(
            processID: processID,
            started: TimeInterval(info.pbi_start_tvsec)
                + TimeInterval(info.pbi_start_tvusec) / 1_000_000,
            arguments: arguments)
    }

    /// KERN_PROCARGS2 gives the number of arguments, the program's path, NULs
    /// up to a word boundary, then each argument ended by a NUL.
    private static func arguments(of processID: pid_t) -> [String]? {
        var name = [CTL_KERN, KERN_PROCARGS2, processID]
        var size = 0
        guard sysctl(&name, 3, nil, &size, nil, 0) == 0 else { return nil }
        var bytes = [UInt8](repeating: 0, count: size)
        guard sysctl(&name, 3, &bytes, &size, nil, 0) == 0, size > MemoryLayout<Int32>.size
        else { return nil }
        let count = bytes.withUnsafeBytes { Int($0.loadUnaligned(as: Int32.self)) }
        let afterPath = bytes[MemoryLayout<Int32>.size..<size].drop { $0 != 0 }.drop { $0 == 0 }
        return afterPath.split(separator: 0, omittingEmptySubsequences: false)
            .prefix(count).map { String(decoding: $0, as: UTF8.self) }
    }
}
