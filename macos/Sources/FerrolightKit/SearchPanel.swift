import AppKit
import Combine
import SwiftUI

/// The borderless floating panel the search window lives in.
///
/// Created once at launch and kept hidden, so showing it is instant. It floats
/// over other windows on every Space, full-screen apps included, takes the
/// keyboard without activating Ferrolight, and hides on Esc or as soon as it
/// stops being the key window.
@MainActor
public final class SearchPanel: NSPanel {
    private let model: SearchModel
    private var resultChanges: AnyCancellable?

    /// Called each time the panel is shown, after it is ordered front.
    public var onShow: () -> Void = {}
    /// Called each time the panel is hidden.
    public var onHide: () -> Void = {}

    /// Creates a hidden panel showing `model`, with icons from `icons` and paths
    /// inside `home` written from `~`.
    public init(model: SearchModel, icons: IconProvider, home: String = NSHomeDirectory()) {
        self.model = model
        let hosting = NSHostingView(
            rootView: SearchView(model: model, icons: icons, home: home))
        // The panel sets its own size from the number of rows, keeping its top edge
        // where it is; the hosting view must not resize the window from below.
        hosting.sizingOptions = []
        super.init(
            contentRect: NSRect(
                origin: .zero,
                size: NSSize(
                    width: SearchView.width,
                    height: SearchView.height(resultCount: 0, showsNoMatches: false))),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: true
        )
        isFloatingPanel = true
        level = .floating
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        isMovableByWindowBackground = false
        animationBehavior = .none
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        contentView = hosting

        resultChanges = model.$results.sink { [weak self] results in
            guard let self else { return }
            // Published before the change lands; the Query is already set.
            let query = self.model.query
            let showsNoMatches =
                results.isEmpty && !query.trimmingCharacters(in: .whitespaces).isEmpty
            // An answer drawn in the field takes no row.
            let rows = SearchView.listedRows(results, query: query).count
            self.fitHeight(SearchView.height(resultCount: rows, showsNoMatches: showsNoMatches))
        }
    }

    // A borderless panel cannot become key unless it says so, and the search
    // window needs the keyboard.
    override public var canBecomeKey: Bool { true }

    /// Shows the panel on the screen the pointer is on, horizontally centred and
    /// in the upper third, with the Query field focused and any Query selected.
    public func show() {
        placeOnPointerScreen()
        makeKeyAndOrderFront(nil)
        focusQueryField()
        onShow()
    }

    public func hide() {
        let wasVisible = isVisible
        orderOut(nil)
        if wasVisible { onHide() }
    }

    /// Shows the panel if it is hidden, and hides it if it is showing.
    public func toggle() {
        if isVisible { hide() } else { show() }
    }

    // Esc when the field is not the first responder.
    override public func cancelOperation(_ sender: Any?) {
        model.cancel()
    }

    // Clicking another window or app hides the panel.
    override public func resignKey() {
        super.resignKey()
        hide()
    }

    private func fitHeight(_ height: CGFloat) {
        guard frame.height != height else { return }
        let top = frame.maxY
        setFrame(
            NSRect(x: frame.minX, y: top - height, width: SearchView.width, height: height),
            display: isVisible)
        invalidateShadow()
    }

    private func placeOnPointerScreen() {
        let pointer = NSEvent.mouseLocation
        guard
            let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) })
                ?? NSScreen.main ?? NSScreen.screens.first
        else { return }
        let visible = screen.visibleFrame
        let top = visible.maxY - (visible.height * 0.2).rounded()
        setFrameTopLeftPoint(NSPoint(x: (visible.midX - frame.width / 2).rounded(), y: top))
    }

    /// The Query field, once the panel's contents are laid out.
    var queryField: QueryTextField? {
        contentView.flatMap(Self.queryField(in:))
    }

    private func focusQueryField() {
        guard let field = queryField else { return }
        makeFirstResponder(field)
        field.currentEditor()?.selectAll(nil)
    }

    private static func queryField(in view: NSView) -> QueryTextField? {
        if let field = view as? QueryTextField { return field }
        for subview in view.subviews {
            if let field = queryField(in: subview) { return field }
        }
        return nil
    }
}
