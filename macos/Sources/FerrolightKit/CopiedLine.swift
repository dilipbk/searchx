import AppKit
import SwiftUI

/// Says what was copied, "Copied 138", for about a second in the place the panel
/// just left (rulebook, E11): as the panel hides, nothing else on the screen says
/// that it worked. A line with something to do stays a few seconds. It never
/// takes the keyboard or a click from the app in front.
@MainActor
public final class CopiedLine {
    /// What is said once `text` was copied.
    static func words(for text: String) -> String { "Copied \(text)" }

    /// What is said when a clipboard entry could only be copied, as Ferrolight
    /// may not press Command-V.
    public static let pasteItYourself = "Copied. Press ⌘V to paste"
    /// Under it, how Return pastes at once.
    public static let howToAllowPasting =
        "To paste with Return, allow Ferrolight in System Settings, Privacy & Security, Accessibility"

    /// The window the line is drawn in.
    public let window: NSPanel

    /// Whether Reduce Motion is on; replaced by the tests.
    var reducesMotion: () -> Bool = {
        NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    }

    /// Makes the line fade, then hides it.
    private var leaving: Timer?

    public init() {
        window = NSPanel(
            contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered,
            defer: true)
        window.isFloatingPanel = true
        window.level = .floating
        window.hidesOnDeactivate = false
        window.isReleasedWhenClosed = false
        window.isOpaque = false
        window.backgroundColor = .clear
        window.hasShadow = false
        window.ignoresMouseEvents = true
        window.animationBehavior = .none
        window.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
    }

    /// Shows `words`, and `instruction` under them if there is something to do, at
    /// the middle and top of `panel`, the panel's frame; for `seconds`, or as long
    /// as reading them takes.
    public func show(
        _ words: String, instruction: String? = nil, in panel: NSRect, for seconds: TimeInterval? = nil
    ) {
        let text = CopiedLineText(words: words, instruction: instruction)
        let size = NSHostingController(rootView: text)
            .sizeThatFits(in: NSSize(width: SearchView.width, height: SearchView.fieldHeight))
        let width = size.width.rounded(.up)
        let hosting = NSHostingView(rootView: text)
        // The window sets its own size.
        hosting.sizingOptions = []
        window.contentView = SearchPanel.roundCut(holding: SearchPanel.glass(holding: hosting))
        window.setFrame(
            NSRect(
                x: (panel.midX - width / 2).rounded(), y: panel.maxY - SearchView.fieldHeight,
                width: width, height: SearchView.fieldHeight),
            display: true)
        leaving?.invalidate()
        // Through the animator, which stops a fade under way.
        setOpacity(1, over: 0)
        window.orderFrontRegardless()
        let motion = Tokens.Motion.Message.self
        after(seconds ?? (instruction == nil ? motion.shows : motion.reads)) { [weak self] in
            self?.fade()
        }
    }

    /// Hides the line now, as when the panel is shown again.
    public func hide() {
        leaving?.invalidate()
        window.orderOut(nil)
    }

    private func fade() {
        guard !reducesMotion() else { return hide() }
        setOpacity(0, over: Tokens.Motion.Message.fade)
        after(Tokens.Motion.Message.fade) { [weak self] in self?.hide() }
    }

    private func setOpacity(_ opacity: CGFloat, over seconds: TimeInterval) {
        NSAnimationContext.runAnimationGroup { context in
            context.duration = seconds
            window.animator().alphaValue = opacity
        }
    }

    private func after(_ seconds: TimeInterval, _ act: @escaping @MainActor () -> Void) {
        let timer = Timer(timeInterval: seconds, repeats: false) { _ in
            MainActor.assumeIsolated { act() }
        }
        RunLoop.main.add(timer, forMode: .common)
        leaving = timer
    }
}

/// The words of `CopiedLine`, as high as the search field, each line cut in its
/// middle when it is too long, so a path keeps both its ends.
public struct CopiedLineText: View {
    let words: String
    let instruction: String?

    public init(words: String, instruction: String? = nil) {
        self.words = words
        self.instruction = instruction
    }

    public var body: some View {
        VStack(spacing: Tokens.Panel.lineGap) {
            Text(words)
                .font(.system(size: Tokens.Font.body))
                .foregroundStyle(Legibility.primary)
            if let instruction {
                Text(instruction)
                    .font(.system(size: Tokens.Font.secondary))
                    .foregroundStyle(Legibility.secondary)
            }
        }
        .lineLimit(1)
        .truncationMode(.middle)
        .padding(.horizontal, Tokens.Panel.messagePadding)
        .frame(height: SearchView.fieldHeight)
    }
}
