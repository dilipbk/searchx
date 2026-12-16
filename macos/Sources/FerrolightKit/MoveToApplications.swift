import AppKit

/// Moves Ferrolight to Applications when it is opened from anywhere else, so an
/// update replaces the old copy instead of sitting beside it. If any step
/// fails, the copy already in Applications is still there.
public struct MoveToApplications {
    enum Failure: LocalizedError {
        case anotherApp(URL)

        var errorDescription: String? {
            switch self {
            case .anotherApp(let place):
                return "There is already another app called Ferrolight at \(place.path)."
            }
        }
    }

    /// The bundle this copy runs from.
    let running: URL
    /// Where the person keeps it: another place than `running` when macOS runs
    /// a downloaded app from a random read-only path (App Translocation). Nil
    /// if that could not be found out.
    let keptAt: URL?
    let version: String
    /// The place it would move to.
    let destination: URL
    /// The version of the Ferrolight already there; nil if there is none.
    let replacedVersion: String?

    /// The folders people keep apps in, the one preferred first.
    static var applicationsFolders: [URL] {
        [
            URL(fileURLWithPath: "/Applications", isDirectory: true),
            FileManager.default.homeDirectoryForCurrentUser
                .appendingPathComponent("Applications", isDirectory: true),
        ]
    }

    /// The move for this copy; nil if it needs none.
    static func ofThisApp() -> MoveToApplications? {
        let bundle = Bundle.main.bundleURL
        let version = Bundle.main.object(
            forInfoDictionaryKey: "CFBundleShortVersionString") as? String
        return MoveToApplications(
            running: bundle, keptAt: Translocation.original(of: bundle), version: version ?? "0.0.0",
            folders: applicationsFolders)
    }

    /// Nil when there is nothing to offer: a program outside a bundle, a local
    /// build (always 0.0.0), or an app kept in one of `folders` already. It
    /// goes where a Ferrolight already is, or else to the first of `folders`
    /// that can be changed.
    public init?(running: URL, keptAt: URL?, version: String, folders: [URL]) {
        guard running.pathExtension == "app", version != "0.0.0", let last = folders.last else {
            return nil
        }
        let path = (keptAt ?? running).resolvingSymlinksInPath().path
        guard !folders.contains(where: { path.hasPrefix($0.resolvingSymlinksInPath().path + "/") })
        else { return nil }
        let places = folders.map { $0.appendingPathComponent("Ferrolight.app", isDirectory: true) }
        let files = FileManager.default
        self.running = running
        self.keptAt = keptAt
        self.version = version
        destination =
            places.first { files.fileExists(atPath: $0.path) }
            ?? places.first { files.isWritableFile(atPath: $0.deletingLastPathComponent().path) }
            ?? last.appendingPathComponent("Ferrolight.app", isDirectory: true)
        let there = Self.info(of: destination)
        replacedVersion =
            there?["CFBundleIdentifier"] as? String == OtherCopies.identifier
            ? there?["CFBundleShortVersionString"] as? String : nil
    }

    /// The bundle's Info.plist, read afresh: `Bundle` keeps what it read first.
    static func info(of bundle: URL) -> [String: Any]? {
        guard let data = try? Data(contentsOf: bundle.appendingPathComponent("Contents/Info.plist"))
        else { return nil }
        return (try? PropertyListSerialization.propertyList(from: data, format: nil))
            as? [String: Any]
    }

    /// Copies the app beside its destination first, where most failures happen,
    /// then puts the old copy in the Trash, the new one in its place, and the
    /// download in the Trash. `trash` returns where the item went.
    func move(
        trash: (URL) throws -> URL? = Self.trash,
        rename: (URL, URL) throws -> Void = { try FileManager.default.moveItem(at: $0, to: $1) }
    ) throws {
        let files = FileManager.default
        let folder = destination.deletingLastPathComponent()
        let replaces = files.fileExists(atPath: destination.path)
        if replaces,
            Self.info(of: destination)?["CFBundleIdentifier"] as? String != OtherCopies.identifier
        {
            throw Failure.anotherApp(destination)
        }
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        let temporary = folder.appendingPathComponent(
            ".Ferrolight-\(UUID().uuidString).app", isDirectory: true)
        do {
            try files.copyItem(at: running, to: temporary)
            Self.clearDownloadMark(temporary)
            let trashed = replaces ? try trash(destination) : nil
            do {
                try rename(temporary, destination)
            } catch {
                if let trashed { try files.moveItem(at: trashed, to: destination) }
                throw error
            }
        } catch {
            try? files.removeItem(at: temporary)
            throw error
        }
        guard let keptAt else { return }
        do {
            _ = try trash(keptAt)
        } catch {
            NSLog(
                "Ferrolight moved to %@ but could not put %@ in the Trash: %@", destination.path,
                keptAt.path, error.localizedDescription)
        }
    }

    static func trash(_ item: URL) throws -> URL? {
        var place: NSURL?
        try FileManager.default.trashItem(at: item, resultingItemURL: &place)
        return place as URL?
    }

    /// Takes off the mark macOS puts on downloads, with which it would run the
    /// moved app from a random path again. The person has already allowed this
    /// app: it is running.
    private static func clearDownloadMark(_ bundle: URL) {
        let inside = FileManager.default.enumerator(atPath: bundle.path)?
            .compactMap { ($0 as? String).map { bundle.path + "/" + $0 } } ?? []
        for path in [bundle.path] + inside {
            removexattr(path, "com.apple.quarantine", XATTR_NOFOLLOW)
        }
    }
}

// MARK: What it says

extension MoveToApplications {
    /// The folder it goes to, as the person knows it.
    private var place: String {
        destination.path.hasPrefix(NSHomeDirectory() + "/")
            ? "the Applications folder in your home folder" : "Applications"
    }

    var offerText: String {
        if let replacedVersion {
            return
                "Ferrolight \(replacedVersion) is already in \(place). It will be replaced by this one, \(version), and moved to the Trash."
        }
        let folder = keptAt.map {
            FileManager.default.displayName(atPath: $0.deletingLastPathComponent().path)
        }
        let now = folder.map { "It is in “\($0)” now. " } ?? ""
        return now
            + "Kept in \(place), an update replaces it instead of leaving two copies on this Mac."
    }

    @MainActor
    public var offerAlert: NSAlert {
        let alert = NSAlert()
        alert.messageText = "Move Ferrolight to Applications?"
        alert.informativeText = offerText
        alert.addButton(withTitle: "Move to Applications")
        alert.addButton(withTitle: "Not Now")
        return alert
    }

    /// Why the move failed. macOS refuses with EPERM when App Management stops
    /// one app from changing another, and with EACCES for a folder that is not
    /// the person's to change.
    static func failureText(_ error: Error) -> String {
        var reason = error.localizedDescription
        var cause: NSError? = error as NSError
        while let error = cause {
            if error.domain == NSPOSIXErrorDomain, error.code == Int(EPERM) {
                reason +=
                    " To allow it, turn on Ferrolight in System Settings > Privacy & Security > App Management."
                break
            }
            cause = error.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return reason + " Ferrolight keeps running from where it is."
    }

    @MainActor
    public static func failureAlert(_ error: Error) -> NSAlert {
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "Ferrolight could not be moved"
        alert.informativeText = failureText(error)
        return alert
    }
}

/// App Translocation: macOS runs an app that was downloaded and never moved
/// from a random read-only path.
enum Translocation {
    /// Where the person keeps the app running from `bundle`: `bundle` itself
    /// unless macOS translocated it; nil if it did and the place is unknown.
    static func original(of bundle: URL) -> URL? {
        // Security.framework exports these without declaring them in the SDK.
        typealias IsTranslocated = @convention(c) (
            CFURL, UnsafeMutablePointer<Bool>, UnsafeMutablePointer<Unmanaged<CFError>?>?
        ) -> Bool
        typealias OriginalPath = @convention(c) (
            CFURL, UnsafeMutablePointer<Unmanaged<CFError>?>?
        ) -> Unmanaged<CFURL>?
        let security = dlopen("/System/Library/Frameworks/Security.framework/Security", RTLD_LAZY)
        guard let isTranslocated = dlsym(security, "SecTranslocateIsTranslocatedURL"),
            let originalPath = dlsym(security, "SecTranslocateCreateOriginalPathForURL")
        else { return bundle.path.contains("/AppTranslocation/") ? nil : bundle }
        var translocated = false
        guard
            unsafeBitCast(isTranslocated, to: IsTranslocated.self)(
                bundle as CFURL, &translocated, nil), translocated
        else { return bundle }
        return unsafeBitCast(originalPath, to: OriginalPath.self)(bundle as CFURL, nil)?
            .takeRetainedValue() as URL?
    }
}
