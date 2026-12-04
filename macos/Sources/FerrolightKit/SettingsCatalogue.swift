import Foundation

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

    public init(
        extensionFolders: [URL] = [SettingsCatalogue.systemExtensionsFolder],
        paneFolders: [URL] = SettingsCatalogue.defaultPaneFolders,
        languages: [String] = Locale.preferredLanguages
    ) {
        self.extensionFolders = extensionFolders
        self.paneFolders = paneFolders
        self.languages = languages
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

    /// The page of System Settings that the extension at `bundle` is, if it is one.
    private func systemPage(_ bundle: URL) -> Item? {
        let info = infoPlist(of: bundle)
        guard Self.declaredExtensionPoint(info) == Self.extensionPoint,
            let identifier = info["CFBundleIdentifier"] as? String, !identifier.isEmpty,
            let name = label(of: bundle, info: info, keys: ["CFBundleDisplayName", "CFBundleName"])
        else { return nil }
        return Item(name: name, locator: Self.urlPrefix + identifier)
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
