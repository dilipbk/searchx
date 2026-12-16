import AppKit
import ServiceManagement

extension Theme {
    /// The appearance the app takes for this theme; nil to follow macOS.
    public var appearance: NSAppearance? {
        switch self {
        case .system: return nil
        case .light: return NSAppearance(named: .aqua)
        case .dark: return NSAppearance(named: .darkAqua)
        }
    }
}

/// Starting Ferrolight when the person logs in, as the settings say, through
/// the login item macOS keeps for the app itself.
enum LoginItem {
    /// What to ask of macOS.
    enum Step: Equatable {
        case register
        case unregister
        /// macOS needs the person to allow it in System Settings, Login Items.
        case openSystemSettings
        case nothing
    }

    /// What to do so that the app starts at login if `wanted`, its login item
    /// being `status`. At launch only a login item never set up is set up:
    /// one the person turned off or on in System Settings is left as it is.
    static func step(wanted: Bool, status: SMAppService.Status, atLaunch: Bool) -> Step {
        switch (wanted, status) {
        case (true, .notRegistered), (true, .notFound):
            // `notFound` is what macOS says of an app that never registered.
            return .register
        case (true, .requiresApproval):
            return atLaunch ? .nothing : .openSystemSettings
        case (false, .enabled), (false, .requiresApproval):
            return atLaunch ? .nothing : .unregister
        default:
            return .nothing
        }
    }

    /// Removes the login item before the app moves, if it is on. False if it
    /// was not on, as when the person turned it off in System Settings.
    @MainActor
    static func turnOffToMove() -> Bool {
        let service = SMAppService.mainApp
        guard service.status == .enabled else { return false }
        do {
            try service.unregister()
            return true
        } catch {
            NSLog("Ferrolight could not turn off starting at login: %@", error.localizedDescription)
            return false
        }
    }

    /// Sets up or removes the app's login item as `wanted`.
    @MainActor
    static func apply(wanted: Bool, atLaunch: Bool) {
        // Run from the command line, there is no app to start at login.
        guard Bundle.main.bundleURL.pathExtension == "app" else { return }
        let service = SMAppService.mainApp
        do {
            switch step(wanted: wanted, status: service.status, atLaunch: atLaunch) {
            case .register:
                try service.register()
            case .unregister:
                try service.unregister()
            case .openSystemSettings:
                SMAppService.openSystemSettingsLoginItems()
            case .nothing:
                break
            }
        } catch {
            NSLog(
                "Ferrolight could not %@ starting at login: %@", wanted ? "turn on" : "turn off",
                error.localizedDescription)
        }
    }
}
