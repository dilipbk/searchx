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
            form.onChange(of: quicklinkFormShown, initial: true) { _, shown in
                guard shown != nil else { return }
                // Down to its buttons, once it is laid out: the list can be longer than the window.
                Task { scroll.scrollTo(Self.quicklinkButtonsID) }
            }
        }
    }

    /// Which Quicklink the form is of, and why it was refused; nil while there is no form.
    private var quicklinkFormShown: [String?]? {
        model.quicklinkEdit.map { [$0.savedAddress, model.notice?.text] }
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
            Text("The settings file as it is now is kept beside it as settings.toml.old.")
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
        HStack(spacing: 8) {
            Image(systemName: "globe")
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(link.name)
                    .lineLimit(1)
                Text([link.keyword, link.address].filter { !$0.isEmpty }.joined(separator: " · "))
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Spacer(minLength: 8)
            iconButton("pencil", "Edit \(link.name)") { model.editQuicklink(at: link.address) }
            iconButton("minus.circle", "Remove \(link.name)") {
                model.removeQuicklink(at: link.address)
            }
        }
    }

    /// The Quicklink being added or changed, as it is typed.
    @ViewBuilder private var quicklinkForm: some View {
        KeyField(title: "Name", prompt: "Wikipedia", text: typed(\.name), startsFocused: true)
            .onSubmit { model.saveQuicklink() }
        KeyField(title: "Keyword", prompt: "w", text: typed(\.keyword))
            .onSubmit { model.saveQuicklink() }
        KeyField(
            title: "Address", prompt: "https://en.wikipedia.org/w/index.php?search={query}",
            text: typed(\.address)
        )
        .onSubmit { model.saveQuicklink() }
        Text("In the address, {query} stands for the words you type after the keyword.")
            .font(.callout)
            .foregroundStyle(.secondary)
        notice(SettingKey.quicklinks)
        HStack {
            Spacer()
            KeyButton("Cancel") { model.cancelQuicklink() }
                .keyboardShortcut(.cancelAction)
            KeyButton("Save") { model.saveQuicklink() }
                .keyboardShortcut(.defaultAction)
        }
        .id(Self.quicklinkButtonsID)
    }

    private static let quicklinkButtonsID = "quicklink buttons"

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
/// pressed become it. The clipboard history's, which there need not be, can
/// also be removed.
struct HotKeyRecorder: View {
    @ObservedObject var model: SettingsModel
    /// The dotted key of the hotkey's setting.
    let key: String
    /// What VoiceOver calls it.
    let name: String

    private var keys: String {
        key == SettingKey.clipboardHotkey ? model.settings.clipboardHotkey : model.settings.hotkey
    }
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
            if key == SettingKey.clipboardHotkey, !keys.isEmpty, !isRecording {
                KeyButton("Remove") { model.setClipboardHotKey("") }
                    .accessibilityLabel("Remove the \(name.lowercased())")
            }
        }
    }
}
