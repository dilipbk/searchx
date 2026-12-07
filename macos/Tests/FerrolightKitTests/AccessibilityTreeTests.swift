import AppKit
import XCTest

@testable import FerrolightKit

/// What VoiceOver is given for the search window: the accessibility tree of the
/// panel's contents, as an assistive app walks it.
@MainActor
final class AccessibilityTreeTests: XCTestCase {
    /// The tree under `element`, one element a line, indented by depth: its
    /// role, label, value and whether it is selected.
    static func describe(_ element: Any, depth: Int = 0, limit: Int = 12) -> [String] {
        guard depth <= limit, let node = element as? NSAccessibilityProtocol else { return [] }
        var parts = [node.accessibilityRole()?.rawValue ?? "?"]
        if let label = node.accessibilityLabel(), !label.isEmpty { parts.append("label=\"\(label)\"") }
        if let value = node.accessibilityValue() { parts.append("value=\"\(value)\"") }
        if node.isAccessibilitySelected() { parts.append("selected") }
        var lines = [String(repeating: "  ", count: depth) + parts.joined(separator: " ")]
        for child in node.accessibilityChildren() ?? [] {
            lines += describe(child, depth: depth + 1, limit: limit)
        }
        return lines
    }

    func testPrintsWhatVoiceOverIsGivenForTheResults() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Safari", "Safari Technology Preview", "System Settings"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.query = "saf"
        model.selectNext()
        panel.contentView?.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.2))
        panel.contentView?.layoutSubtreeIfNeeded()

        let tree = Self.describe(try XCTUnwrap(panel.contentView))
        print("accessibility tree for \"saf\", second row selected:\n" + tree.joined(separator: "\n"))
        XCTAssertFalse(tree.isEmpty)
    }
}
