import SwiftUI

/// First-run setup's window: one question to a page, Back and Continue at the
/// bottom, and dots showing how far along it is.
public struct SetupView: View {
    @ObservedObject var model: SetupModel
    /// Closes the window, from the last page.
    let close: () -> Void

    static let size = CGSize(width: 560, height: 440)

    /// How often a page waiting on macOS looks again: Spotlight's shortcut,
    /// and folders the person may allow in System Settings.
    private let recheck = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    public init(model: SetupModel, close: @escaping () -> Void) {
        self.model = model
        self.close = close
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 14) {
                content
            }
            .padding(.horizontal, 36)
            .padding(.top, 32)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            Divider()
            footer
                .padding(.horizontal, 20)
                .padding(.vertical, 14)
        }
        .frame(width: Self.size.width, height: Self.size.height)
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
        case .hotkey: hotkey
        case .spotlight: spotlight
        case .files: files
        case .clipboard: clipboard
        case .startAtLogin: startAtLogin
        case .done: done
        }
    }

    // MARK: Pages

    private var hotkey: some View {
        Group {
            title("Choose the keys that open Ferrolight")
            paragraph(
                "Press them anywhere to search your apps, files and more. Press them again, or Esc, to hide it."
            )
            VStack(alignment: .leading, spacing: 10) {
                choice(
                    "⌥Space", detail: "Option-Space",
                    selected: model.hotKeyChoice == .optionSpace && !model.settings.isRecordingHotKey
                ) { model.chooseHotKey(.optionSpace) }
                choice(
                    "⌘Space", detail: "Command-Space, in place of Spotlight",
                    selected: model.hotKeyChoice == .commandSpace
                        && !model.settings.isRecordingHotKey
                ) { model.chooseHotKey(.commandSpace) }
                choice(
                    model.hotKeyChoice == .other && !model.settings.isRecordingHotKey
                        ? model.hotKeySymbols : "Other keys",
                    detail: model.settings.isRecordingHotKey
                        ? "Press the new keys. Esc cancels." : "Click, then press the keys you want",
                    selected: model.hotKeyChoice == .other || model.settings.isRecordingHotKey
                ) {
                    if model.settings.isRecordingHotKey {
                        model.settings.cancelRecordingHotKey()
                    } else {
                        model.startRecordingHotKey()
                    }
                }
            }
            .padding(.top, 4)
            if let problem = model.hotKeyProblem {
                warning(problem)
            } else if let notice = model.settings.notice, notice.key == SettingKey.hotkey {
                warning(SettingsView.sentence(notice.text))
            }
        }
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
            Button("Open Keyboard Settings") { model.openKeyboardSettings() }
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
                        Button("Open Privacy Settings") { model.openPrivacySettings() }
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
            VStack(alignment: .leading, spacing: 10) {
                choice(
                    "Keep clipboard history", detail: nil,
                    selected: model.settings.settings.keepsClipboardHistory == true
                ) { model.setKeepsClipboardHistory(true) }
                if model.settings.settings.keepsClipboardHistory == true {
                    HStack(spacing: 8) {
                        Text("Keep entries for")
                        Picker(
                            "Keep entries for",
                            selection: Binding(
                                get: { model.settings.settings.clipboardKeepDays },
                                set: { model.setClipboardKeepDays($0) })
                        ) {
                            ForEach(keepDaysChoices, id: \.self) { days in
                                Text(days == 1 ? "1 day" : "\(days) days").tag(days)
                            }
                        }
                        .labelsHidden()
                        .fixedSize()
                    }
                    .padding(.leading, 28)
                }
                choice(
                    "Don't keep a history", detail: nil,
                    selected: model.settings.settings.keepsClipboardHistory == false
                ) { model.setKeepsClipboardHistory(false) }
            }
            .padding(.top, 4)
            caption("Either way, you can change it later in Settings.")
        }
    }

    private var startAtLogin: some View {
        Group {
            title("Start Ferrolight when you log in?")
            paragraph(
                "Ferrolight lives in the menu bar, with no Dock icon, so its keys work as soon as it is running."
            )
            VStack(alignment: .leading, spacing: 10) {
                choice(
                    "Start at login", detail: nil, selected: model.settings.settings.startsAtLogin
                ) { model.setStartsAtLogin(true) }
                choice(
                    "Only when I open it", detail: nil,
                    selected: !model.settings.settings.startsAtLogin
                ) { model.setStartsAtLogin(false) }
            }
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
                "Everything you chose here can be changed in Settings, from the magnifying glass in the menu bar."
            )
        }
    }

    // MARK: Footer

    private var footer: some View {
        HStack(spacing: 12) {
            dots
            Spacer()
            if model.canGoBack {
                Button("Back") { model.goBack() }
            }
            primaryButton
                .keyboardShortcut(.defaultAction)
                .disabled(primaryDisabled)
        }
    }

    @ViewBuilder private var primaryButton: some View {
        switch model.page {
        case .files where !model.accessAsked && !model.folders.isEmpty:
            Button("Allow Access") { model.allowAccess() }
        case .spotlight where model.spotlightHoldsCommandSpace:
            Button("Skip for Now") { model.goForward() }
        case .done:
            Button("Done", action: close)
        default:
            Button("Continue") { model.goForward() }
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

    private var keepDaysChoices: [Int] {
        Array(Set([1, 7, 30, 90, 365, model.settings.settings.clipboardKeepDays])).sorted()
    }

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

    /// A choice drawn as a radio button with an optional line under it.
    private func choice(
        _ label: String, detail: String?, selected: Bool, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Image(systemName: selected ? "largecircle.fill.circle" : "circle")
                    .foregroundStyle(selected ? Color.accentColor : Color.secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text(label)
                        .font(.body.weight(selected ? .semibold : .regular))
                    if let detail {
                        Text(detail)
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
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
