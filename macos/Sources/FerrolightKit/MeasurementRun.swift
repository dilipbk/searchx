import AppKit
import Combine
import Carbon.HIToolbox
import QuartzCore

/// `Ferrolight --measure`: the app's own speed, memory and idle numbers, taken
/// inside the real app with the real panel, search model and core, over a
/// folder tree made for it. Started only by that argument (scripts/measure-macos.sh
/// passes it); a normal launch never builds one.
///
/// It needs no permission. Instead of pressing the hotkey and typing, which
/// would need the Accessibility permission to post key presses, it does what
/// the hotkey's handler does (toggles the panel) and hands key presses to the
/// panel as the window server would, then times how long until the new frame
/// is ready and until the screen next refreshes with it.
///
/// It reads and writes only inside the workspace it is given, never the home
/// folder's index, settings or data, the keychain or the pasteboard's contents.
/// It makes no network request: it does not start the exchange-rate download,
/// the menu-bar item, the hotkey, or the app-folder and settings-file watchers.
@MainActor
public final class PerformanceMeasurement: NSObject {
    /// What is typed into the panel, one per run, in turn: Queries that find
    /// files in the tree, and two that find apps.
    nonisolated public static let queries = [
        "report", "quarterly", "invoice 1", "saf", "budget plan", "notes", "term", "photo",
    ]

    /// How a key press is handed to the panel.
    enum Typing: String {
        /// As key-down and key-up events, as the window server sends them.
        case keyEvents = "as key events handed to the panel"
        /// Straight into the search field's editor, used when this Mac's
        /// keyboard layout turns the events into other characters.
        case fieldEditor = "straight into the search field's editor (this keyboard layout turned key events into other characters)"
    }

    struct Failure: Error, CustomStringConvertible {
        let description: String
        init(_ description: String) { self.description = description }
    }

    private let controller: AppController
    private let options: MeasureOptions
    /// The time each keystroke spent on icons, when `controller` was given
    /// icons timed into it (see `IconProvider.timed`), and resizing the panel.
    private let parts: KeystrokeParts
    private var values: [String: String] = [:]
    private var typing = Typing.keyEvents
    private var displayLink: CADisplayLink?
    /// Waiting for the first screen refresh after a moment, by number.
    private var refreshWaiters: [Int: (after: CFTimeInterval, continuation: CheckedContinuation<CFTimeInterval?, Never>)] = [:]
    private var nextWaiter = 0
    /// How long drawing each text or picture the Preview loaded took, in
    /// milliseconds: from its arrival until its frame was ready.
    private var previewDrawn: [Double] = []
    /// When macOS last said the panel became visible.
    private var macOSShowedPanelAt: CFTimeInterval?
    private var occlusionObserver: NSObjectProtocol?

    public init(controller: AppController, options: MeasureOptions, parts: KeystrokeParts = KeystrokeParts()) {
        self.controller = controller
        self.options = options
        self.parts = parts
    }

    private var panel: SearchPanel { controller.panel }

    /// The US key code for `character`, nil for one the Queries never use.
    nonisolated static func keyCode(for character: Character) -> UInt16? {
        let codes: [Character: Int] = [
            "a": kVK_ANSI_A, "b": kVK_ANSI_B, "c": kVK_ANSI_C, "d": kVK_ANSI_D, "e": kVK_ANSI_E,
            "f": kVK_ANSI_F, "g": kVK_ANSI_G, "h": kVK_ANSI_H, "i": kVK_ANSI_I, "j": kVK_ANSI_J,
            "k": kVK_ANSI_K, "l": kVK_ANSI_L, "m": kVK_ANSI_M, "n": kVK_ANSI_N, "o": kVK_ANSI_O,
            "p": kVK_ANSI_P, "q": kVK_ANSI_Q, "r": kVK_ANSI_R, "s": kVK_ANSI_S, "t": kVK_ANSI_T,
            "u": kVK_ANSI_U, "v": kVK_ANSI_V, "w": kVK_ANSI_W, "x": kVK_ANSI_X, "y": kVK_ANSI_Y,
            "z": kVK_ANSI_Z, "0": kVK_ANSI_0, "1": kVK_ANSI_1, "2": kVK_ANSI_2, "3": kVK_ANSI_3,
            "4": kVK_ANSI_4, "5": kVK_ANSI_5, "6": kVK_ANSI_6, "7": kVK_ANSI_7, "8": kVK_ANSI_8,
            "9": kVK_ANSI_9, " ": kVK_Space,
        ]
        return codes[character].map { UInt16($0) }
    }

    /// Writes the tree `options` asks for into its workspace; returns the exit status.
    public static func writeTree(_ options: MeasureOptions) -> Int32 {
        let started = CACurrentMediaTime()
        do {
            let folders = SyntheticTree.defaultFolders(forFiles: options.files)
            try SyntheticTree.write(at: options.tree, files: options.files, folders: folders)
            print(
                String(
                    format: "wrote %ld files in %ld folders at %@ in %.1f s", options.files, folders,
                    options.tree, CACurrentMediaTime() - started))
            return 0
        } catch {
            print("measure failed: \(error)")
            return 1
        }
    }

    /// Takes every measurement, prints the values and the report, writes the
    /// report if asked; returns the exit status.
    public func run() async -> Int32 {
        do {
            try await measure()
        } catch {
            print("measure failed: \(error)")
            return 1
        }
        for path in options.includes {
            guard let text = try? String(contentsOfFile: path, encoding: .utf8) else {
                print("measure failed: could not read \(path)")
                return 1
            }
            values.merge(PerformanceReport.measureLines(in: text)) { mine, _ in mine }
        }
        for key in values.keys.sorted() {
            print("measure: \(key)=\(values[key] ?? "")")
        }
        let markdown = PerformanceReport(values: values).markdown()
        print("")
        print(markdown)
        if let report = options.report {
            do {
                try markdown.write(toFile: report, atomically: true, encoding: .utf8)
            } catch {
                print("measure failed: could not write \(report): \(error)")
                return 1
            }
        }
        return 0
    }

    private func measure() async throws {
        // Let the app finish launching before anything is shown.
        try await pause(0.5)
        try indexSettings()
        controller.loadApps()
        controller.loadSettingsPages()
        try await index()
        try await fillPreviewedFiles()
        try await pause(2)
        try await showAndType()
        if let profile = options.profile {
            await profileTyping(into: profile)
        }
        try await idle()
    }

    private func pause(_ seconds: Double) async throws {
        try await Task.sleep(nanoseconds: UInt64(seconds * 1_000_000_000))
    }

    /// Points the core at the workspace's data folder, and its settings at the
    /// tree, as a person would by choosing the folders to index.
    private func indexSettings() throws {
        let core = controller.core
        guard FileManager.default.fileExists(atPath: options.tree) else {
            throw Failure("\(options.tree) is missing; write it first with --measure --write-tree")
        }
        do {
            try FileManager.default.createDirectory(atPath: options.data, withIntermediateDirectories: true)
        } catch {
            throw Failure("could not create \(options.data): \(error)")
        }
        guard core.setDataDirectory(options.data) else {
            throw Failure("the core would not use \(options.data) for its data")
        }
        let change = core.setSetting(SettingKey.indexedFolders, to: [options.tree])
        guard change == .saved else {
            throw Failure("could not set \(SettingKey.indexedFolders): \(change)")
        }
    }

    /// Indexes the tree from scratch, as the app does at first launch, and
    /// waits until the whole of it has been read.
    private func index() async throws {
        let core = controller.core
        let tree = options.tree
        let data = options.data
        let started = CACurrentMediaTime()
        // `~` stands for the tree too, so nothing can name the real home folder.
        let outcome = await Task.detached { core.indexFolders(home: tree, dataDirectory: data) }.value
        guard outcome == .started else { throw Failure("indexing \(tree) did not start: \(outcome)") }
        let deadline = started + 30 * 60
        while core.indexStatus().state != .watching {
            guard CACurrentMediaTime() < deadline else {
                throw Failure("the index was not done after 30 minutes: \(core.indexStatus())")
            }
            try await pause(0.05)
        }
        let seconds = CACurrentMediaTime() - started
        let status = core.indexStatus()
        guard status.files == options.files else {
            throw Failure("the index holds \(status.files) files, not the \(options.files) written")
        }
        values["app.index_files"] = String(status.files)
        values["app.index_folders"] = String(status.folders)
        values["app.index_seconds"] = String(format: "%.2f", seconds)
        print(String(format: "indexed %ld files and %ld folders in %.1f s", status.files, status.folders, seconds))
    }

    /// One time the panel is shown: the Query typed, and whether the Preview is on.
    struct Show: Equatable {
        let query: String
        let showsPreview: Bool
    }

    /// Each time the panel is shown: `queries` in turn, `runs` of them, each
    /// typed twice in a row, with the Preview off and on. Which comes first
    /// alternates, also between the times one Query comes round, so that what
    /// the first leaves in memory helps neither.
    nonisolated static func shows(runs: Int) -> [Show] {
        (0..<runs).flatMap { run in
            let query = queries[run % queries.count]
            let previewFirst = (run + run / queries.count) % 2 == 1
            return [previewFirst, !previewFirst].map { Show(query: query, showsPreview: $0) }
        }
    }

    /// Gives the files the Preview will show something to show: the tree's are
    /// empty. Only files inside the tree made for the measurement are written.
    ///
    /// Writing a file can change which comes first, so it is done again until
    /// none is left to fill.
    private func fillPreviewedFiles() async throws {
        var contents: [String: Data] = [:]
        var filled = Set<String>()
        for _ in 0..<10 {
            let before = filled.count
            for query in Self.queries {
                for length in 1...query.count {
                    let found = controller.core.search(String(query.prefix(length)), limit: 1)
                    guard let first = found.first, first.kind == .file,
                        first.locator.hasPrefix(options.tree + "/"),
                        filled.insert(first.locator).inserted
                    else { continue }
                    let type = (first.locator as NSString).pathExtension
                    if contents[type] == nil {
                        contents[type] = SyntheticTree.contents(ofType: type)
                    }
                    try contents[type]?.write(to: URL(fileURLWithPath: first.locator))
                }
            }
            if filled.count == before { return }
            // The index hears of the changed files.
            try await pause(1)
        }
    }

    /// Turns the Preview on or off, while the panel is hidden.
    private func setShowsPreview(_ shows: Bool) {
        if controller.model.showsPreview != shows { controller.model.togglePreview() }
    }

    /// Shows the panel as the hotkey does, for each of `shows`, each time typing
    /// its Query into it a key at a time, then hides it. What is typed with the
    /// Preview on is counted on its own; every other number is with it off.
    private func showAndType() async throws {
        guard let content = panel.contentView else { throw Failure("the panel has no contents") }
        let link = content.displayLink(target: self, selector: #selector(displayRefreshed(_:)))
        link.add(to: .main, forMode: .common)
        displayLink = link
        panel.resizing = { [parts] resize in parts.timeResize(resize) }
        occlusionObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.didChangeOcclusionStateNotification, object: panel, queue: .main
        ) { [weak self] _ in
            let now = CACurrentMediaTime()
            MainActor.assumeIsolated {
                guard let self, self.panel.occlusionState.contains(.visible) else { return }
                if self.macOSShowedPanelAt == nil { self.macOSShowedPanelAt = now }
            }
        }
        previewDrawn = []
        let drawing = panel.preview.$loaded.sink { [weak self] loaded in
            switch loaded?.content {
            case .text?, .picture?, .colour?:
                let arrived = CACurrentMediaTime()
                RunLoop.whenFrameReady { self?.previewDrawn.append(($0 - arrived) * 1000) }
            case .icon?, .nothingYet?, nil: break
            }
        }
        defer {
            drawing.cancel()
            setShowsPreview(false)
            panel.resizing = { $0() }
            link.invalidate()
            displayLink = nil
            if let occlusionObserver { NotificationCenter.default.removeObserver(occlusionObserver) }
            occlusionObserver = nil
        }

        var hotkeyFrame: [Double] = []
        var hotkeyScreen: [Double] = []
        var hotkeyMacOS: [Double] = []
        var keyScreen: [Double] = []
        var keySplit: [KeystrokeTiming] = []
        var previewKeySplit: [KeystrokeTiming] = []
        let milliseconds = { (from: CFTimeInterval, to: CFTimeInterval) in (to - from) * 1000 }

        let shows = Self.shows(runs: options.runs)
        print(MeasureProgress.showing(runs: shows.count))
        for (run, show) in shows.enumerated() {
            // Turned on or off well before the hotkey, so that no time has it in.
            setShowsPreview(show.showsPreview)
            try await pause(0.3)
            // The hotkey: what its handler does, timed from the handler.
            macOSShowedPanelAt = nil
            guard !panel.isVisible else { throw Failure("the panel was already showing") }
            let pressed = CACurrentMediaTime()
            panel.toggle()
            guard panel.isVisible else { throw Failure("the panel did not show") }
            let frame = await frameReady()
            if !show.showsPreview { hotkeyFrame.append(milliseconds(pressed, frame)) }
            if let screen = await nextRefresh(after: frame), !show.showsPreview {
                hotkeyScreen.append(milliseconds(pressed, screen))
            }
            let deadline = CACurrentMediaTime() + 1
            while macOSShowedPanelAt == nil, CACurrentMediaTime() < deadline {
                try await pause(0.001)
            }
            if let shown = macOSShowedPanelAt, !show.showsPreview { hotkeyMacOS.append(milliseconds(pressed, shown)) }
            try await pause(0.15)

            // The Query, a key at a time.
            var typed = ""
            for character in show.query {
                guard panel.isVisible else {
                    throw Failure("the panel was hidden while typing: something else took the keyboard. Leave the Mac alone while it measures.")
                }
                typed.append(character)
                _ = parts.take()
                let before = ProcessorCount.current()
                let started = CACurrentMediaTime()
                guard try type(character, expecting: typed) else {
                    // The layout typed something else; this key is not timed.
                    try await pause(0.1)
                    continue
                }
                let handled = CACurrentMediaTime()
                let (frame, atFrame) = await frameReadyAndProcessor()
                let taken = parts.take()
                if let screen = await nextRefresh(after: frame), !show.showsPreview {
                    keyScreen.append(milliseconds(started, screen))
                }
                // Read once the main thread has slept: macOS adds up a thread's cycles as it stops.
                let after = ProcessorCount.current()
                // The core's share of the key: the same search again, once the
                // frame is on screen, so it delays nothing that was timed.
                let searchStarted = CACurrentMediaTime()
                _ = controller.core.lookUp(typed, limit: SearchModel.resultLimit)
                let timing = KeystrokeTiming(
                    totalMilliseconds: milliseconds(started, frame),
                    searchMilliseconds: milliseconds(searchStarted, CACurrentMediaTime()),
                    iconMilliseconds: taken.iconMilliseconds, iconsAsked: taken.iconsAsked,
                    resizeMilliseconds: taken.resizeMilliseconds, resizes: taken.resizes,
                    handledMilliseconds: milliseconds(started, handled),
                    busyMilliseconds: (atFrame.threadSeconds - before.threadSeconds) * 1000,
                    gigahertz: after.gigahertz(since: before), typed: typed, showing: run + 1)
                if show.showsPreview {
                    previewKeySplit.append(timing)
                } else {
                    keySplit.append(timing)
                }
                try await pause(0.08)
            }
            try await pause(0.2)
            panel.hide()
            if let line = MeasureProgress.shown(run: run + 1, of: shows.count) { print(line) }
        }

        let drawnOfFiles = previewDrawn
        previewDrawn = []
        let arrows = try await arrowThroughCopies()
        let drawnOfCopies = previewDrawn
        var copies: [(String, [Double])] = [
            ("app.copies_arrow_frame_ms", arrows.values.flatMap { $0.off }),
            ("app.copies_preview_arrow_frame_ms", arrows.values.flatMap { $0.on }),
            ("app.copies_preview_draw_ms", drawnOfCopies),
        ]
        for (kind, times) in arrows {
            copies.append(("app.copies_arrow_\(kind)_ms", times.off))
            copies.append(("app.copies_preview_arrow_\(kind)_ms", times.on))
        }
        for (name, times) in copies {
            if let summary = LatencySummary(times) {
                values.merge(summary.values(named: name)) { $1 }
            }
        }

        guard let frame = LatencySummary(hotkeyFrame), let keys = LatencySummary(keySplit.map(\.totalMilliseconds)) else {
            throw Failure("nothing was timed")
        }
        values.merge(frame.values(named: "app.hotkey_frame_ms")) { $1 }
        values.merge(keys.values(named: "app.keystroke_frame_ms")) { $1 }
        if let keys = LatencySummary(previewKeySplit.map(\.totalMilliseconds)) {
            values.merge(keys.values(named: "app.preview_keystroke_frame_ms")) { $1 }
        }
        if let drawn = LatencySummary(drawnOfFiles) {
            values.merge(drawn.values(named: "app.preview_draw_ms")) { $1 }
        }
        if let split = KeystrokeSplit(keySplit) {
            values.merge(split.values(named: "app.keystroke_split")) { $1 }
        }
        if let split = KeystrokeSplit(previewKeySplit) {
            values.merge(split.values(named: "app.preview_keystroke_split")) { $1 }
        }
        // On a Mac with no display refreshing (a virtual machine, a closed
        // lid) these are left out and the report says they were not measured.
        if let screen = LatencySummary(hotkeyScreen) {
            values.merge(screen.values(named: "app.hotkey_screen_ms")) { $1 }
        } else {
            print("note: the display never refreshed; the times to the screen were not measured")
        }
        if let screen = LatencySummary(keyScreen) {
            values.merge(screen.values(named: "app.keystroke_screen_ms")) { $1 }
        }
        if let macOS = LatencySummary(hotkeyMacOS) {
            values.merge(macOS.values(named: "app.hotkey_macos_ms")) { $1 }
        }
        values["app.runs"] = String(options.runs)
        values["app.typing"] = typing.rawValue
        let screen = panel.screen ?? NSScreen.main
        if let hz = screen?.maximumFramesPerSecond, hz > 0 {
            values["app.display_hz"] = String(hz)
        }
    }

    /// Times the down arrow through a clipboard history of the costliest things
    /// to preview, texts of nearly a megabyte and photos of 12 megapixels, with
    /// the Preview off and on in turn, by the kind of thing the arrow lands on.
    /// The history is made up, in the workspace.
    private func arrowThroughCopies() async throws -> [String: (off: [Double], on: [Double])] {
        let core = controller.core
        let photo = try Self.photo()
        let key = Data((0..<32).map { _ in UInt8.random(in: .min ... .max) })
        guard core.openClipboard(directory: options.data + "/copies", key: key) == .opened else {
            throw Failure("could not make a clipboard history to measure")
        }
        defer { core.closeClipboard() }
        let now = Date()
        for number in 0..<6 {
            let line = "\(number): a line of a long note, about as wide as the Preview is\n"
            let text = String(repeating: line, count: 900_000 / line.utf8.count)
            let codeLine = "let total\(number) = items.map(\"price\", 12); // of each\n"
            let code = String(repeating: codeLine, count: 900_000 / codeLine.utf8.count)
            // Each photo differs by a byte after its end, which is not drawn.
            let contents: [ClipboardContent] = [
                .text(text), .text("#F5A52\(number)"),
                .image(photo + [UInt8(number)], format: .jpeg, width: 4000, height: 3000),
                .text(code),
            ]
            for (index, content) in contents.enumerated() {
                let copied = Copied(
                    content: content, copiedAt: now.addingTimeInterval(Double(number * contents.count + index)))
                guard case .added = core.recordClipboard(copied) else {
                    throw Failure("the made-up clipboard history did not keep a \(content.kind)")
                }
            }
        }
        var times: [String: (off: [Double], on: [Double])] = [:]
        for run in 0..<12 {
            let shows = run % 2 == 1
            setShowsPreview(shows)
            controller.model.query = SearchModel.clipboardHistoryQuery
            panel.show()
            // The rows' own small pictures are made as they first show.
            try await pause(1)
            for _ in 1..<controller.model.results.count {
                let started = CACurrentMediaTime()
                panel.sendEvent(try Self.downArrow(in: panel))
                let took = (await frameReady() - started) * 1000
                let kind =
                    switch controller.model.selectedResult?.clipboard?.type {
                    case .image: "image"
                    case .colour: "color"
                    case .code: "code"
                    default: "text"
                    }
                if shows {
                    times[kind, default: ([], [])].on.append(took)
                } else {
                    times[kind, default: ([], [])].off.append(took)
                }
                try await pause(0.15)
            }
            panel.hide()
            try await pause(0.2)
        }
        return times
    }

    private static func downArrow(in panel: SearchPanel) throws -> NSEvent {
        let key = String(UnicodeScalar(NSDownArrowFunctionKey)!)
        guard
            let event = NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: [.function, .numericPad],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: panel.windowNumber,
                context: nil, characters: key, charactersIgnoringModifiers: key, isARepeat: false,
                keyCode: UInt16(kVK_DownArrow))
        else { throw Failure("could not make a down arrow key event") }
        return event
    }

    /// A made-up photo of 4,000 by 3,000 pixels, as JPEG.
    private static func photo() throws -> Data {
        guard
            let bitmap = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 4000, pixelsHigh: 3000, bitsPerSample: 8,
                samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                bytesPerRow: 0, bitsPerPixel: 0), let pixels = bitmap.bitmapData
        else { throw Failure("could not make a photo to measure") }
        var noise: UInt32 = 1
        for index in 0..<bitmap.bytesPerRow * bitmap.pixelsHigh {
            noise = noise &* 1_664_525 &+ 1_013_904_223
            pixels[index] = index % 4 == 3 ? 255 : UInt8((index / 16_000) & 0xC0) | UInt8(noise >> 27)
        }
        guard
            let photo = bitmap.representation(
                using: .jpeg, properties: [.compressionFactor: 0.8])
        else { throw Failure("could not write a photo to measure") }
        return photo
    }

    /// Types the Queries again for `options.profileSeconds`, untimed, while
    /// macOS's `sample` tool records the app every millisecond, and writes its
    /// call graph to `file` with the home folder written as `~`. It comes after
    /// the timed runs, so sampling's own cost is in none of the numbers. A
    /// profile that cannot be taken is noted and left out: it is not one of
    /// the measured numbers.
    private func profileTyping(into file: String) async {
        print(MeasureProgress.profiling(seconds: options.profileSeconds))
        let sampler = Process()
        sampler.executableURL = URL(fileURLWithPath: "/usr/bin/sample")
        sampler.arguments = KeystrokeProfile.sampleArguments(
            pid: getpid(), seconds: options.profileSeconds, file: file)
        sampler.standardOutput = FileHandle.nullDevice
        do {
            try sampler.run()
        } catch {
            print("note: could not start sample (\(error)); no profile was taken")
            return
        }
        defer {
            if sampler.isRunning { sampler.terminate() }
            panel.hide()
        }
        do {
            // sample attaches before it starts recording.
            try await pause(1)
            let end = CACurrentMediaTime() + Double(options.profileSeconds) - 1
            var run = 0
            while CACurrentMediaTime() < end {
                try await typeUntimed(Self.queries[run % Self.queries.count])
                run += 1
            }
            // It writes the call graph once it has looked up the symbols.
            let deadline = CACurrentMediaTime() + 120
            while sampler.isRunning, CACurrentMediaTime() < deadline {
                try await pause(0.2)
            }
        } catch {
            print("note: the profiled typing stopped (\(error)); no profile was taken")
            return
        }
        guard !sampler.isRunning, sampler.terminationStatus == 0,
            let text = try? String(contentsOfFile: file, encoding: .utf8)
        else {
            print("note: sample wrote no profile")
            return
        }
        do {
            try KeystrokeProfile.scrubbed(text, home: NSHomeDirectory())
                .write(toFile: file, atomically: true, encoding: .utf8)
        } catch {
            print("note: could not write the profile to \(file): \(error)")
        }
    }

    /// Shows the panel, types `query` into it a key at a time as the timed runs
    /// do, waiting for each key's frame, and hides it; nothing is timed.
    private func typeUntimed(_ query: String) async throws {
        panel.toggle()
        guard panel.isVisible else { throw Failure("the panel did not show") }
        _ = await frameReady()
        try await pause(0.15)
        var typed = ""
        for character in query {
            guard panel.isVisible else {
                throw Failure("the panel was hidden while typing: something else took the keyboard")
            }
            typed.append(character)
            if try type(character, expecting: typed) {
                _ = await frameReady()
            }
            try await pause(0.08)
        }
        try await pause(0.2)
        panel.hide()
        try await pause(0.3)
    }

    /// Hands `character` to the panel as a key press; true if the search field
    /// then holds `expected`. If this Mac's keyboard layout turned the first
    /// key event into something else, switches to typing straight into the
    /// field's editor, puts `expected` there, and returns false.
    private func type(_ character: Character, expecting expected: String) throws -> Bool {
        let text = String(character)
        if typing == .keyEvents, let code = Self.keyCode(for: character) {
            for kind in [NSEvent.EventType.keyDown, .keyUp] {
                guard
                    let event = NSEvent.keyEvent(
                        with: kind, location: .zero, modifierFlags: [],
                        timestamp: ProcessInfo.processInfo.systemUptime,
                        windowNumber: panel.windowNumber, context: nil, characters: text,
                        charactersIgnoringModifiers: text, isARepeat: false, keyCode: code)
                else { throw Failure("could not make a key event for \(text)") }
                panel.sendEvent(event)
            }
            if controller.model.fieldText == expected { return true }
            print("note: a key event for \"\(text)\" left \"\(controller.model.fieldText)\" in the field; typing into its editor instead")
            typing = .fieldEditor
            guard let editor = editor() else { throw Failure("the search field has no editor") }
            editor.selectAll(nil)
            editor.insertText(expected, replacementRange: editor.selectedRange())
            return false
        }
        guard let editor = editor() else { throw Failure("the search field has no editor") }
        editor.insertText(text, replacementRange: editor.selectedRange())
        guard controller.model.fieldText == expected else {
            throw Failure("typing \"\(text)\" left \"\(controller.model.fieldText)\" in the search field, not \"\(expected)\"")
        }
        return true
    }

    private func editor() -> NSTextView? {
        panel.queryField?.currentEditor() as? NSTextView
    }

    /// When the frame with everything changed so far has been handed to
    /// macOS: run after Core Animation commits the changes made in this turn
    /// of the run loop, SwiftUI's among them.
    private func frameReady() async -> CFTimeInterval {
        await withCheckedContinuation { continuation in
            RunLoop.whenFrameReady { continuation.resume(returning: $0) }
        }
    }

    /// The same, with what the processor had done by then.
    private func frameReadyAndProcessor() async -> (CFTimeInterval, ProcessorCount) {
        await withCheckedContinuation { continuation in
            RunLoop.whenFrameReady { continuation.resume(returning: ($0, ProcessorCount.current())) }
        }
    }

    /// When the screen shows the frame handed over at `after`: the target time
    /// of the first display refresh that starts after it. Nil if the display
    /// does not refresh within a second.
    private func nextRefresh(after: CFTimeInterval) async -> CFTimeInterval? {
        let id = nextWaiter
        nextWaiter += 1
        return await withCheckedContinuation { continuation in
            refreshWaiters[id] = (after, continuation)
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in
                MainActor.assumeIsolated {
                    self?.refreshWaiters.removeValue(forKey: id)?.continuation.resume(returning: nil)
                }
            }
        }
    }

    @objc private func displayRefreshed(_ link: CADisplayLink) {
        let now = CACurrentMediaTime()
        let target = link.targetTimestamp
        for (id, waiter) in refreshWaiters where waiter.after <= now {
            refreshWaiters.removeValue(forKey: id)
            waiter.continuation.resume(returning: target)
        }
    }

    /// The memory in use, and the processor time used while hidden: once as
    /// the app is by default, and once watching the pasteboard as it does when
    /// a clipboard history is kept (reading only its change count, never what
    /// was copied).
    private func idle() async throws {
        try await pause(5)
        var peak = try reading()
        print(MeasureProgress.idle(reading: 1, seconds: options.idleSeconds, watchingClipboard: false))
        let quiet = try await idleReading()
        values["app.idle_processor_ms"] = String(format: "%.1f", quiet.processorMilliseconds)
        values["app.idle_wakeups"] = String(quiet.wakeups)
        if let threads = quiet.threads { values["app.idle_threads"] = threads.value }

        let watcher = ClipboardWatcher(
            pasteboard: ChangeCountOnly(), frontmostApp: { ClipboardSourceApp() }, record: { _ in })
        watcher.start()
        try await pause(2)
        print(MeasureProgress.idle(reading: 2, seconds: options.idleSeconds, watchingClipboard: true))
        let watching = try await idleReading()
        watcher.stop()
        values["app.idle_clipboard_processor_ms"] = String(format: "%.1f", watching.processorMilliseconds)
        values["app.idle_clipboard_wakeups"] = String(watching.wakeups)
        if let threads = watching.threads { values["app.idle_clipboard_threads"] = threads.value }
        values["app.idle_seconds"] = String(options.idleSeconds)

        let after = try reading()
        if after.footprintBytes > peak.footprintBytes { peak = after }
        values["app.memory_footprint_mb"] = String(format: "%.1f", Double(peak.footprintBytes) / 1_048_576)
        values["app.memory_resident_mb"] = String(format: "%.1f", Double(peak.residentBytes) / 1_048_576)
    }

    private func reading() throws -> ProcessUsage {
        guard let usage = ProcessUsage.current() else { throw Failure("macOS would not say what the app uses") }
        return usage
    }

    /// The processor time and wakeups over `idleSeconds` of doing nothing, and
    /// which threads used the time, if macOS would say.
    private func idleReading() async throws -> (
        processorMilliseconds: Double, wakeups: UInt64, threads: ThreadSplit?
    ) {
        let before = try reading()
        let threadsBefore = ThreadUsage.all()
        try await pause(Double(options.idleSeconds))
        let threadsAfter = ThreadUsage.all()
        let after = try reading()
        let milliseconds = (after.processorSeconds - before.processorSeconds) * 1000
        var threads: ThreadSplit?
        if let threadsBefore, let threadsAfter {
            threads = ThreadSplit(before: threadsBefore, after: threadsAfter, processorMilliseconds: milliseconds)
        }
        return (milliseconds, after.wakeups >= before.wakeups ? after.wakeups - before.wakeups : 0, threads)
    }
}

/// What a keystroke spends as it happens, since it was last taken: the time
/// getting icons and how many were asked for, and the time resizing the panel
/// and how many times. `--measure` gives the app icons timed into one of
/// these, and has it time each resize of the panel.
public final class KeystrokeParts {
    struct Taken: Equatable {
        let iconMilliseconds: Double
        let iconsAsked: Int
        let resizeMilliseconds: Double
        let resizes: Int
    }

    private let clock: () -> CFTimeInterval
    private var iconSeconds: CFTimeInterval = 0
    private var iconsAsked = 0
    private var resizeSeconds: CFTimeInterval = 0
    private var resizes = 0
    /// The icon time recorded during the resize being timed, if one is: it is
    /// the icons' time, not the resize's.
    private var iconSecondsInResize: CFTimeInterval?

    public init(clock: @escaping () -> CFTimeInterval = { CACurrentMediaTime() }) {
        self.clock = clock
    }

    public func recordIcon(_ seconds: CFTimeInterval) {
        iconSeconds += seconds
        iconsAsked += 1
        if let during = iconSecondsInResize { iconSecondsInResize = during + seconds }
    }

    /// Runs `resize`, timing it less any icons it asked for along the way,
    /// such as when the panel is drawn at its new size there and then.
    func timeResize(_ resize: () -> Void) {
        let started = clock()
        iconSecondsInResize = 0
        resize()
        let icons = iconSecondsInResize ?? 0
        iconSecondsInResize = nil
        resizeSeconds += max(clock() - started - icons, 0)
        resizes += 1
    }

    /// What was recorded since the last time, which starts again from nothing.
    func take() -> Taken {
        defer {
            iconSeconds = 0
            iconsAsked = 0
            resizeSeconds = 0
            resizes = 0
        }
        return Taken(
            iconMilliseconds: iconSeconds * 1000, iconsAsked: iconsAsked,
            resizeMilliseconds: resizeSeconds * 1000, resizes: resizes)
    }
}

/// The pasteboard as the clipboard history watches it, with only its change
/// count: whatever is copied during the measurement is never read.
private struct ChangeCountOnly: PasteboardReading {
    var changeCount: Int { NSPasteboard.general.changeCount }
    var types: [String] { [] }
    func data(forType type: String) -> [Data] { [] }
    var isAccessDenied: Bool { false }
}
