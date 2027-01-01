import SwiftUI

/// The settings window's tabs, in order.
public enum SettingsPage: CaseIterable, Sendable {
    case general
    case files
    case clipboard
    case web

    public var title: String {
        switch self {
        case .general: return "General"
        case .files: return "Files"
        case .clipboard: return "Clipboard"
        case .web: return "Web & Privacy"
        }
    }

    /// The system symbol above the title in the toolbar.
    var symbol: String {
        switch self {
        case .general: return "gearshape"
        case .files: return "folder"
        case .clipboard: return "clipboard"
        case .web: return "hand.raised"
        }
    }
}

/// One tab of the settings window: a view of settings.toml, every setting read
/// from the core and changed through it. What the core refuses is explained
/// beside the setting, and what it could not use in the file is listed at the
/// top of every tab.
public struct SettingsView: View {
    @ObservedObject var model: SettingsModel
    let page: SettingsPage
    /// The tallest the tab may be on the screen it is on; what is longer scrolls.
    let maxHeight: () -> CGFloat
    /// Asks the person for a folder, then calls back with its path.
    let chooseFolder: (_ chosen: @escaping (String) -> Void) -> Void
    /// Opens settings.toml in a text editor.
    let openFile: () -> Void
    @State private var confirmingReset = false
    /// How tall everything in the tab is, once it has been laid out.
    @State private var contentHeight: CGFloat = 320
    /// Whether the keyboard is in the text of a Snippet, where Return starts a new line.
    @FocusState private var isWritingText: Bool

    static let width: CGFloat = 560

    /// The search engines the core can use, by key, with the names people know.
    static let searchEngines: [(key: String, name: String)] = [
        ("google", "Google"), ("duckduckgo", "DuckDuckGo"), ("bing", "Bing"),
        ("brave", "Brave Search"), ("ecosia", "Ecosia"), ("kagi", "Kagi"),
    ]

    public init(
        model: SettingsModel, page: SettingsPage, maxHeight: @escaping () -> CGFloat = { .infinity },
        chooseFolder: @escaping (_ chosen: @escaping (String) -> Void) -> Void,
        openFile: @escaping () -> Void
    ) {
        self.model = model
        self.page = page
        self.maxHeight = maxHeight
        self.chooseFolder = chooseFolder
        self.openFile = openFile
    }

    public var body: some View {
        ScrollViewReader { scroll in
            form.onChange(of: editShown, initial: true) { _, shown in
                guard shown != nil else { return }
                // Down to its buttons, once it is laid out: the list can be longer than the window.
                Task { scroll.scrollTo(Self.editButtonsID) }
            }
        }
    }

    /// Which Quicklink, Item or Snippet the form on this tab is of, its hotkey, which can add
    /// a warning, and why it was refused; nil while there is no form.
    private var editShown: [String?]? {
        switch page {
        case .web:
            return model.quicklinkEdit.map { [$0.savedAddress, $0.link.hotkey, model.notice?.text] }
        case .general:
            return model.itemEdit.map { [$0.locator, $0.hotkey, model.notice?.text] }
        case .clipboard:
            return model.snippetEdit.map { [$0.savedName, $0.snippet.hotkey, model.notice?.text] }
        case .files: return nil
        }
    }

    private var form: some View {
        Form {
            if model.settings.isDamaged {
                damagedBanner
            } else if !model.settings.problems.isEmpty {
                problemsBanner
            }
            Group {
                switch page {
                case .general: general
                case .files: files
                case .clipboard: clipboard
                case .web: web
                }
            }
            .disabled(model.settings.isDamaged)
            if page == .general { settingsFile }
        }
        .formStyle(.grouped)
        .scrollBounceBehavior(.basedOnSize)
        .onScrollGeometryChange(for: CGFloat.self) { geometry in
            geometry.contentSize.height + geometry.contentInsets.top + geometry.contentInsets.bottom
        } action: { _, height in
            contentHeight = height
        }
        .frame(width: Self.width, height: min(contentHeight, maxHeight()))
        .alert("Reset every setting to its default?", isPresented: $confirmingReset) {
            // Return presses it: macOS gives a destructive button no key, and
            // the old file is kept.
            Button("Reset") { model.reset() }
                .keyboardShortcut(.defaultAction)
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(
                "Your Quicklinks, Snippets, keywords and hotkeys go too. The settings file as it is now is kept beside it as settings.toml.old."
            )
        }
    }

    // MARK: Pages

    @ViewBuilder private var general: some View {
        Section {
            LabeledContent("Hotkey") {
                HotKeyRecorder(model: model, key: SettingKey.hotkey, name: "Hotkey")
            }
            notice(SettingKey.hotkey)
            KeyPicker(
                title: "Appearance", choices: [.system, .light, .dark],
                selection: Binding(get: { model.settings.theme }, set: { model.setTheme($0) }),
                label: { Text($0 == .system ? "System" : $0 == .light ? "Light" : "Dark") }
            )
            .pickerStyle(.segmented)
            .accessibilityLabel("Appearance")
            notice(SettingKey.theme)
            KeyToggle(
                title: "Start Ferrolight when you log in", isOn: model.settings.startsAtLogin,
                set: model.setStartsAtLogin)
            notice(SettingKey.startAtLogin)
        }
        Section {
            KeyToggle(
                title: "Show open windows in search",
                detail: "Found by their titles. Type /window to list them all.",
                isOn: model.settings.showsWindowsInSearch, set: model.setShowsWindowsInSearch)
            notice(SettingKey.showWindowsInSearch)
            LabeledContent {
                HotKeyRecorder(model: model, key: SettingKey.windowsHotkey, name: "Open windows hotkey")
            } label: {
                Text("Open windows hotkey")
                Text("Lists them at once, from any app.")
            }
            notice(SettingKey.windowsHotkey)
        }
        items
    }

    /// The Items with a Keyword or a hotkey (ADR 0020). One is added from the
    /// panel, where it is found.
    private var items: some View {
        Section("Keywords and hotkeys") {
            let edit = model.itemEdit
            let isListed = model.settings.items.contains { item in
                edit.map { item.isSame(as: $0) } ?? false
            }
            if model.settings.items.isEmpty, edit == nil {
                Text(
                    "Find an app, a file or anything else in Ferrolight, press ⌘K and choose Set Keyword or Hotkey… Then a short word finds it at once, or keys open it from any app."
                )
                .foregroundStyle(.secondary)
            }
            ForEach(Array(model.settings.items.enumerated()), id: \.offset) { _, item in
                if let edit, item.isSame(as: edit) {
                    itemForm(edit)
                } else {
                    itemRow(item)
                        // What is being typed is saved or cancelled first.
                        .disabled(edit != nil)
                }
            }
            if let edit, !isListed { itemForm(edit) }
            if edit == nil { notice(SettingKey.items) }
        }
    }

    private func itemRow(_ item: ItemKeys) -> some View {
        listRow(
            symbol: Self.symbol(of: item), name: item.name,
            details: [item.keyword, Self.symbols(of: item.hotkey)],
            problems: [item.isGone ? "Not found" : nil, model.hotKeyProblem(item.hotkey)],
            edit: { model.editItem(item) }, remove: { model.removeItem(item) })
    }

    /// The Item being given a Keyword or a hotkey, as they are typed.
    @ViewBuilder private func itemForm(_ item: ItemKeys) -> some View {
        HStack(spacing: 8) {
            Image(systemName: Self.symbol(of: item))
                .foregroundStyle(.secondary)
                .frame(width: Self.listSymbolWidth)
                .accessibilityHidden(true)
            Text(item.name)
                .lineLimit(1)
                .truncationMode(.middle)
        }
        KeyField(
            title: "Keyword", prompt: "A short word, such as ps",
            text: Binding(
                get: { model.itemEdit?.keyword ?? "" }, set: { model.itemEdit?.keyword = $0 }),
            startsFocused: true
        )
        .onSubmit { model.saveItem() }
        formHotKey(SettingKey.items)
        notice(SettingKey.items)
        formButtons(cancel: model.cancelItem, save: model.saveItem)
    }

    /// The hotkey of the form whose list is the setting `key`, and what the keys
    /// type until they are one.
    @ViewBuilder private func formHotKey(_ key: String) -> some View {
        LabeledContent {
            HotKeyRecorder(model: model, key: key, name: "Hotkey")
        } label: {
            Text("Hotkey")
            Text("Works in any app.")
        }
        if let combination = HotKeyCombination(model.hotKey(key)),
            let character = combination.typedCharacter()
        {
            caution(combination.warning(typing: character))
        }
    }

    private func formButtons(
        cancel: @escaping () -> Void, save: @escaping () -> Void, returnSaves: Bool = true
    ) -> some View {
        HStack {
            Spacer()
            KeyButton("Cancel", action: cancel)
                .keyboardShortcut(.cancelAction)
            KeyButton("Save", action: save)
                .keyboardShortcut(returnSaves ? KeyboardShortcut.defaultAction : nil)
        }
        .id(Self.editButtonsID)
    }

    private static let editButtonsID = "edit buttons"
    /// The room of each symbol in a list, whatever its own width, so that the names line up.
    private static let listSymbolWidth: CGFloat = 16

    /// The symbol beside an Item listed: a Command's own, and otherwise its Kind's.
    static func symbol(of item: ItemKeys) -> String {
        switch item.kind {
        case .app: return ResultRows.scopeSymbol("Apps")
        case .folder: return ResultRows.scopeSymbol("Folders")
        case .settingsPage: return ResultRows.scopeSymbol("Settings pages")
        case .command: return SystemCommand(rawValue: item.locator)?.symbol ?? "terminal"
        default: return ResultRows.scopeSymbol("Files")
        }
    }

    /// The keys `hotkey` as menus write them, such as "⌥⇧P"; empty for none.
    static func symbols(of hotkey: String) -> String {
        HotKeyCombination(hotkey)?.symbols ?? hotkey
    }

    @ViewBuilder private var files: some View {
        folderList(
            "Indexed folders", model.settings.indexedFolders, key: SettingKey.indexedFolders,
            empty: "No folder is indexed, so no file is found.")
        Section {
            KeyToggle(
                title: "Also search built-in drives",
                detail:
                    "While your home folder is indexed: the Shared folder, and every drive inside this Mac. An external or network drive is searched only if you add it above.",
                isOn: model.settings.indexesBuiltInDrives, set: model.setIndexesBuiltInDrives)
            notice(SettingKey.builtInDrives)
        }
        folderList(
            "Left out", model.settings.excludedFolders, key: SettingKey.excludedFolders,
            empty: "Nothing inside the indexed folders is left out.")
    }

    @ViewBuilder private var clipboard: some View {
        Section {
            KeyToggle(
                title: "Keep a history of what you copy",
                detail: "What you copy is kept encrypted on this Mac. Type /clipboard to find it.",
                isOn: model.settings.keepsClipboardHistory == true,
                set: model.setKeepsClipboardHistory)
            notice(SettingKey.keepClipboardHistory)
            KeyPicker(
                title: "Keep entries for", choices: model.keepDaysChoices,
                selection: Binding(
                    get: { model.settings.clipboardKeepDays },
                    set: { model.setClipboardKeepDays($0) }),
                label: { Text($0 == 1 ? "1 day" : "\($0) days") }
            )
            .accessibilityLabel("Keep entries for")
            notice(SettingKey.clipboardKeepDays)
            LabeledContent {
                HotKeyRecorder(
                    model: model, key: SettingKey.clipboardHotkey, name: "Clipboard hotkey")
            } label: {
                Text("Clipboard hotkey")
                Text("Shows the clipboard history at once, from any app.")
            }
            notice(SettingKey.clipboardHotkey)
        }
        snippets
    }

    /// The Snippets, by name, with the one removed last in the place it had.
    private var snippets: some View {
        Section {
            let edit = model.snippetEdit
            let removed = model.removedSnippet
            if model.settings.snippets.isEmpty, edit == nil, removed == nil {
                Text("No Snippets yet. Add one here, or save something from the clipboard history.")
                    .foregroundStyle(.secondary)
            }
            ForEach(Array(model.settings.snippets.enumerated()), id: \.offset) { index, snippet in
                if let removed, removed.index == index { removedRow(removed.snippet) }
                if edit?.savedName == snippet.name {
                    snippetForm
                } else {
                    snippetRow(snippet)
                        // What is being typed is saved or cancelled first.
                        .disabled(edit != nil)
                }
            }
            if let removed, removed.index >= model.settings.snippets.count {
                removedRow(removed.snippet)
            }
            if let edit, edit.savedName == nil {
                snippetForm
            } else {
                KeyButton("Add Snippet…") { model.addSnippet() }
                    .disabled(edit != nil)
            }
            if edit == nil { notice(SettingKey.snippets) }
        } header: {
            Text("Snippets")
            Text("Text you paste by its name, its keyword or its hotkey.")
        }
    }

    private func snippetRow(_ snippet: Snippet) -> some View {
        listRow(
            symbol: ResultRows.scopeSymbol("Snippets"), name: snippet.name,
            details: [
                snippet.keyword, Self.symbols(of: snippet.hotkey), Self.start(of: snippet.text),
            ],
            problems: [model.hotKeyProblem(snippet.hotkey)], truncation: .tail,
            edit: { model.editSnippet(named: snippet.name) },
            remove: { model.removeSnippet(named: snippet.name) })
    }

    /// The start of `text` on one line, as much as a row could show.
    static func start(of text: String) -> String {
        text.prefix(200).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    /// In the place of a Snippet just removed: what puts it back.
    private func removedRow(_ snippet: Snippet) -> some View {
        HStack(spacing: 8) {
            Text("Removed “\(snippet.name)”")
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
            Spacer(minLength: 8)
            KeyButton("Undo") { model.undoRemovingSnippet() }
                .disabled(model.snippetEdit != nil)
        }
    }

    /// The Snippet being added or changed, as it is typed.
    @ViewBuilder private var snippetForm: some View {
        let startsAtKeyword = model.snippetEdit?.startsAtKeyword == true
        KeyField(
            title: "Name", prompt: "Address", text: typed(\Snippet.name),
            startsFocused: !startsAtKeyword
        )
        .onSubmit { model.saveSnippet() }
        KeyTextArea(title: "Text", text: typed(\Snippet.text), isFocused: $isWritingText)
        Text(
            "{date}, {time}, {isodate} and {clipboard} are filled in when you paste it. settings.toml keeps the text as it is, so don't put passwords here."
        )
        .font(.callout)
        .foregroundStyle(.secondary)
        KeyField(
            title: "Keyword", prompt: "A short word, such as addr", text: typed(\Snippet.keyword),
            startsFocused: startsAtKeyword
        )
        .onSubmit { model.saveSnippet() }
        formHotKey(SettingKey.snippets)
        notice(SettingKey.snippets)
        formButtons(
            cancel: model.cancelSnippet, save: model.saveSnippet, returnSaves: !isWritingText)
    }

    /// One part of the Snippet being added or changed.
    private func typed(_ part: WritableKeyPath<Snippet, String>) -> Binding<String> {
        Binding(
            get: { model.snippetEdit?.snippet[keyPath: part] ?? "" },
            set: { model.snippetEdit?.snippet[keyPath: part] = $0 })
    }

    @ViewBuilder private var web: some View {
        Section {
            KeyPicker(
                title: "Search engine",
                detail: "Nothing is sent until you choose \"Search the web for\".",
                choices: Self.searchEngines.map(\.key),
                selection: Binding(
                    get: { model.settings.searchEngine }, set: { model.setSearchEngine($0) }),
                label: { key in
                    Text(Self.searchEngines.first { $0.key == key }?.name ?? key)
                }
            )
            .accessibilityLabel("Search engine")
            notice(SettingKey.searchEngine)
        }
        quicklinks
        Section {
            KeyToggle(
                title: "Download exchange rates once a day",
                detail:
                    "Public rates from central banks, for converting currencies. Ferrolight connects to the internet only for these and when you choose Check for Updates, and sends nothing about you.",
                isOn: model.settings.downloadsExchangeRates, set: model.setDownloadsExchangeRates)
            notice(SettingKey.downloadExchangeRates)
        }
    }

    private var quicklinks: some View {
        Section("Quicklinks") {
            if model.settings.quicklinks.isEmpty {
                Text("Add a site or an app's link to open it by its name or its keyword.")
                    .foregroundStyle(.secondary)
            }
            ForEach(Array(model.settings.quicklinks.enumerated()), id: \.offset) { _, link in
                if model.quicklinkEdit?.savedAddress == link.address {
                    quicklinkForm
                } else {
                    quicklinkRow(link)
                        // What is being typed is saved or cancelled first.
                        .disabled(model.quicklinkEdit != nil)
                }
            }
            if let edit = model.quicklinkEdit, edit.savedAddress == nil {
                quicklinkForm
            } else {
                KeyButton("Add Quicklink…") { model.addQuicklink() }
                    .disabled(model.quicklinkEdit != nil)
            }
            if model.quicklinkEdit == nil { notice(SettingKey.quicklinks) }
        }
    }

    private func quicklinkRow(_ link: Quicklink) -> some View {
        listRow(
            symbol: "globe", name: link.name,
            details: [link.keyword, Self.symbols(of: link.hotkey), link.address],
            problems: [model.hotKeyProblem(link.hotkey)],
            edit: { model.editQuicklink(at: link.address) },
            remove: { model.removeQuicklink(at: link.address) })
    }

    /// A row of a list whose entries are changed on a form: its name over its
    /// `details`, and under them why it does not work, if it does not.
    private func listRow(
        symbol: String, name: String, details: [String], problems: [String?],
        truncation: Text.TruncationMode = .middle,
        edit: @escaping () -> Void, remove: @escaping () -> Void
    ) -> some View {
        HStack(spacing: 8) {
            Image(systemName: symbol)
                .foregroundStyle(.secondary)
                .frame(width: Self.listSymbolWidth)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(name)
                    .lineLimit(1)
                Text(details.filter { !$0.isEmpty }.joined(separator: " · "))
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(truncation)
                ForEach(problems.compactMap { $0 }, id: \.self) { caution($0) }
            }
            Spacer(minLength: 8)
            iconButton("pencil", "Edit \(name)", action: edit)
            iconButton("minus.circle", "Remove \(name)", action: remove)
        }
    }

    /// Something to know that stops nothing, beside a warning.
    private func caution(_ text: String) -> some View {
        Label {
            Text(text)
        } icon: {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.yellow)
        }
        .font(.callout)
        .fixedSize(horizontal: false, vertical: true)
    }

    /// The Quicklink being added or changed, as it is typed.
    @ViewBuilder private var quicklinkForm: some View {
        KeyField(title: "Name", prompt: "Wikipedia", text: typed(\Quicklink.name), startsFocused: true)
            .onSubmit { model.saveQuicklink() }
        KeyField(title: "Keyword", prompt: "w", text: typed(\Quicklink.keyword))
            .onSubmit { model.saveQuicklink() }
        KeyField(
            title: "Address", prompt: "https://en.wikipedia.org/w/index.php?search={query}",
            text: typed(\Quicklink.address)
        )
        .onSubmit { model.saveQuicklink() }
        Text("In the address, {query} stands for the words you type after the keyword.")
            .font(.callout)
            .foregroundStyle(.secondary)
        formHotKey(SettingKey.quicklinks)
        notice(SettingKey.quicklinks)
        formButtons(cancel: model.cancelQuicklink, save: model.saveQuicklink)
    }

    /// One part of the Quicklink being added or changed.
    private func typed(_ part: WritableKeyPath<Quicklink, String>) -> Binding<String> {
        Binding(
            get: { model.quicklinkEdit?.link[keyPath: part] ?? "" },
            set: { model.quicklinkEdit?.link[keyPath: part] = $0 })
    }

    private var settingsFile: some View {
        Section {
            LabeledContent {
                KeyButton("Open settings.toml", action: openFile)
            } label: {
                Text("Every setting is kept in a file you can also edit.")
                Text(Self.shortPath(model.settings.path))
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
            }
        }
    }

    // MARK: Banners

    private var damagedBanner: some View {
        banner {
            Text("settings.toml is not valid TOML")
                .font(.headline)
            Text(
                model.settings.problems.first?.message
                    ?? "Every setting has its default until it is fixed or reset."
            )
            .font(.callout)
            Text(
                "Nothing can be changed here until the file is fixed in a text editor, or reset."
            )
            .font(.callout)
            .foregroundStyle(.secondary)
            HStack {
                KeyButton("Open settings.toml", action: openFile)
                KeyButton("Reset to Defaults…") { confirmingReset = true }
            }
        }
    }

    private var problemsBanner: some View {
        banner {
            Text(
                model.settings.problems.count == 1
                    ? "One line in settings.toml could not be used"
                    : "\(model.settings.problems.count) lines in settings.toml could not be used"
            )
            .font(.headline)
            ForEach(Array(model.settings.problems.enumerated()), id: \.offset) { _, problem in
                Text(Self.describe(problem))
                    .font(.callout)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Text("Those settings have their defaults; everything else applies.")
                .font(.callout)
                .foregroundStyle(.secondary)
            KeyButton("Open settings.toml", action: openFile)
        }
    }

    // MARK: Parts

    /// A problem as the banner lists it: where it is and what is wrong.
    static func describe(_ problem: SettingsProblem) -> String {
        var place: [String] = []
        if let line = problem.line { place.append("Line \(line)") }
        if !problem.key.isEmpty { place.append(problem.key) }
        return place.isEmpty
            ? problem.message : "\(place.joined(separator: ", ")): \(problem.message)"
    }

    /// The core's reason written as a sentence: "needs a modifier key" is
    /// shown as "Needs a modifier key."
    static func sentence(_ reason: String) -> String {
        guard let first = reason.first else { return reason }
        let text = first.uppercased() + reason.dropFirst()
        return text.hasSuffix(".") ? text : text + "."
    }

    /// `path` with the home folder written as `~`.
    static func shortPath(_ path: String) -> String {
        (path as NSString).abbreviatingWithTildeInPath
    }

    /// Why the core refused the last change to the setting `key`, if it did.
    @ViewBuilder private func notice(_ key: String) -> some View {
        if let notice = model.notice, notice.key == key {
            Label(Self.sentence(notice.text), systemImage: "exclamationmark.triangle.fill")
                .font(.callout)
                .foregroundStyle(.red)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func folderList(
        _ title: String, _ folders: [String], key: String, empty: String
    ) -> some View {
        Section(title) {
            if folders.isEmpty {
                Text(empty)
                    .foregroundStyle(.secondary)
            }
            ForEach(Array(folders.enumerated()), id: \.offset) { index, folder in
                HStack(spacing: 8) {
                    Image(systemName: "folder")
                        .foregroundStyle(.secondary)
                        .accessibilityHidden(true)
                    Text(folder)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Spacer(minLength: 8)
                    iconButton("minus.circle", "Remove \(folder)") {
                        model.removeFolder(at: index, from: key)
                    }
                }
            }
            KeyButton("Add Folder…") {
                chooseFolder { model.addFolder($0, to: key) }
            }
            notice(key)
        }
    }

    /// A button in a row of a list, drawn as a symbol; `title` says what it does.
    private func iconButton(
        _ symbol: String, _ title: String, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
        }
        .buttonStyle(.borderless)
        .help(title)
        .accessibilityLabel(title)
        .tabStop(press: action)
    }

    /// What is wrong with the settings file, in a section of its own.
    private func banner<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        Section {
            HStack(alignment: .top, spacing: 12) {
                Image(systemName: "exclamationmark.triangle.fill")
                    .foregroundStyle(.yellow)
                    .font(.title2)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 6) {
                    content()
                }
                Spacer(minLength: 0)
            }
        }
    }
}

/// The button that shows a hotkey and records another: pressed, the next keys
/// pressed become it. Every other than the one that shows Ferrolight, which there
/// need not be, can also be removed.
struct HotKeyRecorder: View {
    @ObservedObject var model: SettingsModel
    /// The dotted key of the hotkey's setting, or of the list whose form it is on.
    let key: String
    /// What VoiceOver calls it.
    let name: String

    private var keys: String { model.hotKey(key) }
    private var isRecording: Bool { model.recordingHotKey == key }

    private var title: String {
        if isRecording { return "Type the new hotkey…" }
        return keys.isEmpty ? "Choose Keys…" : HotKeyCombination(keys)?.symbols ?? keys
    }

    var body: some View {
        HStack(spacing: 10) {
            if isRecording {
                Text("Esc cancels")
                    .font(.callout)
            }
            KeyButton(title) {
                if isRecording {
                    model.cancelRecordingHotKey()
                } else {
                    model.startRecordingHotKey(key)
                }
            }
            .accessibilityLabel(
                isRecording
                    ? "Recording the \(name.lowercased())"
                    : keys.isEmpty ? "\(name), none chosen" : "\(name) \(keys)")
            .accessibilityHint("Press, then press the new keys. Escape cancels.")
            if key != SettingKey.hotkey, !keys.isEmpty, !isRecording {
                KeyButton("Remove") { model.removeHotKey(key) }
                    .accessibilityLabel("Remove the \(name.lowercased())")
            }
        }
    }
}
