import SwiftUI

/// First-run setup's window: a welcome, then one question to a page, with Back
/// and Continue floating at the bottom, and dots showing how far along it is.
public struct SetupView: View {
    @ObservedObject var model: SetupModel
    /// The app's icon, for the welcome page.
    let icon: NSImage
    /// Closes the window, from the last page.
    let close: () -> Void
    @FocusState private var isPrimaryFocused: Bool

    static let size = CGSize(width: 560, height: 460)

    /// How often a page waiting on macOS looks again: Spotlight's shortcut,
    /// and folders the person may allow in System Settings.
    private let recheck = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    public init(
        model: SetupModel, icon: NSImage = NSApplication.shared.applicationIconImage,
        close: @escaping () -> Void
    ) {
        self.model = model
        self.icon = icon
        self.close = close
    }

    public var body: some View {
        VStack(spacing: 0) {
            if model.page == .welcome {
                welcome
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                VStack(alignment: .leading, spacing: 14) {
                    content
                }
                .padding(.horizontal, 40)
                .padding(.top, 44)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
            footer
                .padding(20)
        }
        .frame(width: Self.size.width, height: Self.size.height)
        // The page runs under the title bar, which is clear.
        .ignoresSafeArea()
        .onAppear { isPrimaryFocused = true }
        .onChange(of: model.page) { _, page in
            // Back, which may have had the focus, is gone.
            if page == .welcome { isPrimaryFocused = true }
        }
        .onReceive(recheck) { _ in
            switch model.page {
            case .spotlight: model.checkSpotlight()
            case .files where model.anyDenied: model.recheckAccess()
            default: break
            }
        }
    }

    @ViewBuilder private var content: some View {
        switch model.page {
        case .welcome: EmptyView()
        case .hotkey: hotkey
        case .spotlight: spotlight
        case .files: files
        case .clipboard: clipboard
        case .startAtLogin: startAtLogin
        case .done: done
        }
    }

    // MARK: Pages

    private var welcome: some View {
        VStack(spacing: 18) {
            Image(nsImage: icon)
                .resizable()
                .frame(width: 112, height: 112)
                .padding(16)
                .glassEffect(.regular, in: .rect(cornerRadius: 36))
                .accessibilityHidden(true)
            Image(nsImage: Wordmark.image())
                .resizable()
                .scaledToFit()
                .frame(width: 260)
                .accessibilityLabel("Ferrolight")
                .accessibilityAddTraits(.isHeader)
            Text("Find apps, files and answers as you type, without leaving the keyboard.")
                .font(.title3)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: 360)
        }
        .padding(.top, 28)
    }

    private var hotkey: some View {
        Group {
            title("Choose the keys that open Ferrolight")
            paragraph(
                "Press them anywhere to search your apps, files and more. Press them again, or Esc, to hide it."
            )
            KeyPicker(
                title: "Hotkey", choices: [.optionSpace, .commandSpace, .other],
                selection: Binding(
                    get: { model.settings.isRecordingHotKey ? .other : model.hotKeyChoice },
                    set: { model.chooseHotKey($0) }),
                label: hotKeyLabel
            )
            .pickerStyle(.radioGroup)
            .labelsHidden()
            .padding(.top, 4)
            if model.hotKeyChoice == .other, !model.settings.isRecordingHotKey {
                KeyButton("Change Keys…") { model.startRecordingHotKey() }
            }
            if let problem = model.hotKeyProblem {
                warning(problem)
            } else if let notice = model.settings.notice, notice.key == SettingKey.hotkey {
                warning(SettingsView.sentence(notice.text))
            }
        }
    }

    /// An offered hotkey's keys, with a quieter line under them.
    private func hotKeyLabel(_ choice: SetupModel.HotKeyChoice) -> Text {
        let recording = model.settings.isRecordingHotKey
        switch choice {
        case .optionSpace:
            return label("⌥Space", "Option-Space")
        case .commandSpace:
            return label("⌘Space", "Command-Space, in place of Spotlight")
        case .other where recording:
            return label("Other keys", "Press the new keys. Esc cancels.")
        case .other where model.hotKeyChoice == .other:
            return label(model.hotKeySymbols, "The keys you chose")
        case .other:
            return label("Other keys", "Choose this, then press the keys you want")
        }
    }

    private func label(_ text: String, _ detail: String) -> Text {
        Text("\(Text(text))\n\(Text(detail).font(.callout).foregroundStyle(.secondary))")
    }

    private var spotlight: some View {
        Group {
            title("Take ⌘Space over from Spotlight")
            paragraph(
                "macOS does not let an app turn off Spotlight's shortcut, so it takes a moment in System Settings:"
            )
            VStack(alignment: .leading, spacing: 6) {
                step(1, "Click Open Keyboard Settings below.")
                step(2, "Click Keyboard Shortcuts…, then Spotlight in the list on the left.")
                step(3, "Turn off Show Spotlight search, then click Done.")
            }
            KeyButton("Open Keyboard Settings") { model.openKeyboardSettings() }
                .padding(.top, 2)
            if model.spotlightHoldsCommandSpace {
                status(
                    "circle.dotted", .secondary,
                    "Spotlight still uses ⌘Space. This page ticks itself once it is off.")
                caption(
                    "You can skip this and do it later; until then ⌘Space opens Spotlight. Spotlight stays in the menu bar either way."
                )
            } else {
                status(
                    "checkmark.circle.fill", .green,
                    "Spotlight's shortcut is off, so ⌘Space opens Ferrolight.")
            }
        }
    }

    private var files: some View {
        Group {
            title("Find your files by name")
            paragraph(
                "Ferrolight reads the names of your files and folders to find them as you type. It reads names only, keeps them on this Mac, and sends nothing anywhere."
            )
            if model.folders.isEmpty {
                paragraph("None of the folders Ferrolight indexes needs your permission.")
            } else {
                paragraph(
                    "macOS asks before an app can see \(Self.list(model.folders.map(\.name))). Click Allow Access, then OK in each question macOS shows."
                )
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(model.folders) { folder in
                        folderRow(folder)
                    }
                }
                .padding(.top, 4)
                if model.anyDenied {
                    HStack(spacing: 10) {
                        KeyButton("Open Privacy Settings") { model.openPrivacySettings() }
                        caption(
                            "Turn Ferrolight on under Files and Folders; this page ticks each folder as you do."
                        )
                    }
                }
            }
        }
    }

    private var clipboard: some View {
        Group {
            title("Keep a history of what you copy?")
            paragraph(
                "Ferrolight can keep what you copy, encrypted on this Mac, so typing /clipboard finds it again. Passwords that password managers mark as private are never kept."
            )
            KeyPicker(
                title: "Clipboard history", choices: [true, false] as [Bool?],
                selection: Binding(
                    get: { model.settings.settings.keepsClipboardHistory },
                    set: { if let keeps = $0 { model.setKeepsClipboardHistory(keeps) } }),
                label: { Text($0 == true ? "Keep clipboard history" : "Don't keep a history") }
            )
            .pickerStyle(.radioGroup)
            .labelsHidden()
            .padding(.top, 4)
            if model.settings.settings.keepsClipboardHistory == true {
                KeyPicker(
                    title: "Keep entries for", choices: model.settings.keepDaysChoices,
                    selection: Binding(
                        get: { model.settings.settings.clipboardKeepDays },
                        set: { model.setClipboardKeepDays($0) }),
                    label: { Text($0 == 1 ? "1 day" : "\($0) days") }
                )
                .fixedSize()
                .accessibilityLabel("Keep entries for")
                HStack(spacing: 10) {
                    Text("Keys that show it at once, if you want them")
                    HotKeyRecorder(
                        model: model.settings, key: SettingKey.clipboardHotkey,
                        name: "Clipboard hotkey")
                }
                if let problem = model.clipboardHotKeyProblem {
                    warning(problem)
                } else if let notice = model.settings.notice,
                    notice.key == SettingKey.clipboardHotkey
                {
                    warning(SettingsView.sentence(notice.text))
                }
            }
            caption("Either way, you can change it later in Settings.")
        }
    }

    private var startAtLogin: some View {
        Group {
            title("Start Ferrolight when you log in?")
            paragraph(
                "Ferrolight lives in the menu bar, with no Dock icon, so its keys work as soon as it is running."
            )
            KeyPicker(
                title: "Startup", choices: [true, false],
                selection: Binding(
                    get: { model.settings.settings.startsAtLogin },
                    set: { model.setStartsAtLogin($0) }),
                label: { Text($0 ? "Start at login" : "Only when I open it") }
            )
            .pickerStyle(.radioGroup)
            .labelsHidden()
            .padding(.top, 4)
        }
    }

    private var done: some View {
        VStack(alignment: .leading, spacing: 14) {
            Image(systemName: "checkmark.circle.fill")
                .font(.system(size: 40))
                .foregroundStyle(.green)
                .accessibilityHidden(true)
            title("Ferrolight is ready")
            Text(model.tryItText)
                .font(.title3)
            paragraph(
                "Everything you chose here can be changed in Settings, from the F in the menu bar."
            )
        }
    }

    // MARK: Footer

    private var footer: some View {
        HStack(spacing: 12) {
            dots
            Spacer()
            if model.canGoBack {
                FooterButton("Back") { model.goBack() }
            }
            FooterButton(primary.title, isPrimary: true, action: primary.action)
                .focused($isPrimaryFocused)
                .disabled(primaryDisabled)
        }
    }

    /// The default button, one view on every page so that it keeps the focus.
    private var primary: (title: String, action: () -> Void) {
        switch model.page {
        case .files where !model.accessAsked && !model.folders.isEmpty:
            return ("Allow Access", { model.allowAccess() })
        case .spotlight where model.spotlightHoldsCommandSpace:
            return ("Skip for Now", { model.goForward() })
        case .done:
            return ("Done", close)
        default:
            return ("Continue", { model.goForward() })
        }
    }

    private var primaryDisabled: Bool {
        if model.page == .files, !model.accessAsked { return false }
        return model.page != .done && !model.canContinue
    }

    /// One dot per page, the current one filled.
    private var dots: some View {
        HStack(spacing: 6) {
            ForEach(Array(model.pages.enumerated()), id: \.offset) { index, _ in
                Circle()
                    .fill(index == model.pageIndex ? Color.accentColor : Color.secondary.opacity(0.3))
                    .frame(width: 7, height: 7)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Step \(model.pageIndex + 1) of \(model.pages.count)")
    }

    // MARK: Parts

    /// "A, B and C".
    static func list(_ names: [String]) -> String {
        guard names.count > 1 else { return names.first ?? "" }
        return names.dropLast().joined(separator: ", ") + " and " + names.last!
    }

    private func title(_ text: String) -> some View {
        Text(text)
            .font(.title2.weight(.semibold))
            .accessibilityAddTraits(.isHeader)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func paragraph(_ text: String) -> some View {
        Text(text)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func caption(_ text: String) -> some View {
        Text(text)
            .font(.callout)
            .foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func step(_ number: Int, _ text: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text("\(number).")
                .monospacedDigit()
                .foregroundStyle(.secondary)
            Text(text)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private func status(_ symbol: String, _ colour: Color, _ text: String) -> some View {
        Label {
            Text(text).fixedSize(horizontal: false, vertical: true)
        } icon: {
            Image(systemName: symbol).foregroundStyle(colour)
        }
    }

    private func warning(_ text: String) -> some View {
        Label(text, systemImage: "exclamationmark.triangle.fill")
            .foregroundStyle(.red)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func folderRow(_ folder: SetupModel.ProtectedFolder) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "folder")
                .foregroundStyle(.secondary)
            Text(folder.name)
                .frame(width: 110, alignment: .leading)
            switch model.access(folder) {
            case .notAsked:
                Text("Not asked yet")
                    .foregroundStyle(.secondary)
            case .asking:
                ProgressView()
                    .controlSize(.small)
                Text("Waiting for your answer")
                    .foregroundStyle(.secondary)
            case .allowed:
                Label("Allowed", systemImage: "checkmark.circle.fill")
                    .foregroundStyle(.green)
            case .denied:
                Label("Not allowed", systemImage: "xmark.circle.fill")
                    .foregroundStyle(.red)
            }
        }
        .accessibilityElement(children: .combine)
    }
}
