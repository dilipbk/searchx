import Carbon.HIToolbox

/// What happened when the hotkey was registered.
public enum HotKeyStatus: Equatable, Sendable {
    case registered
    /// Another app already holds the same key combination.
    case takenByAnotherApp
    /// Registration failed for another reason, with the system's error code.
    case failed(OSStatus)

    /// One line for the menu-bar menu.
    public var menuTitle: String {
        switch self {
        case .registered:
            return "Hotkey: \(HotKey.optionSpace)"
        case .takenByAnotherApp:
            return "\(HotKey.optionSpace) is used by another app"
        case .failed(let code):
            return "\(HotKey.optionSpace) could not be set up (error \(code))"
        }
    }
}

/// A system-wide hotkey, registered with Carbon's RegisterEventHotKey, which
/// works without the Accessibility permission.
public final class HotKey {
    /// How Option+Space is written in menus.
    public static let optionSpace = "⌥Space"

    private let keyCode: UInt32
    private let modifiers: UInt32
    private let action: () -> Void
    private var hotKeyRef: EventHotKeyRef?
    private var handlerRef: EventHandlerRef?

    /// Option+Space by default; `action` runs on the main thread each time it is pressed.
    public init(
        keyCode: UInt32 = UInt32(kVK_Space),
        modifiers: UInt32 = UInt32(optionKey),
        action: @escaping () -> Void
    ) {
        self.keyCode = keyCode
        self.modifiers = modifiers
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
            { _, _, userData in
                guard let userData else { return OSStatus(eventNotHandledErr) }
                Unmanaged<HotKey>.fromOpaque(userData).takeUnretainedValue().action()
                return OSStatus(noErr)
            },
            1, &pressed, Unmanaged.passUnretained(self).toOpaque(), &handlerRef)
        guard installed == OSStatus(noErr) else { return .failed(installed) }

        // "FRLT": tells this app's hotkeys apart from any other's.
        let id = EventHotKeyID(signature: 0x4652_4C54, id: 1)
        let status = RegisterEventHotKey(
            keyCode, modifiers, id, GetApplicationEventTarget(), 0, &hotKeyRef)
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
