import SwiftUI

/// What makes every control of Setup, Settings and the update window usable
/// from the keyboard alone. macOS lets Tab reach only text fields unless
/// "Keyboard navigation" is on in System Settings, so each control is made a
/// stop of its own here: Space presses a button or switch, the arrow keys change a choice, and
/// the ring around it is Heat (ADR 0010), which macOS cannot draw.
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
    @Environment(\.appearsActive) private var appearsActive

    func body(content: Content) -> some View {
        content
            // The control itself is a second stop when "Keyboard navigation" is on.
            .focusable(false)
            .focusable(isEnabled, interactions: .edit)
            .focused($isFocused)
            .focusEffectDisabled()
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
            .overlay {
                if isFocused, appearsActive {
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
