import AppKit
import SwiftUI

/// The contents of the search window: the Query field and the ranked Results
/// under it. It shows the model's Results in the order the core gave them and
/// decides nothing itself (ADR 0004).
public struct SearchView: View {
    public static let width: CGFloat = 680
    static let fieldHeight: CGFloat = 56
    static let rowHeight: CGFloat = 44
    static let visibleRows = 8
    static let listPadding: CGFloat = 6
    static let separatorHeight: CGFloat = 1
    static let cornerRadius: CGFloat = 14

    @ObservedObject var model: SearchModel
    let icons: IconProvider
    /// The home folder, written as `~` in the folder shown under a file or folder.
    let home: String

    /// A view of `model`, with icons from `icons`, writing paths inside `home` from `~`.
    public init(model: SearchModel, icons: IconProvider, home: String = NSHomeDirectory()) {
        self.model = model
        self.icons = icons
        self.home = home
    }

    /// The line under a Result's name: for a file or folder, the folder it is in,
    /// with the home folder written as `~` (as in `~/Documents/Taxes`); for an
    /// answer, its note, such as the date of the exchange rates; nil for an app.
    static func subtitle(for result: SearchResult, home: String) -> String? {
        switch result.kind {
        case .app: return nil
        case .answer: return result.note
        case .file, .folder: break
        }
        let parent = (result.locator as NSString).deletingLastPathComponent
        let home = home.hasSuffix("/") && home.count > 1 ? String(home.dropLast()) : home
        if parent == home { return "~" }
        if parent.hasPrefix(home + "/") {
            return "~" + String(parent.dropFirst(home.count))
        }
        return parent
    }

    /// The height of the window for `resultCount` Results, and whether it shows
    /// the "No matches" line instead.
    static func height(resultCount: Int, showsNoMatches: Bool) -> CGFloat {
        if resultCount > 0 {
            return fieldHeight + separatorHeight + listHeight(resultCount: resultCount)
        }
        if showsNoMatches {
            return fieldHeight + separatorHeight + rowHeight
        }
        return fieldHeight
    }

    static func listHeight(resultCount: Int) -> CGFloat {
        CGFloat(min(resultCount, visibleRows)) * rowHeight + 2 * listPadding
    }

    /// Whether the window says that a typed Query found nothing.
    static func showsNoMatches(_ model: SearchModel) -> Bool {
        model.results.isEmpty && !model.query.trimmingCharacters(in: .whitespaces).isEmpty
    }

    public var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 20, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 24)
                QueryField(model: model)
            }
            .padding(.horizontal, 18)
            .frame(height: Self.fieldHeight)

            if !model.results.isEmpty {
                separator
                resultList
            } else if Self.showsNoMatches(model) {
                separator
                Text("No matches")
                    .font(.system(size: 14))
                    .foregroundStyle(.secondary)
                    .padding(.leading, 18 + 24 + 12)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .frame(height: Self.rowHeight)
            }
        }
        .frame(
            width: Self.width,
            height: Self.height(
                resultCount: model.results.count, showsNoMatches: Self.showsNoMatches(model)),
            alignment: .top
        )
        .background(Color(nsColor: .windowBackgroundColor))
        .clipShape(RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous)
                .strokeBorder(Color(nsColor: .separatorColor), lineWidth: 1)
        )
    }

    private var separator: some View {
        Rectangle()
            .fill(Color(nsColor: .separatorColor))
            .frame(height: Self.separatorHeight)
    }

    private var resultList: some View {
        ScrollViewReader { proxy in
            ScrollView(.vertical) {
                LazyVStack(spacing: 0) {
                    ForEach(Array(model.results.enumerated()), id: \.offset) { index, result in
                        ResultRowView(
                            result: result,
                            subtitle: Self.subtitle(for: result, home: home),
                            icons: icons,
                            isSelected: index == model.selectedIndex
                        )
                        .id(index)
                    }
                }
                .padding(.horizontal, 8)
                .padding(.vertical, Self.listPadding)
            }
            // Hidden even with more rows than fit: a scroller would take a gutter
            // from every row when a mouse is attached; the arrows scroll the list.
            .scrollIndicators(.never)
            .frame(height: Self.listHeight(resultCount: model.results.count))
            .onChange(of: model.selectedIndex) { _, selected in
                if let selected { proxy.scrollTo(selected) }
            }
        }
    }
}

private struct ResultRowView: View {
    /// The symbol beside an answer, as on a calculator's key.
    static let answerSymbol = "equal.circle.fill"

    let result: SearchResult
    let subtitle: String?
    let icons: IconProvider
    let isSelected: Bool

    private var isAnswer: Bool { result.kind == .answer }

    var body: some View {
        HStack(spacing: 12) {
            icon
                .frame(width: 28, height: 28)
            VStack(alignment: .leading, spacing: 1) {
                title
                    .lineLimit(1)
                    // A file's name keeps its end, where its extension is, as in
                    // Finder; a long answer keeps both its ends.
                    .truncationMode(result.kind == .app ? .tail : .middle)
                if let subtitle {
                    Text(subtitle)
                        .font(.system(size: 11.5))
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .foregroundStyle(isSelected ? Color.white.opacity(0.85) : Color.secondary)
                }
            }
            Spacer(minLength: 12)
            Text(result.kind.label)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(isSelected ? Color.white.opacity(0.9) : Color.secondary)
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(
                    Capsule().fill(isSelected ? Color.white.opacity(0.2) : Color.primary.opacity(0.09))
                )
                .layoutPriority(1)
        }
        .padding(.horizontal, 10)
        .frame(height: SearchView.rowHeight)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(isSelected ? Color.accentColor : Color.clear)
        )
        .contentShape(Rectangle())
    }

    /// The row's first line. A live answer is what the person came for: large
    /// and bold. A recalled calculation is one of a list, at the size of any
    /// other row: its lead (the Query and an equals sign) quiet, its answer bold.
    private var title: Text {
        let strong = isSelected ? Color.white : Color.primary
        if let lead = result.lead {
            let quiet = isSelected ? Color.white.opacity(0.85) : Color.secondary
            return Text(lead + " ").font(.system(size: 15)).foregroundStyle(quiet)
                + Text(result.name).font(.system(size: 15, weight: .bold)).foregroundStyle(strong)
        }
        return Text(result.name)
            .font(
                isAnswer
                    ? Font.system(size: 20, weight: .bold).monospacedDigit()
                    : Font.system(size: 15)
            )
            .foregroundStyle(strong)
    }

    @ViewBuilder private var icon: some View {
        if isAnswer {
            Image(systemName: Self.answerSymbol)
                .resizable()
                .scaledToFit()
                .padding(1)
                .foregroundStyle(isSelected ? Color.white : Color.accentColor)
        } else {
            // Asked for here, as the row is drawn, so only rows on screen fetch icons.
            Image(nsImage: icons.icon(for: result))
                .resizable()
                .interpolation(.high)
        }
    }
}

/// The editable Query field: an AppKit text field, so it takes the keyboard the
/// way every Mac text field does, with the arrow keys, Return and Esc passed to
/// the model.
struct QueryField: NSViewRepresentable {
    @ObservedObject var model: SearchModel

    func makeCoordinator() -> Coordinator {
        Coordinator(model: model)
    }

    func makeNSView(context: Context) -> QueryTextField {
        let field = QueryTextField()
        field.isBordered = false
        field.isBezeled = false
        field.drawsBackground = false
        field.focusRingType = .none
        field.font = .systemFont(ofSize: 24, weight: .regular)
        field.textColor = .labelColor
        // A plain placeholderString draws almost as dark as typed text offscreen and
        // on some systems; a fainter colour keeps it from reading as a Query.
        field.placeholderAttributedString = NSAttributedString(
            string: "Search apps and files",
            attributes: [
                .foregroundColor: NSColor.tertiaryLabelColor,
                .font: NSFont.systemFont(ofSize: 24, weight: .regular),
            ])
        field.usesSingleLineMode = true
        field.lineBreakMode = .byTruncatingTail
        field.cell?.wraps = false
        field.cell?.isScrollable = true
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.stringValue = model.query
        field.delegate = context.coordinator
        return field
    }

    func updateNSView(_ field: QueryTextField, context: Context) {
        context.coordinator.model = model
        if field.stringValue != model.query {
            field.stringValue = model.query
        }
    }

    @MainActor
    final class Coordinator: NSObject, NSTextFieldDelegate {
        var model: SearchModel

        init(model: SearchModel) {
            self.model = model
        }

        func controlTextDidChange(_ notification: Notification) {
            guard let field = notification.object as? NSTextField else { return }
            model.query = field.stringValue
        }

        func control(
            _ control: NSControl, textView: NSTextView, doCommandBy selector: Selector
        ) -> Bool {
            switch selector {
            case #selector(NSResponder.moveUp(_:)):
                model.selectPrevious()
            case #selector(NSResponder.moveDown(_:)):
                model.selectNext()
            case #selector(NSResponder.insertNewline(_:)):
                model.openSelection()
            case #selector(NSResponder.cancelOperation(_:)):
                model.cancel()
            default:
                return false
            }
            return true
        }
    }
}

/// The text field the Query is typed into; the panel finds it by its class to
/// focus it.
public final class QueryTextField: NSTextField {}
