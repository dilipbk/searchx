import SwiftUI

/// The window "Check for Updates…" opens: what the check is doing or found,
/// in a sentence or two, with what can be done next.
public struct UpdateCheckView: View {
    @ObservedObject var checker: UpdateChecker
    let openPage: (String) -> Void
    let close: () -> Void

    public init(
        checker: UpdateChecker, openPage: @escaping (String) -> Void,
        close: @escaping () -> Void
    ) {
        self.checker = checker
        self.openPage = openPage
        self.close = close
    }

    /// What is shown for one state of the check.
    struct Content: Equatable {
        enum Symbol: Equatable {
            case progress
            case upToDate
            case newer
            case noRelease
            case problem
        }

        enum Action: Equatable {
            case close
            case openPage(String)
            case tryAgain
        }

        var symbol: Symbol
        var title: String
        var detail: String
        /// The quieter button, which Escape presses, if there is one.
        var secondary: (title: String, action: Action)?
        /// The default button, which Return presses.
        var primary: (title: String, action: Action)

        static func == (left: Content, right: Content) -> Bool {
            left.symbol == right.symbol && left.title == right.title
                && left.detail == right.detail
                && left.secondary?.title == right.secondary?.title
                && left.secondary?.action == right.secondary?.action
                && left.primary.title == right.primary.title
                && left.primary.action == right.primary.action
        }

        init(
            _ symbol: Symbol, _ title: String, _ detail: String,
            secondary: (title: String, action: Action)? = nil,
            primary: (title: String, action: Action)
        ) {
            self.symbol = symbol
            self.title = title
            self.detail = detail
            self.secondary = secondary
            self.primary = primary
        }

        init(_ state: UpdateChecker.State, current: String) {
            switch state {
            case .idle, .checking:
                self.init(
                    .progress, "Checking for updates…",
                    "Asking GitHub for the newest release of Ferrolight. Nothing about you is sent.",
                    primary: ("Cancel", .close))
            case .finished(.upToDate(let latest)):
                let detail: String
                if let latest, latest != current {
                    detail = "You have version \(current). The newest release is \(latest)."
                } else {
                    detail = "You have version \(current), and no newer version has been released."
                }
                self.init(.upToDate, "Ferrolight is up to date", detail, primary: ("OK", .close))
            case .finished(.newer(let version, let page)):
                self.init(
                    .newer, "Ferrolight \(version) is available",
                    "You have version \(current). Download the new version from its release page; Ferrolight doesn't download or install updates itself.",
                    secondary: ("Later", .close), primary: ("Open Release Page", .openPage(page)))
            case .finished(.noReleaseYet):
                self.init(
                    .noRelease, "No release yet",
                    "Ferrolight hasn't published a release on GitHub yet, so there's nothing newer than the version you have (\(current)).",
                    primary: ("OK", .close))
            case .finished(.couldNotCheck(_, let reason)):
                self.init(
                    .problem, "Couldn't check for updates", reason,
                    secondary: ("Close", .close), primary: ("Try Again", .tryAgain))
            }
        }
    }

    public var body: some View {
        let content = Content(checker.state, current: checker.currentVersion)
        VStack(alignment: .leading, spacing: 18) {
            HStack(alignment: .top, spacing: 16) {
                symbol(content.symbol)
                    .frame(width: 40, height: 40)
                VStack(alignment: .leading, spacing: 6) {
                    Text(content.title)
                        .font(.headline)
                    Text(content.detail)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                }
            }
            HStack(spacing: 10) {
                Spacer()
                if let secondary = content.secondary {
                    Button(secondary.title) { perform(secondary.action) }
                        .keyboardShortcut(.cancelAction)
                }
                Button(content.primary.title) { perform(content.primary.action) }
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .frame(width: 440, alignment: .topLeading)
        .onExitCommand(perform: close)
    }

    @ViewBuilder
    private func symbol(_ symbol: Content.Symbol) -> some View {
        switch symbol {
        case .progress:
            ProgressView()
                .controlSize(.regular)
        case .upToDate:
            image("checkmark.circle.fill", .green)
        case .newer:
            image("arrow.down.circle.fill", .accentColor)
        case .noRelease:
            image("shippingbox", .secondary)
        case .problem:
            image("exclamationmark.triangle.fill", .orange)
        }
    }

    private func image(_ name: String, _ color: Color) -> some View {
        Image(systemName: name)
            .resizable()
            .scaledToFit()
            .foregroundStyle(color)
            .accessibilityHidden(true)
    }

    private func perform(_ action: Content.Action) {
        switch action {
        case .close:
            close()
        case .openPage(let page):
            openPage(page)
            close()
        case .tryAgain:
            checker.check()
        }
    }
}
