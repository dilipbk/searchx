import SwiftUI

/// One row of the search window, as plain data: what the core will hand over.
public struct ResultRow: Identifiable, Equatable, Sendable {
    public let id: Int
    public let name: String
    /// The Kind of the Item, already worded for display, such as "App".
    public let kind: String

    public init(id: Int, name: String, kind: String) {
        self.id = id
        self.name = name
        self.kind = kind
    }
}

/// The contents of the search window: the Query and the Results under it.
///
/// A visual placeholder for now. It shows exactly what it is given and decides
/// nothing itself (ADR 0004), so it can be rendered with fixed sample data.
public struct SearchView: View {
    public static let width: CGFloat = 640

    let query: String
    let rows: [ResultRow]
    let selectedID: ResultRow.ID?

    public init(query: String, rows: [ResultRow], selectedID: ResultRow.ID? = nil) {
        self.query = query
        self.rows = rows
        self.selectedID = selectedID
    }

    public var body: some View {
        VStack(spacing: 0) {
            queryField
            if !rows.isEmpty {
                Divider()
                VStack(spacing: 2) {
                    ForEach(rows) { row in
                        ResultRowView(row: row, isSelected: row.id == selectedID)
                    }
                }
                .padding(8)
            }
        }
        .frame(width: Self.width)
        .background(Color(nsColor: .windowBackgroundColor))
        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
    }

    private var queryField: some View {
        HStack(spacing: 10) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 20, weight: .regular))
                .foregroundStyle(.secondary)
            // Drawn as text for now; the editable field arrives with the real window.
            Text(query.isEmpty ? "Search" : query)
                .font(.system(size: 24))
                .foregroundStyle(query.isEmpty ? .tertiary : .primary)
                .lineLimit(1)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 16)
        .frame(height: 56)
    }
}

private struct ResultRowView: View {
    let row: ResultRow
    let isSelected: Bool

    var body: some View {
        HStack(spacing: 12) {
            Text(row.name)
                .font(.system(size: 15))
                .lineLimit(1)
            Spacer(minLength: 12)
            Text(row.kind)
                .font(.system(size: 12))
                .foregroundStyle(isSelected ? Color.white.opacity(0.85) : Color.secondary)
        }
        .foregroundStyle(isSelected ? Color.white : Color.primary)
        .padding(.horizontal, 12)
        .frame(height: 36)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(isSelected ? Color.accentColor : Color.clear)
        )
    }
}
