/// What could not be done with a Result, in two lines on the row that failed
/// (rulebook, E8 and W5).
public struct ActionFailure: Equatable, Sendable {
    /// In place of the Result's name: "Couldn't open Taxes.pdf".
    public let what: String
    /// Under it: why, or what to do.
    public let why: String

    public init(what: String, why: String) {
        self.what = what
        self.why = why
    }

    /// `what` failed, as the app, file or folder is no longer where it was.
    static func gone(_ what: String) -> ActionFailure {
        ActionFailure(what: what, why: "It was moved or deleted")
    }

    /// macOS had no app take the address of `what`, a settings page or a web search.
    static func notOpened(_ what: String) -> ActionFailure {
        ActionFailure(what: what, why: "macOS did not open it. Try again")
    }

    /// No app on this Mac opens addresses that start with `scheme`, as that of
    /// `what`, a Quicklink, does.
    static func noApp(_ what: String, opens scheme: String) -> ActionFailure {
        ActionFailure(what: what, why: "No app on this Mac opens \(scheme): addresses")
    }

    /// A Snippet pastes the text on the clipboard, and there is none.
    static let noClipboardText = ActionFailure(
        what: "No text on the clipboard",
        why: "This Snippet pastes what you copied last. Copy some text first")

    /// The window `title` was closed since it was listed.
    static func windowGone(_ title: String) -> ActionFailure {
        ActionFailure(what: "Couldn't find \(title)", why: "It was closed")
    }

    /// `text` could not be put on the pasteboard.
    static func notCopied(_ text: String) -> ActionFailure {
        ActionFailure(what: "Couldn't copy \(text)", why: "The clipboard did not take it. Try again")
    }

    /// macOS did not perform `command`, and what performs it `said` why. Nil
    /// when the person said no to macOS asking: there is nothing to tell.
    public static func of(_ command: SystemCommand, said: String = "") -> ActionFailure? {
        // userCanceledErr
        if said.contains("(-128)") { return nil }
        let words: (what: String, instead: String)
        switch command {
        case .lockScreen: words = ("lock the screen", "it from the Apple menu")
        case .sleep: words = ("put this Mac to sleep", "it from the Apple menu")
        case .restart: words = ("restart this Mac", "it from the Apple menu")
        case .shutDown: words = ("shut down this Mac", "it from the Apple menu")
        case .emptyTrash: words = ("empty the Trash", "it from Finder")
        case .toggleDarkMode: words = ("toggle Dark Mode", "System Settings, Appearance")
        }
        return ActionFailure(
            what: "Couldn't \(words.what)",
            // errAEEventNotPermitted: Ferrolight may not control the app that does it.
            why: said.contains("(-1743)")
                ? "Allow Ferrolight in System Settings, Privacy & Security, Automation"
                : "macOS could not do it. Try \(words.instead)")
    }
}
