import Foundation

/// Calls back, once things have settled, after the entries of any watched folder
/// change: an app installed, removed or renamed.
final class FolderWatcher {
    private var sources: [DispatchSourceFileSystemObject] = []
    private var pending: DispatchWorkItem?
    private let delay: TimeInterval
    private let onChange: () -> Void

    /// Watches each folder that exists; `onChange` runs on the main queue `delay`
    /// seconds after the last change.
    init(folders: [URL], delay: TimeInterval = 1, onChange: @escaping () -> Void) {
        self.delay = delay
        self.onChange = onChange
        for folder in folders {
            let descriptor = open(folder.path, O_EVTONLY)
            guard descriptor >= 0 else { continue }
            let source = DispatchSource.makeFileSystemObjectSource(
                fileDescriptor: descriptor, eventMask: [.write, .rename, .delete, .link],
                queue: .main)
            source.setEventHandler { [weak self] in self?.changed() }
            source.setCancelHandler { close(descriptor) }
            source.resume()
            sources.append(source)
        }
    }

    deinit {
        pending?.cancel()
        sources.forEach { $0.cancel() }
    }

    private func changed() {
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.onChange() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
    }
}
