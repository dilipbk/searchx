import Foundation

/// The places outside the home folder where a person keeps files on this Mac,
/// which the core indexes beside it (ADR 0001): the folder everyone who uses the
/// Mac shares, and each built-in drive but the one macOS starts from, where no
/// one can make a folder outside the home folder but in `/Users/Shared`. An
/// external or network drive is not one of them: it is indexed only if the
/// person adds it.
enum BuiltInDrives {
    static let shared = "/Users/Shared"

    static func folders() -> [String] {
        let keys: Set<URLResourceKey> = [.volumeIsInternalKey, .volumeIsRemovableKey]
        let volumes =
            FileManager.default.mountedVolumeURLs(
                includingResourceValuesForKeys: Array(keys), options: [.skipHiddenVolumes]) ?? []
        let drives = volumes.filter { volume in
            let values = try? volume.resourceValues(forKeys: keys)
            return isBuiltIn(
                volume.path, isInternal: values?.volumeIsInternal,
                isRemovable: values?.volumeIsRemovable)
        }
        return [shared] + drives.map(\.path)
    }

    /// Whether the volume at `path` is a drive inside the Mac, by what macOS
    /// says of it (nil when it does not know): a card in the Mac's own reader
    /// is internal too, and removable; a disk image is neither.
    static func isBuiltIn(_ path: String, isInternal: Bool?, isRemovable: Bool?) -> Bool {
        path.hasPrefix("/Volumes/") && isInternal == true && isRemovable != true
    }
}
