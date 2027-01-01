import Foundation

/// Something that can be done with a Result, as Command-K lists it: what
/// Return does, and the secondary actions besides it. Which of them a Result
/// has follows from its Kind alone; the Results themselves, and their order,
/// are the core's (ADR 0004).
public enum ResultAction: Hashable, Sendable {
    /// What Return does: open, run, copy, paste or search.
    case choose
    /// Shows an app, file or folder selected in a Finder window.
    case revealInFinder
    /// Copies an app's, file's or folder's full path, or the address a
    /// Quicklink opens, with the words typed for it.
    case copyPath
    /// Copies an app's, file's or folder's name.
    case copyName
    /// Lists the apps that can open a file or folder, to open it with one.
    case openWith
    /// Pastes a clipboard entry of formatted text with its formatting.
    case pasteWithFormatting
    /// Copies a copied colour written another way.
    case copyAs(ColourNotation)
    /// Pins a clipboard entry, or unpins it.
    case togglePin
    /// Deletes a clipboard entry.
    case delete
    /// Shows an Item in Settings, to give it a Keyword or a hotkey (ADR 0020).
    case setKeys
    /// Shows a Quicklink or a Snippet in Settings, to change it.
    case editInSettings
    /// Copies the text of a Snippet, filled in, without pasting it.
    case copyText
    /// Makes a Snippet of a copied text, in Settings.
    case saveAsSnippet
    /// Closes an open window, as its close button does.
    case closeWindow
    /// Minimizes an open window to the Dock.
    case minimizeWindow
    /// Shows the Preview beside the Results, or hides it.
    case togglePreview

    /// What can be done with `result`, what Return does first: for an app,
    /// also revealing it, copying its path or name, and showing or hiding the
    /// Preview; for a file or folder, opening it with another app too; for a
    /// clipboard entry, pasting formatted text with its formatting, copying a
    /// colour each way it is written, pinning, deleting, making a Snippet of a text
    /// and the Preview; for a Quicklink, editing it, and copying its address unless
    /// that waits for words; for a Snippet, copying and editing it;
    /// for an open window, closing and minimizing it. Every Item but a clipboard entry can be given a Keyword or a hotkey.
    /// Every other Result lists only what Return does, and a notice that cannot be
    /// chosen lists nothing.
    public static func actions(for result: SearchResult) -> [ResultAction] {
        guard result.isChoosable else { return [] }
        switch result.kind {
        case .app:
            return [.choose, .revealInFinder, .copyPath, .copyName, .setKeys, .togglePreview]
        case .file, .folder:
            return [
                .choose, .revealInFinder, .copyPath, .copyName, .openWith, .setKeys, .togglePreview,
            ]
        case .clipboard:
            var actions: [ResultAction] = [.choose]
            if result.clipboard?.content == .richText { actions.append(.pasteWithFormatting) }
            if case .colour? = result.clipboard?.type {
                actions += ColourNotation.allCases.map(ResultAction.copyAs)
            }
            actions += [.togglePin, .delete]
            if let content = result.clipboard?.content, [.text, .richText].contains(content) {
                actions.append(.saveAsSnippet)
            }
            actions.append(.togglePreview)
            return actions
        case .quicklink:
            return result.fill == nil
                ? [.choose, .copyPath, .setKeys, .editInSettings]
                : [.choose, .setKeys, .editInSettings]
        case .snippet: return [.choose, .copyText, .setKeys, .editInSettings, .togglePreview]
        case .settingsPage, .command: return [.choose, .setKeys]
        case .window:
            return result.windowID == 0 ? [.choose] : [.choose, .closeWindow, .minimizeWindow]
        case .answer, .suggestion, .webSearch, .scope:
            return [.choose]
        }
    }

    /// How the action is worded in the list for `result`, while the Preview is
    /// on if `showsPreview`.
    public func title(for result: SearchResult, showsPreview: Bool) -> String {
        switch self {
        case .choose: return Self.chooseTitle(for: result)
        case .revealInFinder: return "Reveal in Finder"
        case .copyPath: return result.kind == .quicklink ? "Copy Address" : "Copy Path"
        case .copyName: return "Copy Name"
        case .openWith: return "Open With…"
        case .pasteWithFormatting: return "Paste with Formatting"
        case .copyAs(let notation): return "Copy as \(notation.label)"
        case .togglePin: return result.clipboard?.isPinned == true ? "Unpin" : "Pin"
        case .delete: return "Delete"
        case .setKeys: return "Set Keyword or Hotkey…"
        case .editInSettings: return "Edit in Settings"
        case .copyText: return "Copy"
        case .saveAsSnippet: return "Save as Snippet…"
        case .closeWindow: return "Close Window"
        case .minimizeWindow: return "Minimize Window"
        case .togglePreview: return showsPreview ? "Hide Preview" : "Show Preview"
        }
    }

    /// What Return does to `result`, in the one word its Key Hint gives it:
    /// "Open", "Run", "Copy", "Paste", "Use", "Switch" or "Search"; for a Scope
    /// offered, "Search in it".
    static func keyHintWord(for result: SearchResult) -> String {
        switch result.kind {
        case .app, .file, .folder, .settingsPage: return "Open"
        case .command: return "Run"
        case .answer: return "Copy"
        case .clipboard, .snippet: return "Paste"
        case .suggestion: return "Use"
        case .webSearch: return "Search"
        case .scope: return "Search in it"
        case .window: return result.windowID == 0 ? "Allow" : "Switch"
        // It waits for its words: its Keyword is put in the field, as a Suggestion is.
        case .quicklink: return result.fill == nil ? "Open" : "Use"
        }
    }

    /// How what Return does is worded for `result`.
    private static func chooseTitle(for result: SearchResult) -> String {
        switch result.kind {
        case .app, .file, .folder: return "Open"
        case .settingsPage: return "Open in System Settings"
        case .command: return "Run"
        case .answer: return "Copy Answer"
        case .clipboard, .snippet: return "Paste"
        case .suggestion: return "Use Suggestion"
        case .webSearch: return "Search the Web"
        case .scope: return "Search in It"
        case .window: return result.windowID == 0 ? "Allow in System Settings" : "Switch to Window"
        case .quicklink: return result.fill == nil ? "Open" : "Use Quicklink"
        }
    }

    /// The keys that do it at once, shown beside it; nil for Open With, for
    /// copying a colour another way or a Snippet, for minimizing a window, and for what is changed in
    /// Settings, which are reached from the list.
    public var shortcut: String? {
        switch self {
        case .choose: return "↩"
        case .revealInFinder: return "⌘↩"
        case .copyPath: return "⌥⌘C"
        case .copyName: return "⇧⌘C"
        case .openWith, .copyAs, .copyText, .setKeys, .editInSettings, .saveAsSnippet,
            .minimizeWindow:
            return nil
        case .closeWindow: return "⌘W"
        case .pasteWithFormatting: return "⌥↩"
        case .togglePin: return "⌘P"
        case .delete: return "⌘⌫"
        case .togglePreview: return "⌘Y"
        }
    }

    /// The symbol beside it in the list.
    var symbol: String {
        switch self {
        case .choose: return "return"
        case .revealInFinder: return "folder"
        case .copyPath, .copyAs, .copyText: return "doc.on.doc"
        case .copyName: return "textformat"
        case .openWith: return "square.grid.2x2"
        case .pasteWithFormatting: return "doc.richtext"
        case .togglePin: return "pin"
        case .delete: return "trash"
        case .setKeys: return "keyboard"
        case .editInSettings: return "pencil"
        case .saveAsSnippet: return ResultRows.scopeSymbol("Snippets")
        case .closeWindow: return "xmark"
        case .minimizeWindow: return "minus"
        case .togglePreview: return "sidebar.right"
        }
    }
}

/// An app that can open a file or folder, as macOS lists them for Open With.
public struct OpenWithApp: Hashable, Sendable {
    /// Its name, as Finder shows it.
    public let name: String
    /// Its full path.
    public let path: String
    /// Whether macOS opens the file or folder with it by default.
    public let isDefault: Bool

    public init(name: String, path: String, isDefault: Bool) {
        self.name = name
        self.path = path
        self.isDefault = isDefault
    }

    /// `apps` as Open With lists them: the default app first, then the
    /// others by name as Finder sorts them, each app once.
    public static func ordered(_ apps: [OpenWithApp]) -> [OpenWithApp] {
        var seen = Set<String>()
        let unique = apps.filter { seen.insert($0.path).inserted }
        return unique.sorted { first, second in
            if first.isDefault != second.isDefault { return first.isDefault }
            return first.name.localizedStandardCompare(second.name) == .orderedAscending
        }
    }
}

/// The list Command-K shows in place of the Results: what can be done with
/// one Result, or, once Open With is chosen, the apps that can open it.
public struct ActionList: Equatable, Sendable {
    /// The Result it is about.
    public let result: SearchResult
    /// What can be done with it, what Return does first.
    public let actions: [ResultAction]
    /// The apps Open With lists, the default first; empty unless `actions`
    /// has Open With.
    public let apps: [OpenWithApp]
    /// Whether it lists `apps` instead of `actions`.
    public internal(set) var isOpenWith: Bool
    /// The position of the selected entry among those listed.
    public internal(set) var selectedIndex: Int

    init(
        result: SearchResult, actions: [ResultAction], apps: [OpenWithApp],
        isOpenWith: Bool = false, selectedIndex: Int = 0
    ) {
        self.result = result
        self.actions = actions
        self.apps = apps
        self.isOpenWith = isOpenWith
        self.selectedIndex = selectedIndex
    }

    /// How many entries it lists.
    public var count: Int { isOpenWith ? apps.count : actions.count }
}
