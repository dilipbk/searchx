import Foundation

/// An app found on disk: the name macOS shows for it, and its bundle's path.
public struct InstalledApp: Sendable, Hashable {
    public let name: String
    public let path: String

    public init(name: String, path: String) {
        self.name = name
        self.path = path
    }
}

/// Lists the installed apps in a set of folders, and a few apps named by path.
///
/// Each folder is searched for `.app` bundles at its top level and up to
/// `deepest` folders down (as in /Applications/Utilities). Inside an app only
/// the folders that hold apps a person opens are searched, as Xcode keeps
/// Instruments in one. A folder that does not exist is skipped, and a bundle
/// reached twice is listed once.
/// An app named by path is listed if it is there: one that sits among
/// programs no one opens by name, as Finder does.
public struct AppCatalogue: Sendable {
    /// The folders macOS keeps apps in.
    public static var defaultFolders: [URL] {
        [
            URL(fileURLWithPath: "/Applications", isDirectory: true),
            URL(fileURLWithPath: "/System/Applications", isDirectory: true),
            URL(fileURLWithPath: "/System/Applications/Utilities", isDirectory: true),
            URL(fileURLWithPath: "/System/Library/CoreServices/Applications", isDirectory: true),
            // AirDrop, Recents, Network, Computer and iCloud Drive: each opens a
            // Finder window, and Spotlight finds them by name.
            URL(
                fileURLWithPath: "/System/Library/CoreServices/Finder.app/Contents/Applications",
                isDirectory: true),
            FileManager.default.homeDirectoryForCurrentUser
                .appendingPathComponent("Applications", isDirectory: true),
        ]
    }

    /// The apps macOS keeps outside its app folders. Finder is the only one
    /// a person opens by name: the rest of CoreServices is background programs
    /// such as the Dock, and assistants macOS opens itself, such as Installer.
    public static var defaultBundles: [URL] {
        [URL(fileURLWithPath: "/System/Library/CoreServices/Finder.app", isDirectory: true)]
    }

    /// How many folders down from one of `folders` an app is looked for, as in
    /// /Applications/Vendor/Suite 2026/Tools.
    static let deepest = 3
    /// Where an app keeps apps of its own that a person opens, as Xcode does.
    static let foldersInApps = ["Contents/Applications", "Contents/Developer/Applications"]

    public let folders: [URL]
    /// App bundles listed by their own path, beside those found in `folders`.
    public let bundles: [URL]
    /// The languages to show names in, most preferred first, such as "de-DE".
    public let languages: [String]

    public init(
        folders: [URL] = AppCatalogue.defaultFolders,
        bundles: [URL] = AppCatalogue.defaultBundles,
        languages: [String] = Locale.preferredLanguages
    ) {
        self.folders = folders
        self.bundles = bundles
        self.languages = languages
    }

    /// Every app in the folders, in the order the folders are given and each
    /// folder's entries by name, then each app named by path.
    public func apps() -> [InstalledApp] {
        var seen = Set<String>()
        var found: [InstalledApp] = []
        for folder in folders {
            addApps(in: folder, foldersDown: Self.deepest, to: &found, seen: &seen)
        }
        for bundle in bundles where isApp(bundle) {
            add(bundle, to: &found, seen: &seen)
        }
        return found
    }

    /// Adds each app in `folder`, with those inside it, and in the plain folders
    /// up to `foldersDown` below it, in the order of their names. A folder is
    /// searched once, however many links lead to it.
    private func addApps(
        in folder: URL, foldersDown: Int, to found: inout [InstalledApp], seen: inout Set<String>
    ) {
        guard seen.insert(folder.resolvingSymlinksInPath().path).inserted else { return }
        for entry in entries(of: folder) {
            if isApp(entry) {
                add(entry, to: &found, seen: &seen)
                for inside in Self.foldersInApps {
                    for inner in entries(of: entry.appendingPathComponent(inside))
                    where isApp(inner) && !runsInTheBackground(inner) {
                        add(inner, to: &found, seen: &seen)
                    }
                }
            } else if foldersDown > 0, isPlainFolder(entry) {
                addApps(in: entry, foldersDown: foldersDown - 1, to: &found, seen: &seen)
            }
        }
    }

    /// Whether the app at `app` says it has no windows of its own to open, as
    /// the helpers some apps keep inside them do.
    private func runsInTheBackground(_ app: URL) -> Bool {
        let info = NSDictionary(contentsOf: app.appendingPathComponent("Contents/Info.plist"))
        return ["LSUIElement", "LSBackgroundOnly"].contains { key in
            (info?[key] as? Bool) ?? ((info?[key] as? String).map { $0 == "1" } ?? false)
        }
    }

    private func add(_ app: URL, to found: inout [InstalledApp], seen: inout Set<String>) {
        guard seen.insert(app.resolvingSymlinksInPath().path).inserted else { return }
        found.append(InstalledApp(name: displayName(of: app), path: app.path))
    }

    /// The visible entries of `folder`, by name; none if it cannot be read.
    private func entries(of folder: URL) -> [URL] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        return names.filter { !$0.hasPrefix(".") }.sorted().map {
            folder.appendingPathComponent($0)
        }
    }

    private func isDirectory(_ url: URL) -> Bool {
        var directory: ObjCBool = false
        return FileManager.default.fileExists(atPath: url.path, isDirectory: &directory)
            && directory.boolValue
    }

    private func isApp(_ url: URL) -> Bool {
        url.pathExtension.lowercased() == "app" && isDirectory(url)
    }

    /// A folder that is not a bundle or package of any kind.
    private func isPlainFolder(_ url: URL) -> Bool {
        guard url.pathExtension.lowercased() != "app", isDirectory(url) else { return false }
        let package = try? url.resourceValues(forKeys: [.isPackageKey]).isPackage
        return package != true
    }

    /// The name macOS shows for the app at `app`.
    ///
    /// The bundle's own name, localised for the preferred language: its display
    /// name, else its bundle name. As in Finder, that name is used only while the
    /// file is still named after the bundle; an app whose file is named otherwise,
    /// such as one a person renamed, shows its file name.
    func displayName(of app: URL) -> String {
        let fileName = app.deletingPathExtension().lastPathComponent
        let contents = app.appendingPathComponent("Contents")
        let info =
            NSDictionary(contentsOf: contents.appendingPathComponent("Info.plist"))
            as? [String: Any] ?? [:]
        let localised = localisedInfo(in: contents.appendingPathComponent("Resources"))

        let names: (_ info: [String: Any]) -> [String] = { info in
            ["CFBundleDisplayName", "CFBundleName"].compactMap { key in
                (info[key] as? String).flatMap { $0.isEmpty ? nil : $0 }
            }
        }
        let ownNames = names(info)
        let localisedNames = names(localised)
        let isNamedAfterBundle = (ownNames + localisedNames).contains {
            $0.compare(fileName, options: [.caseInsensitive]) == .orderedSame
        }
        guard isNamedAfterBundle else { return fileName }
        let preferred = [
            localised["CFBundleDisplayName"], info["CFBundleDisplayName"],
            localised["CFBundleName"], info["CFBundleName"],
        ]
        .compactMap { $0 as? String }
        .first { !$0.isEmpty }
        return preferred ?? fileName
    }

    /// The localised Info.plist keys for the preferred language, from either an
    /// `InfoPlist.loctable` or a `<language>.lproj/InfoPlist.strings`.
    private func localisedInfo(in resources: URL) -> [String: Any] {
        Self.localisedInfo(in: resources, languages: languages)
    }

    /// The localised Info.plist keys in the bundle resources at `resources` for
    /// the first of `languages` they are written in, from either an
    /// `InfoPlist.loctable` or a `<language>.lproj/InfoPlist.strings`; none if
    /// they are in none of them. Another string table is read the same way by
    /// its `name`.
    static func localisedInfo(in resources: URL, languages: [String], table name: String = "InfoPlist")
        -> [String: Any]
    {
        let table = resources.appendingPathComponent("\(name).loctable")
        if let byLanguage = NSDictionary(contentsOf: table) as? [String: [String: Any]],
            let language = preferredLanguage(among: Array(byLanguage.keys), languages: languages),
            let strings = byLanguage[language]
        {
            return strings
        }
        let names = (try? FileManager.default.contentsOfDirectory(atPath: resources.path)) ?? []
        let available = names.filter { $0.hasSuffix(".lproj") }.map {
            String($0.dropLast(".lproj".count))
        }
        guard let language = preferredLanguage(among: available, languages: languages) else {
            return [:]
        }
        let strings = resources.appendingPathComponent("\(language).lproj/\(name).strings")
        return NSDictionary(contentsOf: strings) as? [String: Any] ?? [:]
    }

    private static func preferredLanguage(among available: [String], languages: [String])
        -> String?
    {
        guard !available.isEmpty else { return nil }
        return Bundle.preferredLocalizations(from: available, forPreferences: languages).first
    }
}
