import AppKit
import Carbon.HIToolbox
import SwiftUI

/// Whether the keyboard has moved the focus in Setup, Settings or the update
/// window, so that the focused control shows its ring (ADR 0010): only once
/// Tab or an arrow key is pressed. A click hides it again, and so does a
/// window becoming key, so each opens with no ring. `ControlsWindow` tells it
/// of each key and click.
@MainActor
final class KeyboardFocus: ObservableObject {
    static let shared = KeyboardFocus()

    @Published private(set) var isShown = false

    /// The keys that move the focus, and so show where it is.
    private static let moving: Set<Int> = [kVK_Tab, kVK_LeftArrow, kVK_RightArrow, kVK_UpArrow, kVK_DownArrow]

    /// Watches `event`, sent to one of the windows.
    func saw(_ event: NSEvent) {
        switch event.type {
        case .keyDown where Self.moving.contains(Int(event.keyCode)):
            show(true)
        case .leftMouseDown, .rightMouseDown, .otherMouseDown:
            show(false)
        default:
            break
        }
    }

    /// A window opened or came to the front: no ring until a key moves the focus.
    func windowBecameKey() {
        show(false)
    }

    private func show(_ shown: Bool) {
        if isShown != shown { isShown = shown }
    }
}

/// What makes every control of Setup, Settings and the update window usable
/// from the keyboard alone. macOS lets Tab reach only text fields unless
/// "Keyboard navigation" is on in System Settings, so each control is made a
/// stop of its own here: Space presses a button or switch, the arrow keys change a choice, and
/// the ring around it is Heat (ADR 0010), which macOS cannot draw. The ring shows only once
/// the keyboard has moved the focus (`KeyboardFocus`).
private struct TabStop<Outline: InsettableShape>: ViewModifier {
    let outline: Outline
    /// How far outside the control the ring is drawn.
    let gap: CGFloat
    /// What Space does; nil for a choice, which the arrow keys change.
    let press: (() -> Void)?
    /// Moves a choice on by 1 or back by 1; nil for a control with none.
    let step: ((Int) -> Void)?
    @FocusState private var isFocused: Bool
    @Environment(\.isEnabled) private var isEnabled

    func body(content: Content) -> some View {
        content
            // The control itself is a second stop when "Keyboard navigation" is on.
            .focusable(false)
            .focusable(isEnabled, interactions: .edit)
            .focused($isFocused)
            // Once however long it is held: the next press could be on the row
            // or page that took this one's place.
            .onKeyPress(.space, phases: [.down, .repeat]) { key in
                guard let press else { return .ignored }
                if key.phase == .down { press() }
                return .handled
            }
            .onKeyPress(keys: [.upArrow, .leftArrow, .downArrow, .rightArrow]) { key in
                guard let step else { return .ignored }
                step(key.key == .upArrow || key.key == .leftArrow ? -1 : 1)
                return .handled
            }
            .modifier(FocusRing(outline: outline, gap: gap, isFocused: isFocused))
    }
}

/// The ring in Heat around a control that has the keyboard, in place of the system's.
private struct FocusRing<Outline: InsettableShape>: ViewModifier {
    let outline: Outline
    /// How far outside the control the ring is drawn.
    let gap: CGFloat
    let isFocused: Bool
    @Environment(\.appearsActive) private var appearsActive
    @ObservedObject private var keyboard = KeyboardFocus.shared

    func body(content: Content) -> some View {
        content
            .focusEffectDisabled()
            .overlay {
                if isFocused, appearsActive, keyboard.isShown {
                    outline
                        .strokeBorder(Color(nsColor: Heat.color), lineWidth: 3)
                        .padding(-gap)
                        .accessibilityHidden(true)
                        .allowsHitTesting(false)
                }
            }
    }
}

extension View {
    /// Makes a control a stop for Tab, pressed with Space.
    func tabStop(press: @escaping () -> Void) -> some View {
        modifier(
            TabStop(
                outline: RoundedRectangle(cornerRadius: 8, style: .continuous), gap: 4,
                press: press, step: nil))
    }

    /// Makes a glass button, whose ends are round, a stop for Tab.
    func capsuleTabStop(press: @escaping () -> Void) -> some View {
        modifier(TabStop(outline: Capsule(), gap: 4, press: press, step: nil))
    }

    /// Makes a choice a stop for Tab, changed with the arrow keys.
    func tabStop(step: @escaping (Int) -> Void) -> some View {
        modifier(
            TabStop(
                outline: RoundedRectangle(cornerRadius: 8, style: .continuous), gap: 4,
                press: nil, step: step))
    }
}

/// A system picker whose choice the arrow keys change.
struct KeyPicker<Value: Hashable>: View {
    let title: String
    var detail: String? = nil
    let choices: [Value]
    @Binding var selection: Value
    let label: (Value) -> Text

    var body: some View {
        Picker(selection: $selection) {
            ForEach(choices, id: \.self) { label($0).tag($0) }
        } label: {
            Text(title)
            if let detail { Text(detail) }
        }
        .tabStop { step in
            if let next = Self.choice(step, from: selection, in: choices) { selection = next }
        }
    }

    /// The choice `step` after `value`, or the first when none is chosen yet;
    /// nil past either end.
    static func choice(_ step: Int, from value: Value, in choices: [Value]) -> Value? {
        guard let index = choices.firstIndex(of: value) else { return choices.first }
        return choices.indices.contains(index + step) ? choices[index + step] : nil
    }
}

/// A system switch that Space turns on and off.
struct KeyToggle: View {
    let title: String
    var detail: String? = nil
    let isOn: Bool
    let set: (Bool) -> Void

    var body: some View {
        Toggle(isOn: Binding(get: { isOn }, set: set)) {
            Text(title)
            if let detail { Text(detail) }
        }
        // In a grouped form the title is a text of its own beside the switch.
        .accessibilityLabel(title)
        .tabStop { set(!isOn) }
    }
}

/// A text field in the content of a page, which macOS makes a stop for Tab itself.
struct KeyField: View {
    let title: String
    let prompt: String
    @Binding var text: String
    /// Whether it has the keyboard once it appears.
    var startsFocused = false
    @FocusState private var isFocused: Bool

    var body: some View {
        TextField(title, text: $text, prompt: Text(prompt))
            .focused($isFocused)
            .modifier(
                FocusRing(
                    outline: RoundedRectangle(cornerRadius: 8, style: .continuous), gap: 4,
                    isFocused: isFocused))
            .onAppear {
                // Later, as a tab just shown is about to clear its focus.
                if startsFocused { Task { isFocused = true } }
            }
    }
}

/// A text of many lines in the content of a page. Return starts a new line in it,
/// and `ControlsWindow` has Tab go on to the next control.
struct KeyTextArea: View {
    let title: String
    @Binding var text: String
    var isFocused: FocusState<Bool>.Binding

    /// Five lines, and the start of a sixth, which shows that there are more.
    private static let height: CGFloat = 92
    private static let outline = RoundedRectangle(cornerRadius: 8, style: .continuous)

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .accessibilityHidden(true)
            TextEditor(text: $text)
                .font(.body)
                // SwiftUI sets this again itself; `ControlsWindow` turns off the rest.
                .autocorrectionDisabled()
                .scrollContentBackground(.hidden)
                .padding(6)
                .frame(height: Self.height)
                .background(.background, in: Self.outline)
                .overlay { Self.outline.strokeBorder(.separator) }
                .focused(isFocused)
                .accessibilityLabel(title)
                .modifier(
                    FocusRing(outline: Self.outline, gap: 4, isFocused: isFocused.wrappedValue))
        }
    }
}

/// A button in the content of a page, which Space presses.
struct KeyButton: View {
    let title: String
    let action: () -> Void

    init(_ title: String, action: @escaping () -> Void) {
        self.title = title
        self.action = action
    }

    var body: some View {
        Button(title, action: action)
            .tabStop(press: action)
    }
}

/// A button at the foot of a window, floating as Liquid Glass; the primary one
/// takes the system accent, and Return presses it.
struct FooterButton: View {
    let title: String
    let isPrimary: Bool
    let action: () -> Void

    init(_ title: String, isPrimary: Bool = false, action: @escaping () -> Void) {
        self.title = title
        self.isPrimary = isPrimary
        self.action = action
    }

    var body: some View {
        Group {
            if isPrimary {
                Button(title, action: action)
                    .buttonStyle(.glassProminent)
                    .keyboardShortcut(.defaultAction)
            } else {
                Button(title, action: action)
                    .buttonStyle(.glass)
            }
        }
        .controlSize(.large)
        .capsuleTabStop(press: action)
    }
}
