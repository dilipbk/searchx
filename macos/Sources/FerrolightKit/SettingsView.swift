import SwiftUI

/// The settings window: a view of settings.toml, every setting read from the
/// core and changed through it. What the core refuses is explained beside the
/// setting, and what it could not use in the file is listed at the top.
public struct SettingsView: View {
    @ObservedObject var model: SettingsModel
    /// Asks the person for a folder, then calls back with its path.
    let chooseFolder: (_ chosen: @escaping (String) -> Void) -> Void
    /// Opens settings.toml in a text editor.
    let openFile: () -> Void
    @State private var confirmingReset = false

    /// The search engines the core can use, by key, with the names people know.
    static let searchEngines: [(key: String, name: String)] = [
        ("google", "Google"), ("duckduckgo", "DuckDuckGo"), ("bing", "Bing"),
        ("brave", "Brave Search"), ("ecosia", "Ecosia"), ("kagi", "Kagi"),
    ]

    /// The choices of how many days clipboard entries are kept, with the one
    /// the file holds if it is another.
    var keepDaysChoices: [Int] {
        Array(Set([1, 7, 30, 90, 365, model.settings.clipboardKeepDays])).sorted()
    }

    static let labelWidth: CGFloat = 150

    public init(
        model: SettingsModel,
        chooseFolder: @escaping (_ chosen: @escaping (String) -> Void) -> Void,
        openFile: @escaping () -> Void
    ) {
        self.model = model
        self.chooseFolder = chooseFolder
        self.openFile = openFile
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if model.settings.isDamaged {
                damagedBanner
            } else if !model.settings.problems.isEmpty {
                problemsBanner
            }
            Group {
                general
                Divider()
                files
                Divider()
                clipboard
                Divider()
                web
                Divider()
                privacy
            }
            .disabled(model.settings.isDamaged)
            Divider()
            footer
        }
        .padding(24)
        .frame(width: 600, alignment: .topLeading)
        .alert("Reset every setting to its default?", isPresented: $confirmingReset) {
            Button("Reset", role: .destructive) { model.reset() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("The settings file as it is now is kept beside it as settings.toml.old.")
        }
    }

    // MARK: Sections

    private var general: some View {
        section("General") {
            row("Hotkey", key: SettingKey.hotkey) {
                HStack(spacing: 10) {
                    Button {
                        if model.isRecordingHotKey {
                            model.cancelRecordingHotKey()
                        } else {
                            model.startRecordingHotKey()
                        }
                    } label: {
                        Text(hotKeyTitle)
                            .frame(minWidth: 150)
                    }
                    .accessibilityLabel(
                        model.isRecordingHotKey
                            ? "Recording the hotkey" : "Hotkey \(model.settings.hotkey)")
                    .accessibilityHint("Click, then press the new keys. Escape cancels.")
                    if model.isRecordingHotKey {
                        Text("Press the new keys. Esc cancels.")
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            row("Appearance", key: SettingKey.theme) {
                Picker(
                    "Appearance",
                    selection: Binding(
                        get: { model.settings.theme }, set: { model.setTheme($0) })
                ) {
                    Text("System").tag(Theme.system)
                    Text("Light").tag(Theme.light)
                    Text("Dark").tag(Theme.dark)
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
            }
            row("Startup", key: SettingKey.startAtLogin) {
                toggle(
                    "Start Ferrolight when you log in", isOn: model.settings.startsAtLogin,
                    set: model.setStartsAtLogin)
            }
        }
    }

    private var files: some View {
        section("Files") {
            row("Indexed folders", key: SettingKey.indexedFolders) {
                folderList(
                    model.settings.indexedFolders, key: SettingKey.indexedFolders,
                    empty: "No folder is indexed, so no file is found.")
            }
            row("Left out", key: SettingKey.excludedFolders) {
                folderList(
                    model.settings.excludedFolders, key: SettingKey.excludedFolders,
                    empty: "Nothing inside the indexed folders is left out.")
            }
        }
    }

    private var clipboard: some View {
        section("Clipboard") {
            row("History", key: SettingKey.keepClipboardHistory) {
                VStack(alignment: .leading, spacing: 4) {
                    toggle(
                        "Keep a history of what you copy",
                        isOn: model.settings.keepsClipboardHistory == true,
                        set: model.setKeepsClipboardHistory)
                    caption(
                        "What you copy is kept encrypted on this Mac. Type /clipboard to find it.")
                }
            }
            row("Keep entries for", key: SettingKey.clipboardKeepDays) {
                Picker(
                    "Keep entries for",
                    selection: Binding(
                        get: { model.settings.clipboardKeepDays },
                        set: { model.setClipboardKeepDays($0) })
                ) {
                    ForEach(keepDaysChoices, id: \.self) { days in
                        Text(days == 1 ? "1 day" : "\(days) days").tag(days)
                    }
                }
                .labelsHidden()
                .fixedSize()
            }
        }
    }

    private var web: some View {
        section("Web search") {
            row("Search engine", key: SettingKey.searchEngine) {
                VStack(alignment: .leading, spacing: 4) {
                    Picker(
                        "Search engine",
                        selection: Binding(
                            get: { model.settings.searchEngine },
                            set: { model.setSearchEngine($0) })
                    ) {
                        ForEach(Self.searchEngines, id: \.key) { engine in
                            Text(engine.name).tag(engine.key)
                        }
                    }
                    .labelsHidden()
                    .fixedSize()
                    caption("Nothing is sent until you choose \"Search the web for\".")
                }
            }
        }
    }

    private var privacy: some View {
        section("Privacy") {
            row("Exchange rates", key: SettingKey.downloadExchangeRates) {
                VStack(alignment: .leading, spacing: 4) {
                    toggle(
                        "Download exchange rates once a day",
                        isOn: model.settings.downloadsExchangeRates,
                        set: model.setDownloadsExchangeRates)
                    caption(
                        "Public rates from central banks, for converting currencies. It is the only time Ferrolight connects to the internet, and nothing about you is sent."
                    )
                }
            }
        }
    }

    private var footer: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Every setting is kept in settings.toml, which you can also edit.")
                    .font(.callout)
                Text(Self.shortPath(model.settings.path))
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
            }
            Spacer()
            Button("Open settings.toml", action: openFile)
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
                Button("Open settings.toml", action: openFile)
                Button("Reset to Defaults…") { confirmingReset = true }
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
            Button("Open settings.toml", action: openFile)
        }
    }

    // MARK: Parts

    private var hotKeyTitle: String {
        if model.isRecordingHotKey { return "Type the new hotkey…" }
        return HotKeyCombination(model.settings.hotkey)?.symbols ?? model.settings.hotkey
    }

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

    private func section<Content: View>(
        _ title: String, @ViewBuilder content: () -> Content
    ) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title)
                .font(.headline)
                .accessibilityAddTraits(.isHeader)
            content()
        }
    }

    /// A setting's row: its name, its control, and why the core refused the
    /// last change to it, if it did.
    private func row<Control: View>(
        _ label: String, key: String, @ViewBuilder control: () -> Control
    ) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(label)
                .frame(width: Self.labelWidth, alignment: .trailing)
            VStack(alignment: .leading, spacing: 6) {
                control()
                if let notice = model.notice, notice.key == key {
                    Label(Self.sentence(notice.text), systemImage: "exclamationmark.triangle.fill")
                        .font(.callout)
                        .foregroundStyle(.red)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: 0)
        }
    }

    private func toggle(
        _ label: String, isOn: Bool, set: @escaping (Bool) -> Void
    ) -> some View {
        Toggle(label, isOn: Binding(get: { isOn }, set: set))
            .toggleStyle(.checkbox)
    }

    private func caption(_ text: String) -> some View {
        Text(text)
            .font(.caption)
            .foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func folderList(_ folders: [String], key: String, empty: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            if folders.isEmpty {
                caption(empty)
            }
            ForEach(Array(folders.enumerated()), id: \.offset) { index, folder in
                HStack(spacing: 8) {
                    Image(systemName: "folder")
                        .foregroundStyle(.secondary)
                    Text(folder)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Spacer(minLength: 8)
                    Button {
                        model.removeFolder(at: index, from: key)
                    } label: {
                        Image(systemName: "minus.circle")
                    }
                    .buttonStyle(.borderless)
                    .help("Remove \(folder)")
                    .accessibilityLabel("Remove \(folder)")
                }
                .frame(maxWidth: 320, alignment: .leading)
            }
            Button("Add Folder…") {
                chooseFolder { model.addFolder($0, to: key) }
            }
        }
    }

    private func banner<Content: View>(@ViewBuilder content: () -> Content) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.yellow)
                .font(.title2)
            VStack(alignment: .leading, spacing: 6) {
                content()
            }
            Spacer(minLength: 0)
        }
        .padding(14)
        .background(
            RoundedRectangle(cornerRadius: 10)
                .fill(Color.yellow.opacity(0.12))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 10)
                .strokeBorder(Color.yellow.opacity(0.5))
        )
    }
}
