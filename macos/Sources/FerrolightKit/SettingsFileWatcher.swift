import Foundation

/// Calls back, once things have settled, after the settings file changes on
/// disk: written in place, replaced as most text editors save, created or
/// deleted. Other files in its folder changing do not call back.
final class SettingsFileWatcher {
    private let file: URL
    private let delay: TimeInterval
    private let onChange: () -> Void
    private var folderSource: DispatchSourceFileSystemObject?
    private var fileSource: DispatchSourceFileSystemObject?
    private var pending: DispatchWorkItem?
    /// The file as it was last seen; nil while there is none.
    private var seen: Signature?

    /// What tells one version of the file from another.
    private struct Signature: Equatable {
        let inode: UInt64
        let size: Int64
        let modified: timespec

        static func == (a: Signature, b: Signature) -> Bool {
            a.inode == b.inode && a.size == b.size && a.modified.tv_sec == b.modified.tv_sec
                && a.modified.tv_nsec == b.modified.tv_nsec
        }
    }

    /// Watches `file` and the folder it is in, which must exist; `onChange`
    /// runs on the main queue `delay` seconds after the last change.
    init(file: URL, delay: TimeInterval = 0.3, onChange: @escaping () -> Void) {
        self.file = file
        self.delay = delay
        self.onChange = onChange
        seen = signature()
        folderSource = watch(file.deletingLastPathComponent().path, [.write, .link])
        watchFile()
    }

    deinit {
        pending?.cancel()
        folderSource?.cancel()
        fileSource?.cancel()
    }

    private func watch(
        _ path: String, _ events: DispatchSource.FileSystemEvent
    ) -> DispatchSourceFileSystemObject? {
        let descriptor = open(path, O_EVTONLY)
        guard descriptor >= 0 else { return nil }
        let source = DispatchSource.makeFileSystemObjectSource(
            fileDescriptor: descriptor, eventMask: events, queue: .main)
        source.setEventHandler { [weak self] in self?.changed() }
        source.setCancelHandler { close(descriptor) }
        source.resume()
        return source
    }

    /// Watches the file there now, if any, for writes in place.
    private func watchFile() {
        fileSource?.cancel()
        fileSource = watch(file.path, [.write, .extend, .delete, .rename, .attrib])
    }

    private func signature() -> Signature? {
        var status = stat()
        guard stat(file.path, &status) == 0 else { return nil }
        return Signature(
            inode: UInt64(status.st_ino), size: Int64(status.st_size),
            modified: status.st_mtimespec)
    }

    private func changed() {
        let now = signature()
        guard now != seen else { return }
        if now?.inode != seen?.inode {
            // Replaced, created or deleted: follow the file there now.
            watchFile()
        }
        seen = now
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.onChange() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
    }
}
