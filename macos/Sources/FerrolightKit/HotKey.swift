import AppKit
import Carbon.HIToolbox

/// The hotkey as the settings file writes it, such as "Option+Space": the key
/// code and modifier flags Carbon registers, and the symbols menus show.
public struct HotKeyCombination: Equatable, Sendable {
    /// Carbon's virtual key code of the key.
    public let keyCode: UInt32
    /// Carbon's modifier flags, such as `optionKey`.
    public let modifiers: UInt32
    /// How menus write it, such as "⌥Space".
    public let symbols: String

    /// Option+Space, the hotkey before one is chosen.
    public static let optionSpace = HotKeyCombination(
        keyCode: UInt32(kVK_Space), modifiers: UInt32(optionKey), symbols: "⌥Space")

    private init(keyCode: UInt32, modifiers: UInt32, symbols: String) {
        self.keyCode = keyCode
        self.modifiers = modifiers
        self.symbols = symbols
    }

    /// The modifier keys in the order macOS shows them: name, Carbon flag, symbol.
    private static let modifierKeys: [(name: String, flag: Int, symbol: String)] = [
        ("control", controlKey, "⌃"), ("option", optionKey, "⌥"), ("shift", shiftKey, "⇧"),
        ("command", cmdKey, "⌘"),
    ]

    /// The keys a hotkey can use, by the name the settings file writes.
    fileprivate static let keyCodes: [String: Int] = {
        var codes: [String: Int] = ["SPACE": kVK_Space]
        let letters = [
            kVK_ANSI_A, kVK_ANSI_B, kVK_ANSI_C, kVK_ANSI_D, kVK_ANSI_E, kVK_ANSI_F, kVK_ANSI_G,
            kVK_ANSI_H, kVK_ANSI_I, kVK_ANSI_J, kVK_ANSI_K, kVK_ANSI_L, kVK_ANSI_M, kVK_ANSI_N,
            kVK_ANSI_O, kVK_ANSI_P, kVK_ANSI_Q, kVK_ANSI_R, kVK_ANSI_S, kVK_ANSI_T, kVK_ANSI_U,
            kVK_ANSI_V, kVK_ANSI_W, kVK_ANSI_X, kVK_ANSI_Y, kVK_ANSI_Z,
        ]
        for (letter, code) in zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ", letters) {
            codes[String(letter)] = code
        }
        let digits = [
            kVK_ANSI_0, kVK_ANSI_1, kVK_ANSI_2, kVK_ANSI_3, kVK_ANSI_4, kVK_ANSI_5, kVK_ANSI_6,
            kVK_ANSI_7, kVK_ANSI_8, kVK_ANSI_9,
        ]
        for (digit, code) in zip("0123456789", digits) {
            codes[String(digit)] = code
        }
        let functionKeys = [
            kVK_F1, kVK_F2, kVK_F3, kVK_F4, kVK_F5, kVK_F6, kVK_F7, kVK_F8, kVK_F9, kVK_F10,
            kVK_F11, kVK_F12, kVK_F13, kVK_F14, kVK_F15, kVK_F16, kVK_F17, kVK_F18, kVK_F19,
            kVK_F20,
        ]
        for (index, code) in functionKeys.enumerated() {
            codes["F\(index + 1)"] = code
        }
        return codes
    }()

    /// The combination `text` names, as the core writes the hotkey setting:
    /// modifier keys and one key joined with +. Nil for text that names no key
    /// a hotkey can use, or a key other than a function key with no modifier;
    /// the core never gives such text, as it checks the setting first.
    public init?(_ text: String) {
        var parts = text.split(separator: "+", omittingEmptySubsequences: false).map {
            $0.trimmingCharacters(in: .whitespaces)
        }
        guard let key = parts.popLast()?.uppercased(), let code = Self.keyCodes[key] else {
            return nil
        }
        var held = Set<String>()
        for part in parts {
            let name = part.lowercased()
            guard Self.modifierKeys.contains(where: { $0.name == name }) else { return nil }
            held.insert(name)
        }
        guard !held.isEmpty || key.hasPrefix("F") && key.count > 1 else { return nil }
        let used = Self.modifierKeys.filter { held.contains($0.name) }
        keyCode = UInt32(code)
        modifiers = UInt32(used.reduce(0) { $0 | $1.flag })
        symbols = used.map(\.symbol).joined() + (key == "SPACE" ? "Space" : key)
    }
}

extension HotKeyCombination {
    /// The modifier keys as the settings file names them, in its order.
    private static let modifierNames: [(flag: NSEvent.ModifierFlags, name: String)] = [
        (.control, "Control"), (.option, "Option"), (.shift, "Shift"), (.command, "Command"),
    ]

    /// Names for keys a hotkey cannot use, so the core can say why.
    private static let otherKeyNames: [Int: String] = [
        kVK_Return: "Return", kVK_Tab: "Tab", kVK_Delete: "Delete",
        kVK_ForwardDelete: "ForwardDelete", kVK_Escape: "Escape", kVK_LeftArrow: "Left",
        kVK_RightArrow: "Right", kVK_UpArrow: "Up", kVK_DownArrow: "Down", kVK_Home: "Home",
        kVK_End: "End", kVK_PageUp: "PageUp", kVK_PageDown: "PageDown",
    ]

    /// The keys pressed, `keyCode` with `modifiers` held, written as the
    /// settings file writes the hotkey, such as "Shift+Command+K", for the core
    /// to take or refuse. Caps Lock and the Fn key's flag are left out.
    public static func settingText(keyCode: UInt16, modifiers: NSEvent.ModifierFlags) -> String {
        let code = Int(keyCode)
        let key =
            keyCodes.first { $0.value == code }.map { $0.key == "SPACE" ? "Space" : $0.key }
            ?? otherKeyNames[code] ?? "Key\(code)"
        let held = modifierNames.filter { modifiers.contains($0.flag) }.map(\.name)
        return (held + [key]).joined(separator: "+")
    }
}

extension HotKeyCombination {
    /// What the keys type in any app on `keyboard`, the one in use unless given,
    /// such as "∏" for Option+Shift+P on a US keyboard, as registering them stops
    /// that; nil for keys that type nothing. A key that waits for the next one, as
    /// Option+E does, types its accent.
    @MainActor
    func typedCharacter(
        on keyboard: TISInputSource? = TISCopyCurrentKeyboardLayoutInputSource()?
            .takeRetainedValue()
    ) -> String? {
        guard modifiers & UInt32(cmdKey | controlKey) == 0, let keyboard,
            let property = TISGetInputSourceProperty(keyboard, kTISPropertyUnicodeKeyLayoutData)
        else { return nil }
        let data = Unmanaged<CFData>.fromOpaque(property).takeUnretainedValue() as Data
        var deadKeys: UInt32 = 0
        var length = 0
        var typed = [UniChar](repeating: 0, count: 8)
        let status = data.withUnsafeBytes { bytes -> OSStatus in
            guard let layout = bytes.bindMemory(to: UCKeyboardLayout.self).baseAddress else {
                return OSStatus(paramErr)
            }
            return UCKeyTranslate(
                layout, UInt16(keyCode), UInt16(kUCKeyActionDown), (modifiers >> 8) & 0xFF,
                UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysMask), &deadKeys,
                typed.count, &length, &typed)
        }
        let text = String(utf16CodeUnits: typed, count: length)
        // A function key types a control character, which no app shows.
        guard status == OSStatus(noErr), let first = text.unicodeScalars.first,
            !CharacterSet.controlCharacters.contains(first)
        else { return nil }
        return text
    }

    /// What a person is told before the keys become a hotkey that opens
    /// something, when they type `character` until then.
    func warning(typing character: String) -> String {
        let named =
            character == " " ? "a space" : character == "\u{A0}" ? "a non-breaking space" : character
        return "\(symbols) types \(named) on this keyboard. As a hotkey, it stops typing that in every app."
    }
}

/// What happened when the hotkey was registered.
public enum HotKeyStatus: Equatable, Sendable {
    case registered
    /// Another app already holds the same key combination.
    case takenByAnotherApp
    /// Registration failed for another reason, with the system's error code.
    case failed(OSStatus)

    /// Why `combination` does not work, in Settings; nil while it does.
    func problem(with combination: HotKeyCombination) -> String? {
        self == .registered ? nil : menuTitle(for: combination)
    }

    /// One line for the menu-bar menu about `combination`, the hotkey `name` calls it.
    public func menuTitle(for combination: HotKeyCombination, name: String = "Hotkey") -> String {
        switch self {
        case .registered:
            return "\(name): \(combination.symbols)"
        case .takenByAnotherApp:
            return "\(combination.symbols) is used by another app"
        case .failed(let code):
            return "\(combination.symbols) could not be set up (error \(code))"
        }
    }
}

/// A system-wide hotkey, registered with Carbon's RegisterEventHotKey, which
/// works without the Accessibility permission.
public final class HotKey {
    private let keyCode: UInt32
    private let modifiers: UInt32
    /// Tells this hotkey's presses from another's of this app.
    private let id: UInt32
    private let action: () -> Void
    private var hotKeyRef: EventHotKeyRef?
    private var handlerRef: EventHandlerRef?

    /// The keys that make up the hotkey.
    public let combination: HotKeyCombination

    /// Option+Space by default; `action` runs on the main thread each time it is pressed.
    /// Each hotkey the app holds at once needs an `id` of its own.
    public init(
        _ combination: HotKeyCombination = .optionSpace, id: UInt32 = 1,
        action: @escaping () -> Void
    ) {
        self.combination = combination
        self.keyCode = combination.keyCode
        self.modifiers = combination.modifiers
        self.id = id
        self.action = action
    }

    deinit {
        unregister()
    }

    /// Registers the hotkey. Pressing it runs the action until it is unregistered.
    public func register() -> HotKeyStatus {
        unregister()
        var pressed = EventTypeSpec(
            eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let installed = InstallEventHandler(
            GetApplicationEventTarget(),
            { _, event, userData in
                guard let event, let userData else { return OSStatus(eventNotHandledErr) }
                let hotKey = Unmanaged<HotKey>.fromOpaque(userData).takeUnretainedValue()
                // Every hotkey's handler is told of every press: one that is
                // another's is left for its own handler.
                var pressedID = EventHotKeyID()
                let read = GetEventParameter(
                    event, EventParamName(kEventParamDirectObject),
                    EventParamType(typeEventHotKeyID), nil, MemoryLayout<EventHotKeyID>.size, nil,
                    &pressedID)
                guard read == OSStatus(noErr), pressedID.id == hotKey.id else {
                    return OSStatus(eventNotHandledErr)
                }
                hotKey.action()
                return OSStatus(noErr)
            },
            1, &pressed, Unmanaged.passUnretained(self).toOpaque(), &handlerRef)
        guard installed == OSStatus(noErr) else { return .failed(installed) }

        // "FRLT": tells this app's hotkeys apart from any other's.
        let hotKeyID = EventHotKeyID(signature: 0x4652_4C54, id: id)
        // macOS says that another app has the keys only when it has them alone and
        // they are asked for alone. They are then shared, as most apps share theirs.
        var status = RegisterEventHotKey(
            keyCode, modifiers, hotKeyID, GetApplicationEventTarget(),
            OptionBits(kEventHotKeyExclusive), &hotKeyRef)
        if status == OSStatus(noErr) {
            if let hotKeyRef { UnregisterEventHotKey(hotKeyRef) }
            hotKeyRef = nil
            status = RegisterEventHotKey(
                keyCode, modifiers, hotKeyID, GetApplicationEventTarget(),
                OptionBits(kEventHotKeyNoOptions), &hotKeyRef)
        }
        switch status {
        case OSStatus(noErr):
            return .registered
        case OSStatus(eventHotKeyExistsErr):
            unregister()
            return .takenByAnotherApp
        default:
            unregister()
            return .failed(status)
        }
    }

    public func unregister() {
        if let hotKeyRef {
            UnregisterEventHotKey(hotKeyRef)
            self.hotKeyRef = nil
        }
        if let handlerRef {
            RemoveEventHandler(handlerRef)
            self.handlerRef = nil
        }
    }
}
