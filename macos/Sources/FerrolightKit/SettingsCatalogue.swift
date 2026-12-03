import Foundation

/// Lists the pages of System Settings, such as Displays or Wi-Fi, as Items: the
/// name each is shown by, in the preferred language, and the URL that opens it.
///
/// From macOS 13 on, each page of System Settings is an app extension in
/// /System/Library/ExtensionKit/Extensions whose Info.plist names the settings
/// extension point; it opens by the URL `x-apple.systempreferences:` followed
/// by its bundle identifier.
public struct SettingsCatalogue: Sendable {
    /// Where macOS keeps the System Settings extensions.
    public static let defaultFolder = URL(
        fileURLWithPath: "/System/Library/ExtensionKit/Extensions", isDirectory: true)
    /// The extension point a page of System Settings declares.
    static let extensionPoint = "com.apple.Settings.extension.ui"
    /// The start of the URL that opens a page, before its bundle identifier.
    static let urlScheme = "x-apple.systempreferences:"

    public let folder: URL
    /// The languages to show names in, most preferred first, such as "de-DE".
    public let languages: [String]

    public init(folder: URL = SettingsCatalogue.defaultFolder, languages: [String] = Locale.preferredLanguages) {
        self.folder = folder
        self.languages = languages
    }

    /// Every page, by name. An extension of another kind, one without a name,
    /// or one whose bundle identifier was seen already is left out; a folder
    /// that cannot be read has none.
    public func pages() -> [Item] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        var seen = Set<String>()
        var pages: [Item] = []
        for name in names.sorted() where name.hasSuffix(".appex") {
            let contents = folder.appendingPathComponent(name).appendingPathComponent("Contents")
            guard
                let info = NSDictionary(contentsOf: contents.appendingPathComponent("Info.plist"))
                    as? [String: Any],
                let identifier = info["CFBundleIdentifier"] as? String, !identifier.isEmpty,
                Self.isSettingsPage(info)
            else { continue }
            let localised = localisedBundleInfo(
                in: contents.appendingPathComponent("Resources"), languages: languages)
            let shown = [
                localised["CFBundleDisplayName"], info["CFBundleDisplayName"],
                localised["CFBundleName"], info["CFBundleName"],
            ]
            .compactMap { $0 as? String }
            .first { !$0.isEmpty }
            guard let shown, seen.insert(identifier).inserted else { continue }
            pages.append(Item(name: shown, locator: Self.urlScheme + identifier))
        }
        return pages.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    /// Whether an extension's Info.plist declares the settings extension point.
    static func isSettingsPage(_ info: [String: Any]) -> Bool {
        let attributes = info["EXAppExtensionAttributes"] as? [String: Any]
        return attributes?["EXExtensionPointIdentifier"] as? String == extensionPoint
    }
}
