import AppKit
import Foundation

/// A Command Ferrolight performs on this Mac when it is chosen. The app gives
/// each to the core as an Item (`items`), and the core finds, ranks and learns
/// about it like an app; the locator it hands back is the raw value.
public enum SystemCommand: String, CaseIterable, Sendable {
    case lockScreen = "lock-screen"
    case sleep
    case restart
    case shutDown = "shut-down"
    case emptyTrash = "empty-trash"
    case toggleDarkMode = "toggle-dark-mode"

    /// The Commands as Items for the core, with their names as macOS words them.
    public static var items: [Item] {
        allCases.map { Item(name: $0.name, locator: $0.rawValue) }
    }

    /// The Command a Result the core gave points at; nil for any other Result.
    public init?(_ result: SearchResult) {
        guard result.kind == .command else { return nil }
        self.init(rawValue: result.locator)
    }

    /// The name a Query is matched against.
    public var name: String {
        switch self {
        case .lockScreen: return "Lock Screen"
        case .sleep: return "Sleep"
        case .restart: return "Restart"
        case .shutDown: return "Shut Down"
        case .emptyTrash: return "Empty Trash"
        case .toggleDarkMode: return "Toggle Dark Mode"
        }
    }

    /// What a Command that asks before it runs shows in its row while asking.
    public struct Confirmation: Equatable, Sendable {
        /// Shown in place of the Command's name.
        public let question: String
        /// Shown under it: what Return and Esc do now.
        public let hint: String
    }

    /// How a Command asks before it runs: Restart, Shut Down and Empty Trash
    /// cannot be undone, so Return asks first and runs them only when pressed
    /// again. Nil for the others, which run at once.
    public var confirmation: Confirmation? {
        switch self {
        case .restart:
            return Confirmation(
                question: "Restart now?", hint: "Press Return again to restart, Esc to cancel")
        case .shutDown:
            return Confirmation(
                question: "Shut down now?", hint: "Press Return again to shut down, Esc to cancel")
        case .emptyTrash:
            return Confirmation(
                question: "Empty the Trash?", hint: "Press Return again to empty it, Esc to cancel")
        case .lockScreen, .sleep, .toggleDarkMode:
            return nil
        }
    }

    /// The SF Symbol drawn beside the Command.
    public var symbol: String {
        switch self {
        case .lockScreen: return "lock.fill"
        case .sleep: return "moon.fill"
        case .restart: return "arrow.clockwise"
        case .shutDown: return "power"
        case .emptyTrash: return "trash"
        case .toggleDarkMode: return "circle.lefthalf.filled"
        }
    }
}

/// Runs Commands on this Mac. It decides nothing (ADR 0004): it is handed a
/// Command the person chose, and has macOS perform it.
public enum CommandRunner {
    /// How a Command is performed.
    enum Invocation: Equatable {
        /// Locks the screen at once, as Control-Command-Q does, by the function
        /// macOS's own Lock Screen uses.
        case lockScreen
        /// Runs the program at the path with the arguments, without waiting.
        case program(String, [String])
    }

    /// The AppleScript run by `osascript` for each Command run that way. Restart
    /// and Shut Down send loginwindow the events Apple documents for them
    /// (Technical Q&A QA1134), which quit the apps first as the Apple menu
    /// does, without loginwindow's own confirmation; Empty Trash asks Finder,
    /// and Toggle Dark Mode asks System Events. The first time, macOS asks the
    /// person to let Ferrolight control Finder and System Events.
    static func invocation(for command: SystemCommand) -> Invocation {
        switch command {
        case .lockScreen:
            return .lockScreen
        case .sleep:
            return .program("/usr/bin/pmset", ["sleepnow"])
        case .restart:
            return appleScript(#"tell application "loginwindow" to «event aevtrest»"#)
        case .shutDown:
            return appleScript(#"tell application "loginwindow" to «event aevtshut»"#)
        case .emptyTrash:
            return appleScript(#"tell application "Finder" to empty trash"#)
        case .toggleDarkMode:
            return appleScript(
                #"tell application "System Events" to tell appearance preferences to set dark mode to not dark mode"#
            )
        }
    }

    private static func appleScript(_ script: String) -> Invocation {
        .program("/usr/bin/osascript", ["-e", script])
    }

    /// Whether this Mac has what performs `command`: the program it runs, or
    /// the function that locks the screen. Checks without performing it.
    public static func isAvailable(_ command: SystemCommand) -> Bool {
        switch invocation(for: command) {
        case .lockScreen: return lockScreenFunction() != nil
        case .program(let path, _): return FileManager.default.isExecutableFile(atPath: path)
        }
    }

    /// Performs `command`. A Command that cannot be performed is logged, and
    /// `failed` told what to say, once what performs it has ended.
    @MainActor
    public static func run(
        _ command: SystemCommand, failed: @escaping @MainActor @Sendable (ActionFailure) -> Void
    ) {
        switch invocation(for: command) {
        case .lockScreen:
            guard let lock = lockScreenFunction() else {
                NSLog("Ferrolight could not lock the screen: its function was not found")
                if let failure = ActionFailure.of(command) { failed(failure) }
                return
            }
            _ = lock()
        case .program(let path, let arguments):
            let process = Process()
            process.executableURL = URL(fileURLWithPath: path)
            process.arguments = arguments
            let errors = Pipe()
            process.standardError = errors
            let name = command.name
            process.terminationHandler = { process in
                guard process.terminationStatus != 0 else { return }
                let said = String(
                    decoding: errors.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
                NSLog(
                    "Ferrolight could not %@: %@ exited with %d: %@", name, path,
                    process.terminationStatus, said)
                guard let failure = ActionFailure.of(command, said: said) else { return }
                DispatchQueue.main.async { MainActor.assumeIsolated { failed(failure) } }
            }
            do {
                try process.run()
            } catch {
                NSLog("Ferrolight could not %@: %@", name, error.localizedDescription)
                if let failure = ActionFailure.of(command) { failed(failure) }
            }
        }
    }

    typealias LockScreen = @convention(c) () -> Int32

    /// The function that locks the screen at once, from the private login
    /// framework that macOS's own Lock Screen uses; nil if it is not there.
    static func lockScreenFunction() -> LockScreen? {
        let framework = "/System/Library/PrivateFrameworks/login.framework/Versions/Current/login"
        guard let handle = dlopen(framework, RTLD_LAZY),
            let symbol = dlsym(handle, "SACLockScreenImmediate")
        else { return nil }
        return unsafeBitCast(symbol, to: LockScreen.self)
    }
}
