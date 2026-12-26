import AppKit
import SwiftUI

/// A text in the Preview, scrolled in place with the wheel, the trackpad or
/// Option-Down and Option-Up (ADR 0016).
struct LongTextView: NSViewRepresentable {
    let text: LongText
    let loader: PreviewLoader

    func makeNSView(context: Context) -> LongTextScroller {
        let scroller = LongTextScroller()
        // Told after SwiftUI's update, which may not change what it draws.
        scroller.onChange = { [weak loader, weak scroller] in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard let loader, let scroller, loader.scroller === scroller else { return }
                    if loader.hasMoreToRead != scroller.hasMoreBelow {
                        loader.hasMoreToRead = scroller.hasMoreBelow
                    }
                }
            }
        }
        return scroller
    }

    func updateNSView(_ scroller: LongTextScroller, context: Context) {
        loader.scroller = scroller
        scroller.show(text)
    }
}

/// Shows a text a piece at a time, adding the next as the end comes near, so
/// that a megabyte costs no more to show than a page. It never takes the
/// keyboard from the search field, and its text cannot be selected.
final class LongTextScroller: NSScrollView {
    private final class Words: NSTextView {
        override var acceptsFirstResponder: Bool { false }
    }

    /// Called when it is scrolled or its text grows.
    var onChange: () -> Void = {}
    private let storage = NSTextStorage()
    private let words: Words
    private var shown: LongText?
    /// Where the piece after those laid out starts.
    private var next = "".startIndex
    /// Whether the person has scrolled it. Until then it stays at its start,
    /// wherever AppKit scrolls to as the text and its room take their size.
    private var isScrolled = false

    init() {
        // Laid out by an NSLayoutManager, which knows a piece's height as soon
        // as it is added; the newer kind only estimates it.
        let layout = NSLayoutManager()
        let container = NSTextContainer(size: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude))
        storage.addLayoutManager(layout)
        layout.addTextContainer(container)
        words = Words(frame: .zero, textContainer: container)
        super.init(frame: .zero)
        drawsBackground = false
        hasVerticalScroller = true
        scrollerStyle = .overlay
        verticalScrollElasticity = .allowed
        words.isEditable = false
        words.isSelectable = false
        words.drawsBackground = false
        words.textContainerInset = .zero
        words.textContainer?.lineFragmentPadding = 0
        words.textContainer?.widthTracksTextView = true
        words.isVerticallyResizable = true
        words.isHorizontallyResizable = false
        words.autoresizingMask = .width
        words.minSize = .zero
        words.maxSize = NSSize(
            width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        words.setAccessibilityElement(false)
        documentView = words
        // Empty and in no view yet, it has already grown by a line, upwards.
        words.setFrameOrigin(.zero)
        words.postsFrameChangedNotifications = true
        contentView.postsFrameChangedNotifications = true
        contentView.postsBoundsChangedNotifications = true
        for (name, view) in [
            (NSView.boundsDidChangeNotification, contentView as NSView),
            (NSView.frameDidChangeNotification, contentView),
            (NSView.frameDidChangeNotification, words),
        ] {
            NotificationCenter.default.addObserver(
                self, selector: #selector(moved), name: name, object: view)
        }
        // Dragging the scroller sends no wheel event.
        NotificationCenter.default.addObserver(
            self, selector: #selector(scrollStarted),
            name: NSScrollView.willStartLiveScrollNotification, object: self)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a nib") }

    /// Shows `text` from its start, unless it is shown already.
    func show(_ text: LongText) {
        guard shown !== text else { return }
        shown = text
        isScrolled = false
        next = text.text.startIndex
        storage.setAttributedString(NSAttributedString())
        addPiece()
        words.sizeToFit()
        contentView.scroll(to: .zero)
        reflectScrolledClipView(contentView)
        moved()
    }

    /// Whether there is more below what is seen.
    var hasMoreBelow: Bool {
        guard let shown, bounds.height > 0 else { return false }
        return next < shown.text.endIndex
            || words.frame.height - contentView.bounds.maxY > 1
    }

    /// Scrolls by what is seen less one line, down or up; false if all of the
    /// text is seen.
    func scrollPage(down: Bool) -> Bool {
        let seen = contentView.bounds
        guard hasMoreBelow || seen.minY > 0 else { return false }
        isScrolled = true
        let line = Tokens.Font.secondary * 2
        let step = max(seen.height - line, line)
        if down { fill(to: seen.maxY + step) }
        let lowest = max(words.frame.height - seen.height, 0)
        let top = min(max(seen.minY + (down ? step : -step), 0), lowest)
        contentView.scroll(to: NSPoint(x: 0, y: top))
        reflectScrolledClipView(contentView)
        flashScrollers()
        return true
    }

    override func scrollWheel(with event: NSEvent) {
        isScrolled = true
        super.scrollWheel(with: event)
    }

    @objc private func scrollStarted() { isScrolled = true }

    @objc private func moved() {
        if !isScrolled, contentView.bounds.minY != 0 {
            contentView.scroll(to: .zero)
            reflectScrolledClipView(contentView)
        }
        // A screenful more than is seen is always laid out.
        fill(to: contentView.bounds.maxY + contentView.bounds.height)
        onChange()
    }

    private var isFilling = false

    /// Adds pieces until the text reaches down to `bottom` or ends.
    private func fill(to bottom: CGFloat) {
        guard let shown, !isFilling, bounds.width > 0 else { return }
        isFilling = true
        defer { isFilling = false }
        while words.frame.height < bottom, next < shown.text.endIndex {
            addPiece()
            words.sizeToFit()
        }
    }

    private func addPiece() {
        guard let shown else { return }
        let (piece, following) = LongText.piece(of: shown.text, from: next)
        next = following
        let size = Tokens.Font.secondary
        let lead = storage.length == 0 ? "" : "\n"
        let words = NSMutableAttributedString(
            string: lead + piece,
            attributes: [
                .font: shown.isFixedWidth
                    ? NSFont.monospacedSystemFont(ofSize: size, weight: .regular)
                    : NSFont.systemFont(ofSize: size),
                .foregroundColor: Legibility.primaryText,
            ])
        if !shown.code.isEmpty {
            let place = NSRange(piece.startIndex..<piece.endIndex, in: shown.text)
            for part in LongText.parts(of: shown.code, in: place) {
                words.addAttribute(
                    .foregroundColor, value: Legibility.color(ofCode: part.kind),
                    range: NSRange(
                        location: part.range.location + lead.utf16.count, length: part.range.length))
            }
        }
        storage.append(words)
    }
}
