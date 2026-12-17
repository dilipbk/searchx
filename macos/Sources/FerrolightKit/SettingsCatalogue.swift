import Foundation
import IOKit
import IOKit.ps
import LocalAuthentication

/// Lists the pages of System Settings, and the settings panes other apps add
/// to it, as settings page Items: the name System Settings shows for each, and
/// the URL that opens it.
///
/// A page of System Settings is an extension macOS keeps in
/// `/System/Library/ExtensionKit/Extensions`, made for System Settings'
/// extension point; it opens with `x-apple.systempreferences:` and its bundle
/// identifier. A pane another app adds is a `.prefPane` bundle in a Library's
/// `PreferencePanes` folder; it opens by its file URL. A folder that does not
/// exist is skipped, a bundle without a name or an identifier is left out, and
/// a name found twice is listed once.
///
/// A page is listed only as System Settings shows it on this Mac: each page
/// says in its `representations` when it is hidden or named otherwise, by a
/// predicate on what the Mac has, such as `device.trackpad == YES`. A page
/// hidden on this Mac, or one that cannot be opened by its URL, is left out,
/// as its URL would open System Settings on its first page.
public struct SettingsCatalogue: Sendable {
    /// The folder macOS keeps its own extensions in, System Settings' pages among them.
    public static let systemExtensionsFolder = URL(
        fileURLWithPath: "/System/Library/ExtensionKit/Extensions", isDirectory: true)

    /// The folders other apps install settings panes in.
    public static var defaultPaneFolders: [URL] {
        [
            URL(fileURLWithPath: "/Library/PreferencePanes", isDirectory: true),
            FileManager.default.homeDirectoryForCurrentUser
                .appendingPathComponent("Library/PreferencePanes", isDirectory: true),
        ]
    }

    /// The extension point of a page of System Settings.
    public static let extensionPoint = "com.apple.Settings.extension.ui"

    /// What a page's URL starts with, before its bundle identifier.
    public static let urlPrefix = "x-apple.systempreferences:"

    public let extensionFolders: [URL]
    public let paneFolders: [URL]
    /// The languages to show names in, most preferred first, such as "de-DE".
    public let languages: [String]
    /// What this Mac has, by the names the pages' predicates use, such as
    /// "device.trackpad". A name not here is not known, and a predicate on it
    /// decides nothing.
    public let facts: [String: Bool]
    /// The value of the preference `key` in `domain` that a page's visibility
    /// depends on, such as the Game Controllers page's; nil when it is not set.
    public let preference: @Sendable (_ key: String, _ domain: String) -> Bool?

    public init(
        extensionFolders: [URL] = [SettingsCatalogue.systemExtensionsFolder],
        paneFolders: [URL] = SettingsCatalogue.defaultPaneFolders,
        languages: [String] = Locale.preferredLanguages,
        facts: [String: Bool] = SettingsCatalogue.thisMac(),
        preference: @escaping @Sendable (_ key: String, _ domain: String) -> Bool? = {
            CFPreferencesCopyAppValue($0 as CFString, $1 as CFString) as? Bool
        }
    ) {
        self.extensionFolders = extensionFolders
        self.paneFolders = paneFolders
        self.languages = languages
        self.facts = facts
        self.preference = preference
    }

    /// What this Mac has, as System Settings' pages ask about it: a trackpad,
    /// a battery, a CD or DVD drive, Touch ID, and whether this is the guest.
    /// Whether a mouse is attached is not known, so the Mouse page is listed.
    public static func thisMac() -> [String: Bool] {
        let battery = hasInternalBattery()
        // Every Mac with a battery is a laptop, which has a trackpad built in.
        let trackpad = battery || hasService("AppleMultitouchTrackpadHIDEventDriver")
        let context = LAContext()
        var problem: NSError?
        let usable = context.canEvaluatePolicy(
            .deviceOwnerAuthenticationWithBiometrics, error: &problem)
        // The kind is Touch ID even with no sensor, so a sensor is told by
        // Touch ID working, or being there with no finger enrolled or locked.
        // A virtual machine has none, though it says no finger is enrolled.
        let sensor =
            !isVirtualMachine()
            && (usable
                || [LAError.biometryNotEnrolled.rawValue, LAError.biometryLockout.rawValue]
                    .contains(problem?.code ?? 0))
        return [
            "device.trackpad": trackpad,
            "device.cddvd": ["IODVDServices", "IOCompactDiscServices", "IOBDServices"]
                .contains(where: hasService),
            "device.touchID": sensor && context.biometryType == .touchID,
            "powersource.battery": battery,
            "user.isguest": NSUserName() == "Guest",
        ]
    }

    private static func isVirtualMachine() -> Bool {
        var present: Int32 = 0
        var size = MemoryLayout<Int32>.size
        return sysctlbyname("kern.hv_vmm_present", &present, &size, nil, 0) == 0 && present == 1
    }

    private static func hasService(_ className: String) -> Bool {
        let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching(className))
        guard service != 0 else { return false }
        IOObjectRelease(service)
        return true
    }

    private static func hasInternalBattery() -> Bool {
        guard let info = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
            let sources = IOPSCopyPowerSourcesList(info)?.takeRetainedValue() as? [CFTypeRef]
        else { return false }
        return sources.contains { source in
            let description =
                IOPSGetPowerSourceDescription(info, source)?.takeUnretainedValue()
                as? [String: Any]
            return description?[kIOPSTypeKey] as? String == kIOPSInternalBatteryType
        }
    }

    /// Every settings page found, System Settings' own first, each set by name.
    public func pages() -> [Item] {
        var seen = Set<String>()
        var found: [Item] = []
        func add(_ pages: [Item]) {
            let byName = pages.sorted {
                $0.name.localizedStandardCompare($1.name) == .orderedAscending
            }
            for page in byName where seen.insert(page.name.lowercased()).inserted {
                found.append(page)
            }
        }
        add(extensionFolders.flatMap { bundles(in: $0, ending: "appex").compactMap(systemPage) })
        add(paneFolders.flatMap { bundles(in: $0, ending: "prefpane").compactMap(pane) })
        return found
    }

    /// The extension points of the extensions in `folder`, each with how many
    /// extensions are made for it: what to look at when no page is found.
    public func extensionPoints(in folder: URL) -> [String: Int] {
        var points: [String: Int] = [:]
        for bundle in bundles(in: folder, ending: "appex") {
            points[Self.declaredExtensionPoint(infoPlist(of: bundle)) ?? "none", default: 0] += 1
        }
        return points
    }

    /// The page of System Settings that the extension at `bundle` is, if it is
    /// one that can be opened by its URL and this Mac shows: by the name its
    /// sidebar gives it here, if it gives one.
    private func systemPage(_ bundle: URL) -> Item? {
        let info = infoPlist(of: bundle)
        let attributes = Self.settingsAttributes(info)
        guard Self.declaredExtensionPoint(info) == Self.extensionPoint,
            attributes["allowsXAppleSystemPreferencesURLScheme"] as? Bool == true,
            let identifier = info["CFBundleIdentifier"] as? String, !identifier.isEmpty,
            case .shown(let sidebarName) = showing(attributes),
            let name = sidebarName.flatMap({ localised($0, in: bundle) })
                ?? label(of: bundle, info: info, keys: ["CFBundleDisplayName", "CFBundleName"])
        else { return nil }
        return Item(name: name, locator: Self.urlPrefix + identifier)
    }

    /// How System Settings shows a page on this Mac.
    enum Showing: Equatable {
        case hidden
        /// Shown, under `name` if its sidebar names it otherwise.
        case shown(name: String?)
    }

    /// How System Settings shows the page whose settings attributes are
    /// `attributes`: as the first of its `representations` whose predicate
    /// holds on this Mac, or as itself when none does. A representation whose
    /// predicate is on something not known decides nothing.
    func showing(_ attributes: [String: Any]) -> Showing {
        let representations = attributes["representations"] as? [[String: Any]] ?? []
        for representation in representations {
            guard let predicate = representation["predicate"] as? String else { continue }
            var known = facts
            for read in representation["values_from_preferences"] as? [[String: Any]] ?? [] {
                guard let key = read["key"] as? String, let domain = read["domain"] as? String
                else { continue }
                known[key] = preference(key, domain) ?? false
            }
            guard Self.holds(predicate, given: known) == true else { continue }
            if representation["hidden"] as? Bool == true { return .hidden }
            return .shown(name: representation["sidebar-name"] as? String)
        }
        return .shown(name: nil)
    }

    /// Whether `predicate`, written as `name == YES` or `name != NO` and the
    /// like, holds given `facts`; nil for any other form, or a name not known.
    /// Only that form is read, so that no other text is evaluated.
    static func holds(_ predicate: String, given facts: [String: Bool]) -> Bool? {
        let parts = predicate.split(whereSeparator: \.isWhitespace)
        guard parts.count == 3, let fact = facts[String(parts[0])] else { return nil }
        let value: Bool
        switch parts[2] {
        case "YES": value = true
        case "NO": value = false
        default: return nil
        }
        switch parts[1] {
        case "==": return fact == value
        case "!=": return fact != value
        default: return nil
        }
    }

    /// `name` as the page at `bundle` translates it for the preferred
    /// language, from any of its tables; nil when it is a key none of them
    /// holds, such as "ENERGY_SAVER_PREF_TITLE", which is no name to show.
    private func localised(_ name: String, in bundle: URL) -> String? {
        let resources = bundle.appendingPathComponent("Contents/Resources")
        for table in Self.tables(in: resources) {
            let strings = AppCatalogue.localisedInfo(
                in: resources, languages: languages, table: table)
            if let found = strings[name] as? String, !found.isEmpty { return found }
        }
        let isKey = name.allSatisfy { $0.isUppercase || $0.isNumber || $0 == "_" }
        return isKey ? nil : name
    }

    /// The names of the string tables in `resources`: its `.loctable` files and
    /// the `.strings` files of its first `.lproj` folder.
    private static func tables(in resources: URL) -> [String] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: resources.path)) ?? []
        var tables = names.filter { $0.hasSuffix(".loctable") }.map {
            String($0.dropLast(".loctable".count))
        }
        if let lproj = names.filter({ $0.hasSuffix(".lproj") }).sorted().first {
            let inside =
                (try? FileManager.default.contentsOfDirectory(
                    atPath: resources.appendingPathComponent(lproj).path)) ?? []
            tables += inside.filter { $0.hasSuffix(".strings") }.map {
                String($0.dropLast(".strings".count))
            }
        }
        return Array(Set(tables)).sorted()
    }

    /// What an extension says about itself as a page of System Settings, as
    /// ExtensionKit or the older NSExtension writes it.
    private static func settingsAttributes(_ info: [String: Any]) -> [String: Any] {
        let extensionKit = info["EXAppExtensionAttributes"] as? [String: Any]
        let older = (info["NSExtension"] as? [String: Any])?["NSExtensionAttributes"] as? [String: Any]
        return extensionKit?["SettingsExtensionAttributes"] as? [String: Any]
            ?? older?["SettingsExtensionAttributes"] as? [String: Any] ?? [:]
    }

    /// The settings pane at `bundle`, by the name it is labelled with, or its
    /// file name.
    private func pane(_ bundle: URL) -> Item? {
        let info = infoPlist(of: bundle)
        let name =
            label(
                of: bundle, info: info,
                keys: ["CFBundleDisplayName", "CFBundleName", "NSPrefPaneIconLabel"])
            ?? bundle.deletingPathExtension().lastPathComponent
        guard !name.isEmpty else { return nil }
        return Item(name: name, locator: bundle.absoluteString)
    }

    /// The first of `keys` the bundle at `bundle` names itself with, localised
    /// for the preferred language where it can be, on one line; nil if none.
    private func label(of bundle: URL, info: [String: Any], keys: [String]) -> String? {
        let localised = AppCatalogue.localisedInfo(
            in: bundle.appendingPathComponent("Contents/Resources"), languages: languages)
        for key in keys {
            for source in [localised, info] {
                guard let name = source[key] as? String else { continue }
                // A pane's label may be written on two lines.
                let line = name.split(whereSeparator: \.isNewline).joined(separator: " ")
                    .trimmingCharacters(in: .whitespaces)
                if !line.isEmpty { return line }
            }
        }
        return nil
    }

    private func infoPlist(of bundle: URL) -> [String: Any] {
        let plist = bundle.appendingPathComponent("Contents/Info.plist")
        return NSDictionary(contentsOf: plist) as? [String: Any] ?? [:]
    }

    /// The extension point an extension's Info.plist says it is made for, as
    /// ExtensionKit or the older NSExtension writes it.
    private static func declaredExtensionPoint(_ info: [String: Any]) -> String? {
        let extensionKit = info["EXAppExtensionAttributes"] as? [String: Any]
        let older = info["NSExtension"] as? [String: Any]
        return extensionKit?["EXExtensionPointIdentifier"] as? String
            ?? older?["NSExtensionPointIdentifier"] as? String
    }

    /// The bundles in `folder` whose extension is `ending`, in any case, by name.
    private func bundles(in folder: URL, ending: String) -> [URL] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        return names.filter { !$0.hasPrefix(".") }.sorted().map {
            folder.appendingPathComponent($0, isDirectory: true)
        }
        .filter { $0.pathExtension.lowercased() == ending }
    }
}
