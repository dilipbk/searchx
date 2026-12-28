import AppKit
import Darwin
import Foundation

// The parts of `--measure` that need no window: what it was asked to do, the
// summaries of what it times, the readings of this process, the folder tree it
// indexes, and the report it writes. See docs/PERFORMANCE.md and
// scripts/measure-macos.sh, which runs it.

/// What `Ferrolight --measure` was asked to do. Everything it writes is inside
/// `workspace`, which scripts/measure-macos.sh makes in the temporary folder
/// and removes afterwards; it never reads or writes the home folder's index,
/// settings or data.
public struct MeasureOptions: Equatable, Sendable {
    /// Why the arguments could not be used.
    public enum Problem: Error, Equatable, CustomStringConvertible {
        case noWorkspace
        case missingValue(String)
        case notANumber(String, String)
        case unknown(String)

        public var description: String {
            switch self {
            case .noWorkspace: return "--workspace FOLDER is needed"
            case .missingValue(let option): return "\(option) needs a value"
            case .notANumber(let option, let value):
                return "\(option) needs a whole number above 0, not \(value)"
            case .unknown(let option): return "unknown option \(option)"
            }
        }
    }

    /// The folder holding the tree indexed (`home`) and the data folder (`data`).
    public var workspace: String
    /// How many files the tree has.
    public var files = 500_000
    /// How many times the panel is shown, each time with a Query typed into it.
    public var runs = 30
    /// How long each idle reading lasts.
    public var idleSeconds = 180
    /// Files of `measure: key=value` lines to put in the report with the app's own.
    public var includes: [String] = []
    /// Where the Markdown report is written; nil prints it only.
    public var report: String?
    /// Where the call graph of an untimed, profiled pass of typing is written;
    /// nil skips that pass.
    public var profile: String?
    /// How long the profiled pass of typing lasts.
    public var profileSeconds = 20
    /// Whether only to write the tree, which the script does in a process of
    /// its own so that writing it leaves nothing in the measured app's memory.
    public var writesTreeOnly = false

    /// The folder tree indexed.
    public var tree: String { workspace + "/home" }
    /// The data folder, holding the settings file and the saved index.
    public var data: String { workspace + "/data" }

    /// Reads the arguments that follow `--measure`.
    public init(arguments: [String]) throws {
        var workspace: String?
        var remaining = arguments[...]
        func value(_ option: String) throws -> String {
            guard let value = remaining.popFirst() else { throw Problem.missingValue(option) }
            return value
        }
        func number(_ option: String) throws -> Int {
            let text = try value(option)
            guard let number = Int(text), number > 0 else {
                throw Problem.notANumber(option, text)
            }
            return number
        }
        self.workspace = ""
        while let option = remaining.popFirst() {
            switch option {
            case "--workspace": workspace = try value(option)
            case "--files": files = try number(option)
            case "--runs": runs = try number(option)
            case "--idle": idleSeconds = try number(option)
            case "--include": includes.append(try value(option))
            case "--report": report = try value(option)
            case "--profile": profile = try value(option)
            case "--profile-seconds": profileSeconds = try number(option)
            case "--write-tree": writesTreeOnly = true
            default: throw Problem.unknown(option)
            }
        }
        guard let workspace, !workspace.isEmpty else { throw Problem.noWorkspace }
        self.workspace = workspace
    }
}

/// The median, 95th percentile and worst of some timings, in milliseconds.
public struct LatencySummary: Equatable, Sendable {
    public let count: Int
    /// The middle timing; the upper middle of an even count, as the speed gate takes it.
    public let median: Double
    /// The timing 95 in 100 are at or under, by nearest rank.
    public let p95: Double
    public let worst: Double

    /// Nil without samples.
    public init?(_ samples: [Double]) {
        guard !samples.isEmpty else { return nil }
        let sorted = samples.sorted()
        count = sorted.count
        median = sorted[sorted.count / 2]
        let rank = Int((0.95 * Double(sorted.count)).rounded(.up))
        p95 = sorted[max(rank, 1) - 1]
        worst = sorted[sorted.count - 1]
    }

    /// The summary as `measure:` values named `name.count`, `name.median` and so on.
    public func values(named name: String) -> [String: String] {
        [
            "\(name).count": String(count),
            "\(name).median": String(format: "%.3f", median),
            "\(name).p95": String(format: "%.3f", p95),
            "\(name).worst": String(format: "%.3f", worst),
        ]
    }
}

/// One timed keystroke and its parts: the core's search for the Query typed,
/// the icons the list asked for as it was drawn, resizing the window to fit
/// the rows, and the rest (updating and drawing the list). Also when the panel
/// had handled the key, which splits the same time another way: handling it,
/// then waiting for its frame.
public struct KeystrokeTiming: Equatable, Sendable {
    public let totalMilliseconds: Double
    public let searchMilliseconds: Double
    public let iconMilliseconds: Double
    public let iconsAsked: Int
    /// Spent inside resizing the window, less any icons fetched meanwhile.
    public let resizeMilliseconds: Double
    /// How many times the window was resized.
    public let resizes: Int
    /// From the key to the panel having handled it: the search field took it,
    /// the core searched, the Results changed and the window was resized.
    public let handledMilliseconds: Double
    /// How much of the whole the main thread was at work: the rest it waited, or another program had the processor.
    public let busyMilliseconds: Double
    /// How fast the processor ran meanwhile, in GHz; 0 if macOS would not say, as in a virtual machine.
    public let gigahertz: Double
    /// The Query once the key was typed.
    public let typed: String
    /// Which time the panel was shown, from 1.
    public let showing: Int

    public init(
        totalMilliseconds: Double, searchMilliseconds: Double, iconMilliseconds: Double, iconsAsked: Int,
        resizeMilliseconds: Double, resizes: Int, handledMilliseconds: Double, busyMilliseconds: Double, gigahertz: Double,
        typed: String, showing: Int
    ) {
        self.totalMilliseconds = totalMilliseconds
        self.searchMilliseconds = searchMilliseconds
        self.iconMilliseconds = iconMilliseconds
        self.iconsAsked = iconsAsked
        self.resizeMilliseconds = resizeMilliseconds
        self.resizes = resizes
        self.handledMilliseconds = handledMilliseconds
        self.busyMilliseconds = busyMilliseconds
        self.gigahertz = gigahertz
        self.typed = typed
        self.showing = showing
    }

    /// What the search, the icons and resizing leave of the whole; never below nothing.
    public var restMilliseconds: Double {
        max(totalMilliseconds - searchMilliseconds - iconMilliseconds - resizeMilliseconds, 0)
    }

    /// From the panel having handled the key until its frame was ready.
    public var afterHandlingMilliseconds: Double {
        max(totalMilliseconds - handledMilliseconds, 0)
    }
}

/// Where the keystrokes' time went: the median of each part, and the average
/// of each over the slowest 1 in 20 keys, which are the ones a missed 95th
/// percentile is about; and the keys that resized the window against the
/// others.
public struct KeystrokeSplit: Equatable, Sendable {
    public struct Part: Equatable, Sendable {
        public let search: Double
        public let icons: Double
        public let iconsAsked: Double
        public let resize: Double
        /// The share of the keys that resized the window, from 0 to 1.
        public let resizedShare: Double
        public let rest: Double
        public let handling: Double
        public let afterHandling: Double
        public let busy: Double
        public let gigahertz: Double
    }

    public let median: Part
    public let slowest: Part
    public let slowCount: Int
    /// The slowest 1 in 20 keys themselves, slowest first: what they have in common says what to fix.
    public let slowKeys: [KeystrokeTiming]
    /// The keys that resized the window, from the key to the frame ready; nil if none did.
    public let resized: LatencySummary?
    /// The keys that did not; nil if every key did.
    public let unresized: LatencySummary?

    /// Nil without keys.
    public init?(_ keys: [KeystrokeTiming]) {
        guard !keys.isEmpty else { return nil }
        func middle(_ numbers: [Double]) -> Double {
            numbers.sorted()[numbers.count / 2]
        }
        func share<Keys: Collection>(_ keys: Keys) -> Double where Keys.Element == KeystrokeTiming {
            Double(keys.filter { $0.resizes > 0 }.count) / Double(keys.count)
        }
        median = Part(
            search: middle(keys.map(\.searchMilliseconds)),
            icons: middle(keys.map(\.iconMilliseconds)),
            iconsAsked: middle(keys.map { Double($0.iconsAsked) }),
            resize: middle(keys.map(\.resizeMilliseconds)),
            resizedShare: share(keys),
            rest: middle(keys.map(\.restMilliseconds)),
            handling: middle(keys.map(\.handledMilliseconds)),
            afterHandling: middle(keys.map(\.afterHandlingMilliseconds)),
            busy: middle(keys.map(\.busyMilliseconds)),
            gigahertz: middle(keys.map(\.gigahertz)))
        slowCount = max(Int((Double(keys.count) / 20).rounded(.up)), 1)
        let slow = keys.sorted { $0.totalMilliseconds > $1.totalMilliseconds }.prefix(slowCount)
        slowKeys = Array(slow)
        func average(_ part: (KeystrokeTiming) -> Double) -> Double {
            slow.map(part).reduce(0, +) / Double(slow.count)
        }
        slowest = Part(
            search: average(\.searchMilliseconds),
            icons: average(\.iconMilliseconds),
            iconsAsked: average { Double($0.iconsAsked) },
            resize: average(\.resizeMilliseconds),
            resizedShare: share(slow),
            rest: average(\.restMilliseconds),
            handling: average(\.handledMilliseconds),
            afterHandling: average(\.afterHandlingMilliseconds),
            busy: average(\.busyMilliseconds),
            gigahertz: average(\.gigahertz))
        resized = LatencySummary(keys.filter { $0.resizes > 0 }.map(\.totalMilliseconds))
        unresized = LatencySummary(keys.filter { $0.resizes == 0 }.map(\.totalMilliseconds))
    }

    /// The split as `measure:` values named `name.median_search_ms` and so on.
    public func values(named name: String) -> [String: String] {
        var values = ["\(name).slow_count": String(slowCount)]
        values["\(name).slow_keys"] = slowKeys.map { key in
            String(
                format: "\"%@\" %.1f ms (showing %ld, %.1f ms handling it, search %.1f ms, icons %.1f ms, resizing %.1f ms, at work %.1f ms at %.2f GHz)",
                key.typed, key.totalMilliseconds, key.showing, key.handledMilliseconds, key.searchMilliseconds,
                key.iconMilliseconds, key.resizeMilliseconds, key.busyMilliseconds, key.gigahertz)
        }.joined(separator: "; ")
        for (prefix, part) in [("median", median), ("slow", slowest)] {
            values["\(name).\(prefix)_search_ms"] = String(format: "%.3f", part.search)
            values["\(name).\(prefix)_icons_ms"] = String(format: "%.3f", part.icons)
            values["\(name).\(prefix)_icons_asked"] = String(format: "%.1f", part.iconsAsked)
            values["\(name).\(prefix)_resize_ms"] = String(format: "%.3f", part.resize)
            values["\(name).\(prefix)_resized_share"] = String(format: "%.3f", part.resizedShare)
            values["\(name).\(prefix)_rest_ms"] = String(format: "%.3f", part.rest)
            values["\(name).\(prefix)_handling_ms"] = String(format: "%.3f", part.handling)
            values["\(name).\(prefix)_after_handling_ms"] = String(format: "%.3f", part.afterHandling)
            values["\(name).\(prefix)_busy_ms"] = String(format: "%.3f", part.busy)
            values["\(name).\(prefix)_ghz"] = String(format: "%.3f", part.gigahertz)
        }
        if let resized { values.merge(resized.values(named: "\(name).resized_ms")) { $1 } }
        if let unresized { values.merge(unresized.values(named: "\(name).unresized_ms")) { $1 } }
        return values
    }
}

/// What this process is using at one moment.
public struct ProcessUsage: Equatable, Sendable {
    /// The memory Activity Monitor shows in its Memory column: the physical
    /// footprint, counting compressed and swapped memory the app owns.
    public let footprintBytes: UInt64
    /// The memory in RAM now, shared pages included.
    public let residentBytes: UInt64
    /// Processor time used since the process started, by every thread, in
    /// user and system mode.
    public let processorSeconds: Double
    /// How many times the process woke a processor from idle, since it started.
    public let wakeups: UInt64

    /// Nil if macOS would not say.
    public static func current() -> ProcessUsage? {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(
            MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
        let memory = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        guard memory == KERN_SUCCESS else { return nil }

        var usage = rusage()
        guard getrusage(RUSAGE_SELF, &usage) == 0 else { return nil }
        func seconds(_ time: timeval) -> Double {
            Double(time.tv_sec) + Double(time.tv_usec) / 1_000_000
        }

        var resources = rusage_info_v4()
        let read = withUnsafeMutablePointer(to: &resources) {
            $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
                proc_pid_rusage(getpid(), RUSAGE_INFO_V4, $0)
            }
        }
        guard read == 0 else { return nil }

        return ProcessUsage(
            footprintBytes: info.phys_footprint, residentBytes: info.resident_size,
            processorSeconds: seconds(usage.ru_utime) + seconds(usage.ru_stime),
            wakeups: resources.ri_pkg_idle_wkups + resources.ri_interrupt_wkups)
    }
}

/// What the processor has done for this process so far.
struct ProcessorCount {
    /// The time the calling thread was at work.
    let threadSeconds: Double
    /// The time every thread was at work, added up.
    let processSeconds: Double
    /// The processor's cycles in that time; 0 where macOS does not count them.
    let cycles: UInt64

    static func current() -> ProcessorCount {
        var resources = rusage_info_v4()
        _ = withUnsafeMutablePointer(to: &resources) {
            $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
                proc_pid_rusage(getpid(), RUSAGE_INFO_V4, $0)
            }
        }
        return ProcessorCount(
            threadSeconds: Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)) / 1e9,
            processSeconds: Double(clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID)) / 1e9,
            cycles: resources.ri_cycles)
    }

    /// The processor's average speed since `earlier`, in GHz; 0 if it did nothing or macOS does not count cycles.
    func gigahertz(since earlier: ProcessorCount) -> Double {
        let seconds = processSeconds - earlier.processSeconds
        guard seconds > 0, cycles > earlier.cycles else { return 0 }
        return Double(cycles - earlier.cycles) / seconds / 1e9
    }
}

/// One thread of this process, and the processor time it has used since it
/// started.
public struct ThreadUsage: Equatable, Sendable {
    /// What the main thread is called, as it names itself nothing.
    public static let mainThread = "main thread"

    /// macOS's id for the thread, never used again while the process runs.
    public let id: UInt64
    /// The name the thread gave itself, `mainThread` for the main thread, or
    /// empty for a thread with none.
    public let name: String
    /// In user and system mode.
    public let processorSeconds: Double

    /// Every thread of this process now; nil if macOS would not say. A thread
    /// that ends while they are read is left out.
    public static func all() -> [ThreadUsage]? {
        var threads: thread_act_array_t?
        var count: mach_msg_type_number_t = 0
        guard task_threads(mach_task_self_, &threads, &count) == KERN_SUCCESS, let threads else { return nil }
        defer {
            for n in 0..<Int(count) { mach_port_deallocate(mach_task_self_, threads[n]) }
            vm_deallocate(
                mach_task_self_, vm_address_t(bitPattern: threads),
                vm_size_t(Int(count) * MemoryLayout<thread_act_t>.stride))
        }
        let main: pthread_t? = pthread_main_np() != 0 ? pthread_self() : nil
        func seconds(_ time: time_value_t) -> Double {
            Double(time.seconds) + Double(time.microseconds) / 1_000_000
        }

        var usages: [ThreadUsage] = []
        for n in 0..<Int(count) {
            let thread = threads[n]
            var identity = thread_identifier_info_data_t()
            var identityCount = mach_msg_type_number_t(
                MemoryLayout<thread_identifier_info_data_t>.size / MemoryLayout<natural_t>.size)
            let identified = withUnsafeMutablePointer(to: &identity) {
                $0.withMemoryRebound(to: integer_t.self, capacity: Int(identityCount)) {
                    thread_info(thread, thread_flavor_t(THREAD_IDENTIFIER_INFO), $0, &identityCount)
                }
            }
            var basic = thread_basic_info_data_t()
            var basicCount = mach_msg_type_number_t(
                MemoryLayout<thread_basic_info_data_t>.size / MemoryLayout<natural_t>.size)
            let timed = withUnsafeMutablePointer(to: &basic) {
                $0.withMemoryRebound(to: integer_t.self, capacity: Int(basicCount)) {
                    thread_info(thread, thread_flavor_t(THREAD_BASIC_INFO), $0, &basicCount)
                }
            }
            guard identified == KERN_SUCCESS, timed == KERN_SUCCESS else { continue }

            var name = ""
            if let pthread = pthread_from_mach_thread_np(thread) {
                if let main, pthread == main {
                    name = mainThread
                } else {
                    // macOS keeps up to 63 bytes of a thread's name.
                    var buffer = [CChar](repeating: 0, count: 64)
                    let read = buffer.withUnsafeMutableBufferPointer { bytes -> String? in
                        pthread_getname_np(pthread, bytes.baseAddress!, bytes.count) == 0
                            ? String(cString: bytes.baseAddress!) : nil
                    }
                    name = read ?? ""
                }
            }
            usages.append(
                ThreadUsage(
                    id: identity.thread_id, name: name,
                    processorSeconds: seconds(basic.user_time) + seconds(basic.system_time)))
        }
        return usages
    }
}

/// Where an idle reading's processor time went: what each thread used during
/// it, most first, to a tenth of a millisecond. Threads with the same name are
/// put together, and so are unnamed ones, counting those that ran; what is left
/// of the process's time was used by threads that ended during the reading.
public struct ThreadSplit: Equatable, Sendable {
    public struct Part: Equatable, Sendable {
        public let name: String
        public let milliseconds: Double
    }

    /// What the time of threads that ended during the reading is called.
    public static let ended = "threads that ended during the reading"

    public let parts: [Part]

    init(parts: [Part]) {
        self.parts = parts
    }

    /// From every thread read at the start of the reading and at its end, and
    /// the process's processor time over it, read just outside them.
    public init(before: [ThreadUsage], after: [ThreadUsage], processorMilliseconds: Double) {
        let started = Dictionary(before.map { ($0.id, $0.processorSeconds) }, uniquingKeysWith: max)
        var groups: [String: (milliseconds: Double, threads: Int)] = [:]
        var counted = 0.0
        for thread in after {
            let milliseconds = max(thread.processorSeconds - (started[thread.id] ?? 0), 0) * 1000
            guard milliseconds > 0 else { continue }
            counted += milliseconds
            let name = thread.name
                .replacingOccurrences(of: ";", with: ",")
                .components(separatedBy: .newlines).joined(separator: " ")
            let group = groups[name, default: (0, 0)]
            groups[name] = (group.milliseconds + milliseconds, group.threads + 1)
        }
        var parts: [Part] = groups.map { name, group in
            let label: String
            if name.isEmpty {
                label = group.threads == 1 ? "1 unnamed thread" : "\(group.threads) unnamed threads"
            } else {
                label = group.threads == 1 ? name : "\(name) (\(group.threads) threads)"
            }
            return Part(name: label, milliseconds: group.milliseconds)
        }
        parts.append(Part(name: Self.ended, milliseconds: processorMilliseconds - counted))
        self.parts = parts
            .map { Part(name: $0.name, milliseconds: ($0.milliseconds * 10).rounded() / 10) }
            .filter { $0.milliseconds >= 0.1 }
            .sorted { ($0.milliseconds, $1.name) > ($1.milliseconds, $0.name) }
    }

    /// "5.0 notify-rs fsevents loop; 1.2 main thread": how `--measure` writes it.
    public var value: String {
        parts.map { String(format: "%.1f ", $0.milliseconds) + $0.name }.joined(separator: "; ")
    }

    /// From its `value`; nil if that is not one.
    public init?(value: String) {
        var parts: [Part] = []
        for entry in value.components(separatedBy: "; ") where !entry.isEmpty {
            guard let space = entry.firstIndex(of: " "), let milliseconds = Double(entry[..<space]) else {
                return nil
            }
            parts.append(Part(name: String(entry[entry.index(after: space)...]), milliseconds: milliseconds))
        }
        self.parts = parts
    }

    /// "notify-rs fsevents loop 5.0 ms, main thread 1.2 ms", as the report says it.
    var text: String {
        guard !parts.isEmpty else { return "no thread used 0.1 ms or more" }
        return parts.map { $0.name + String(format: " %.1f ms", $0.milliseconds) }.joined(separator: ", ")
    }
}

/// What `--measure` prints while it runs: which step it is on, and when a
/// long wait ends, so that a run that is only waiting can be told from one
/// that is stuck, and a stuck one says where.
public enum MeasureProgress {
    public static func showing(runs: Int) -> String {
        "showing the panel and typing a Query into it, \(runs == 1 ? "once" : "\(runs) times")"
    }

    /// Every fifth run and the last; nil for the others.
    public static func shown(run: Int, of runs: Int) -> String? {
        guard run % 5 == 0 || run == runs else { return nil }
        return "  shown \(run) of \(runs) times"
    }

    /// The start of one of the two idle readings, with the clock time it ends.
    public static func idle(
        reading: Int, seconds: Int, watchingClipboard: Bool, from start: Date = Date(),
        in timeZone: TimeZone = .current
    ) -> String {
        let format = DateFormatter()
        format.locale = Locale(identifier: "en_US_POSIX")
        format.timeZone = timeZone
        format.dateFormat = "HH:mm:ss"
        let until = format.string(from: start.addingTimeInterval(TimeInterval(seconds)))
        let how = watchingClipboard ? "hidden and watching the clipboard" : "hidden"
        return "idle reading \(reading) of 2, \(how): \(seconds) s, until \(until)"
    }

    public static func profiling(seconds: Int) -> String {
        "typing again for \(seconds) s, untimed, while sample records where the time goes"
    }
}

/// The untimed pass of typing recorded by macOS's `sample` tool, which needs no
/// permission to record a process of the same user: where the app's time went,
/// as a call graph written beside the report.
public enum KeystrokeProfile {
    /// The arguments for `/usr/bin/sample`: record process `pid` every
    /// millisecond for `seconds`, and write the call graph to `file`.
    public static func sampleArguments(pid: Int32, seconds: Int, file: String) -> [String] {
        [String(pid), String(seconds), "1", "-file", file]
    }

    /// `text` with paths inside `home` written from `~`, so the profile names
    /// no person's folder.
    public static func scrubbed(_ text: String, home: String) -> String {
        text.replacingOccurrences(of: home + "/", with: "~/")
    }
}

/// The folder tree the measurement indexes: empty files with names like a
/// person's ("quarterly report 18342.pdf"), spread over folders nested inside
/// one another. The same arguments always write the same tree.
public enum SyntheticTree {
    public enum Problem: Error, Equatable, CustomStringConvertible {
        /// The folder has something in it already; nothing was written.
        case notEmpty(String)
        case couldNotWrite(String)

        public var description: String {
            switch self {
            case .notEmpty(let path): return "\(path) is not empty; the tree is written only into an empty folder"
            case .couldNotWrite(let path): return "could not write \(path)"
            }
        }
    }

    static let words = [
        "quarterly", "report", "invoice", "budget", "notes", "meeting", "draft", "photo", "plan",
        "design", "summary", "project", "client", "review", "receipt", "contract", "backup",
        "export", "data", "roadmap",
    ]
    static let folderWords = [
        "Documents", "Downloads", "Desktop", "Pictures", "Projects", "work", "personal",
        "archive", "clients", "2024", "2025", "drafts", "shared",
    ]
    static let extensions = ["pdf", "docx", "xlsx", "txt", "md", "png", "jpeg", "csv", "zip", "swift"]
    /// The Queries the measurement types that find apps, not files.
    static let appQueries = ["saf", "term"]

    /// One folder for every ten files, as in a typical home folder.
    public static func defaultFolders(forFiles files: Int) -> Int {
        max(files / 10, 1)
    }

    /// SplitMix64 of `value`: the same number always gives the same result.
    static func mix(_ value: UInt64) -> UInt64 {
        var z = value &+ 0x9E37_79B9_7F4A_7C15
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }

    /// Writes `files` empty files spread over `folders` folders at `root`,
    /// which must be missing or empty. Returns how many of each were written.
    @discardableResult
    public static func write(at root: String, files: Int, folders: Int) throws -> (files: Int, folders: Int) {
        let manager = FileManager.default
        if let inside = try? manager.contentsOfDirectory(atPath: root), !inside.isEmpty {
            throw Problem.notEmpty(root)
        }
        do {
            try manager.createDirectory(atPath: root, withIntermediateDirectories: true)
        } catch {
            throw Problem.couldNotWrite(root)
        }
        // Each folder is inside the root or a random earlier folder, so depths vary.
        var paths: [String] = []
        paths.reserveCapacity(folders)
        for n in 0..<folders {
            let hash = mix(UInt64(n) &+ 0xF0_1DE5)
            let parent = n < 12 ? root : paths[Int(hash % UInt64(n))]
            let word = folderWords[Int((hash >> 20) % UInt64(folderWords.count))]
            let path = "\(parent)/\(word) \(n)"
            guard mkdir(path, 0o755) == 0 else { throw Problem.couldNotWrite(path) }
            paths.append(path)
        }
        // File n goes in folder n % folders; each folder's files are written on
        // whichever processor is free.
        let failed = UnsafeMutablePointer<Int>.allocate(capacity: 1)
        failed.initialize(to: -1)
        defer { failed.deallocate() }
        let lock = NSLock()
        let folderPaths = paths
        DispatchQueue.concurrentPerform(iterations: folders) { folder in
            for n in stride(from: folder, to: files, by: folders) {
                let path = "\(folderPaths[folder])/\(fileName(n))"
                let descriptor = open(path, O_WRONLY | O_CREAT | O_EXCL, 0o644)
                if descriptor < 0 {
                    lock.lock()
                    failed.pointee = n
                    lock.unlock()
                    return
                }
                close(descriptor)
            }
        }
        if failed.pointee >= 0 {
            throw Problem.couldNotWrite(fileName(failed.pointee))
        }
        return (files, folders)
    }

    /// Something for the Preview to show of a file of `type`: more text than the
    /// core reads, or an image of a photo's size. Nil for a type left empty.
    static func contents(ofType type: String) -> Data? {
        switch type {
        case "swift":
            let line = "let total = items.map(\"price\", 12)  // a line of code as long as those a person writes\n"
            return Data(String(repeating: line, count: 400).utf8)
        case "txt", "md", "csv":
            let line = "A line of text as long as those in a file a person would keep, 0123456789.\n"
            return Data(String(repeating: line, count: 400).utf8)
        case "png", "jpeg":
            let bitmap = NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 3000, pixelsHigh: 2000, bitsPerSample: 8,
                samplesPerPixel: 3, hasAlpha: false, isPlanar: false, colorSpaceName: .deviceRGB,
                bytesPerRow: 0, bitsPerPixel: 0)
            guard let bitmap, let pixels = bitmap.bitmapData else { return nil }
            for n in 0..<(bitmap.bytesPerRow * bitmap.pixelsHigh) {
                pixels[n] = UInt8(truncatingIfNeeded: n / 997)
            }
            return bitmap.representation(using: type == "png" ? .png : .jpeg, properties: [:])
        default: return nil
        }
    }

    /// The name of file `n`: "quarterly report 18342.pdf". The number keeps every name unique.
    static func fileName(_ n: Int) -> String {
        let hash = mix(UInt64(n))
        let first = words[Int(hash % UInt64(words.count))]
        let second = words[Int((hash >> 16) % UInt64(words.count))]
        let ext = extensions[Int((hash >> 32) % UInt64(extensions.count))]
        return "\(first) \(second) \(n).\(ext)"
    }
}

/// The report scripts/measure-macos.sh writes: the Mac, the commit, and each
/// number beside its target in docs/FEATURES.md, as a Markdown table. It is
/// built from `measure: key=value` values, the app's own and those the script
/// gathers (the Mac, the commit, and the search core's tests).
public struct PerformanceReport {
    /// Whether a number meets its target.
    public enum Met: Equatable, Sendable {
        case yes, no
        /// The run was not one the target is about, such as a smaller index.
        case notApplicable
        case notMeasured
        /// Shown for context, with no target of its own.
        case notATarget

        var text: String {
            switch self {
            case .yes: return "yes"
            case .no: return "**no**"
            case .notApplicable: return "n/a"
            case .notMeasured: return "not measured"
            case .notATarget: return "—"
            }
        }
    }

    public struct Row: Equatable, Sendable {
        public let what: String
        public let target: String
        public let result: String
        public let met: Met
    }

    public static let searchCore = "Search core: a Query over 1,000,000 file names"
    public static let hotkey = "Hotkey to window visible"
    public static let keystroke = "Keystroke to Results updated (frame ready)"
    public static let keystrokeOnScreen = "Keystroke to Results on screen (at the next refresh)"
    public static let keystrokeWithPreview =
        "Keystroke to Results updated, Preview on (frame ready)"
    public static let memory = "Memory with a 500,000-file index"
    public static let idle = "Processor use while hidden"
    public static let idleWithClipboard = "Processor use while hidden, clipboard history on"
    /// Every row, in order.
    public static let measures = [
        searchCore, hotkey, keystroke, keystrokeOnScreen, keystrokeWithPreview, memory, idle,
        idleWithClipboard,
    ]

    /// The idle targets' bound: under one thousandth of one processor core is
    /// taken as no processor use.
    static let idleShare = 0.001

    public let values: [String: String]

    public init(values: [String: String]) {
        self.values = values
    }

    /// The `measure: key=value` lines in `text`, wherever they are; other lines are left out.
    public static func measureLines(in text: String) -> [String: String] {
        var values: [String: String] = [:]
        for line in text.split(whereSeparator: \.isNewline) {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            guard trimmed.hasPrefix("measure: ") else { continue }
            let pair = trimmed.dropFirst("measure: ".count)
            guard let equals = pair.firstIndex(of: "=") else { continue }
            let key = pair[..<equals].trimmingCharacters(in: .whitespaces)
            guard !key.isEmpty else { continue }
            values[key] = String(pair[pair.index(after: equals)...])
        }
        return values
    }

    private func number(_ key: String) -> Double? {
        values[key].flatMap(Double.init)
    }

    /// "500,000": thousands grouped with commas, whatever this Mac's region.
    static func grouped(_ number: Int) -> String {
        let digits = String(number.magnitude)
        var out = ""
        for (n, digit) in digits.enumerated() {
            if n > 0, (digits.count - n) % 3 == 0 { out.append(",") }
            out.append(digit)
        }
        return number < 0 ? "-" + out : out
    }

    private func latencyRow(_ what: String, key: String, target: Double?) -> Row {
        let targetText = target.map { "within \(Int($0)) ms" } ?? "none; shown for context"
        guard let median = number(key + ".median"), let p95 = number(key + ".p95"),
            let worst = number(key + ".worst")
        else {
            return Row(what: what, target: targetText, result: "not measured", met: .notMeasured)
        }
        let count = values[key + ".count"].map { " (\($0) times)" } ?? ""
        let result = String(format: "median %.1f ms, 95%% %.1f ms, worst %.1f ms", median, p95, worst) + count
        guard let target else {
            return Row(what: what, target: targetText, result: result, met: .notATarget)
        }
        return Row(what: what, target: targetText, result: result, met: p95 <= target ? .yes : .no)
    }

    private func idleRow(_ what: String, key: String) -> Row {
        let target = "none (under 0.1% of one core)"
        guard let seconds = number("app.idle_seconds"), seconds > 0,
            let milliseconds = number(key + "_processor_ms")
        else {
            return Row(what: what, target: target, result: "not measured", met: .notMeasured)
        }
        let share = milliseconds / (seconds * 1000)
        var result = String(
            format: "%.3f%% of one core (%.0f ms in %.0f s)", share * 100, milliseconds, seconds)
        if let wakeups = number(key + "_wakeups") {
            result += String(format: ", %.2f wakeups a second", wakeups / seconds)
        }
        return Row(what: what, target: target, result: result, met: share < Self.idleShare ? .yes : .no)
    }

    /// One row for each of `measures`.
    public var rows: [Row] {
        var rows: [Row] = []

        let coreTarget = "under 10 ms"
        if let median = number("speed_gate.slowest_median_ms") {
            var result = String(format: "slowest Query's median %.2f ms", median)
            if let run = number("speed_gate.slowest_run_ms") {
                result += String(format: ", slowest single run %.2f ms", run)
            }
            rows.append(Row(what: Self.searchCore, target: coreTarget, result: result, met: median < 10 ? .yes : .no))
        } else {
            rows.append(Row(what: Self.searchCore, target: coreTarget, result: "not measured", met: .notMeasured))
        }

        rows.append(latencyRow(Self.hotkey, key: "app.hotkey_screen_ms", target: 50))
        rows.append(latencyRow(Self.keystroke, key: "app.keystroke_frame_ms", target: 16))
        rows.append(latencyRow(Self.keystrokeOnScreen, key: "app.keystroke_screen_ms", target: nil))
        rows.append(
            latencyRow(
                Self.keystrokeWithPreview, key: "app.preview_keystroke_frame_ms", target: 16))

        let memoryTarget = "under 150 MB"
        if let megabytes = number("app.memory_footprint_mb"), let files = number("app.index_files") {
            let result = String(format: "%.1f MB with ", megabytes) + Self.grouped(Int(files)) + " files"
            let met: Met = files < 500_000 ? .notApplicable : (megabytes < 150 ? .yes : .no)
            rows.append(Row(what: Self.memory, target: memoryTarget, result: result, met: met))
        } else {
            rows.append(Row(what: Self.memory, target: memoryTarget, result: "not measured", met: .notMeasured))
        }

        rows.append(idleRow(Self.idle, key: "app.idle"))
        rows.append(idleRow(Self.idleWithClipboard, key: "app.idle_clipboard"))
        return rows
    }

    /// The Mac on one line: "MacBook Air (Mac14,2), Apple M2, 16 GB, macOS 15.1 (24B83)".
    var mac: String {
        var parts: [String] = []
        let model = values["machine.model_name"] ?? "Unknown Mac"
        parts.append(values["machine.model_id"].map { "\(model) (\($0))" } ?? model)
        if let chip = values["machine.chip"] { parts.append(chip) }
        if let memory = values["machine.memory"] { parts.append(memory) }
        if let macos = values["machine.macos"] { parts.append("macOS \(macos)") }
        return parts.joined(separator: ", ")
    }

    /// Lines about how the numbers were got, under the table.
    private var details: [String] {
        var lines: [String] = []
        if let files = number("app.index_files"), let seconds = number("app.index_seconds") {
            let folders = number("app.index_folders").map { " and " + Self.grouped(Int($0)) + " folders" } ?? ""
            lines.append(
                "Index: " + Self.grouped(Int(files)) + " files\(folders) read from scratch in "
                    + String(format: "%.1f s", seconds) + ".")
        }
        if let resident = number("app.memory_resident_mb") {
            lines.append(String(format: "Memory in RAM (resident, shared pages included): %.1f MB.", resident))
        }
        if let frame = number("app.hotkey_frame_ms.median") {
            var line = String(format: "Hotkey to window's first frame ready: median %.1f ms", frame)
            if let macos = number("app.hotkey_macos_ms.median") {
                line += String(format: "; to macOS reporting the window visible: median %.1f ms", macos)
            }
            lines.append(line + ".")
        }
        lines.append(contentsOf: keystrokeSplit)
        if let on = number("app.preview_keystroke_frame_ms.p95"),
            let off = number("app.keystroke_frame_ms.p95")
        {
            lines.append(
                String(
                    format: "The Preview's cost, 95th percentile of keystrokes: %.1f ms with it on, %.1f ms with it off, in the same run.",
                    on, off))
        }
        if let median = number("app.preview_draw_ms.median"),
            let p95 = number("app.preview_draw_ms.p95"),
            let worst = number("app.preview_draw_ms.worst"),
            let count = number("app.preview_draw_ms.count")
        {
            lines.append(
                String(
                    format: "Drawing what the Preview loaded, after the keystroke's own frame: median %.1f ms, 95%% %.1f ms, worst %.1f ms (%.0f texts and pictures).",
                    median, p95, worst, count))
        }
        if let on = number("app.copies_preview_arrow_frame_ms.p95"),
            let off = number("app.copies_arrow_frame_ms.p95"),
            let median = number("app.copies_preview_draw_ms.median"),
            let worst = number("app.copies_preview_draw_ms.worst")
        {
            lines.append(
                String(
                    format: "The Preview's cost in the clipboard history, 95th percentile of the down arrow over long texts and photos: %.1f ms with it on, %.1f ms with it off, in the same run; drawing each once it is read: median %.1f ms, worst %.1f ms.",
                    on, off, median, worst))
        }
        let kinds = ["text", "code", "color", "image"].compactMap { kind -> String? in
            guard let on = number("app.copies_preview_arrow_\(kind)_ms.median"),
                let slowOn = number("app.copies_preview_arrow_\(kind)_ms.p95"),
                let off = number("app.copies_arrow_\(kind)_ms.median"),
                let slowOff = number("app.copies_arrow_\(kind)_ms.p95")
            else { return nil }
            return String(
                format: "%@ %.1f and %.1f ms with it on, %.1f and %.1f ms with it off",
                kind, on, slowOn, off, slowOff)
        }
        if !kinds.isEmpty {
            lines.append(
                "That down arrow by what it lands on, median and 95th percentile: "
                    + kinds.joined(separator: "; ") + ".")
        }
        for (key, when) in [
            ("app.idle_threads", "while hidden"),
            ("app.idle_clipboard_threads", "while hidden with clipboard history on"),
        ] {
            if let split = values[key].flatMap(ThreadSplit.init(value:)) {
                lines.append("Processor time \(when), by thread: \(split.text).")
            }
        }
        if let hz = values["app.display_hz"] {
            lines.append("Display refresh: \(hz) Hz.")
        }
        if let typing = values["app.typing"] {
            lines.append("Typing: \(typing).")
        }
        if let first = number("crawl.first_index_s") {
            var line = String(format: "Reading a real tree of %@ files (crawl test): %.1f s from scratch",
                Self.grouped(Int(number("crawl.files") ?? 0)), first)
            if let warm = number("crawl.warm_index_s") { line += String(format: ", %.1f s again with the tree cached", warm) }
            if let load = number("crawl.load_s") { line += String(format: ", %.2f s to load the saved index", load) }
            if let bytes = number("crawl.bytes_per_file") { line += String(format: "; %.0f bytes a file", bytes) }
            lines.append(line + ".")
        }
        if let bytes = number("speed_gate.bytes_per_file") {
            lines.append(String(format: "Search core's index (speed gate): %.0f bytes a file.", bytes))
        }
        return lines
    }

    /// Where a keystroke's time went, as lines; none if it was not measured.
    private var keystrokeSplit: [String] {
        let name = "app.keystroke_split"
        guard let count = values["\(name).slow_count"] else { return [] }
        var lines: [String] = []
        func part(_ prefix: String) -> String? {
            guard let search = number("\(name).\(prefix)_search_ms"),
                let icons = number("\(name).\(prefix)_icons_ms"),
                let asked = number("\(name).\(prefix)_icons_asked"),
                let resize = number("\(name).\(prefix)_resize_ms"),
                let share = number("\(name).\(prefix)_resized_share"),
                let rest = number("\(name).\(prefix)_rest_ms")
            else { return nil }
            return String(
                format: "search %.1f ms, icons %.1f ms (%.0f asked for), resizing the window %.1f ms (on %.0f%% of keys), the rest %.1f ms",
                search, icons, asked, resize, share * 100, rest)
        }
        if let median = part("median"), let slow = part("slow") {
            lines.append(
                "Where a keystroke's time went, median of each part: \(median);"
                    + " on average over the slowest 1 in 20 keys (\(count)): \(slow).")
        }
        if let handling = number("\(name).median_handling_ms"),
            let after = number("\(name).median_after_handling_ms"),
            let slowHandling = number("\(name).slow_handling_ms"),
            let slowAfter = number("\(name).slow_after_handling_ms")
        {
            lines.append(
                String(
                    format: "Before and after the panel handled a key, median: %.1f ms handling it, %.1f ms more until its frame was ready;"
                        + " on average over the slowest 1 in 20 keys: %.1f ms and %.1f ms.",
                    handling, after, slowHandling, slowAfter))
        }
        if let busy = number("\(name).median_busy_ms"), let speed = number("\(name).median_ghz"),
            let slowBusy = number("\(name).slow_busy_ms"), let slowSpeed = number("\(name).slow_ghz")
        {
            lines.append(
                String(
                    format: "The main thread at work on a key, median: %.1f ms, with the processor at %.2f GHz;"
                        + " on average over the slowest 1 in 20 keys: %.1f ms at %.2f GHz.",
                    busy, speed, slowBusy, slowSpeed))
        }
        func summary(_ which: String) -> (count: Int, text: String)? {
            guard let count = number("\(name).\(which)_ms.count"),
                let median = number("\(name).\(which)_ms.median"),
                let p95 = number("\(name).\(which)_ms.p95")
            else { return nil }
            return (Int(count), String(format: "median %.1f ms, 95th percentile %.1f ms", median, p95))
        }
        switch (summary("resized"), summary("unresized")) {
        case let (resized?, unresized?):
            lines.append(
                "Keys that resized the window (\(resized.count) of \(resized.count + unresized.count)):"
                    + " \(resized.text) to the frame ready; the others: \(unresized.text).")
        case let (resized?, nil):
            lines.append("Every key resized the window: \(resized.text) to the frame ready.")
        case (nil, _?):
            lines.append("No key resized the window.")
        case (nil, nil):
            break
        }
        for (split, preview) in [(name, "off"), ("app.preview_keystroke_split", "on")] {
            if let keys = values["\(split).slow_keys"] {
                lines.append("The slowest 1 in 20 keys with the Preview \(preview), by the Query once typed: \(keys).")
            }
        }
        return lines
    }

    /// The report as Markdown, ready to paste into docs/PERFORMANCE.md.
    public func markdown() -> String {
        var lines: [String] = []
        lines.append("### \(values["machine.model_name"] ?? "Mac"), \(values["run.date"] ?? "")")
        lines.append("")
        lines.append("- Mac: \(mac)")
        var commit = values["run.commit"] ?? "unknown"
        if values["run.dirty"] == "true" { commit += ", with uncommitted changes" }
        lines.append("- Ferrolight: commit \(commit)")
        var how = "- Measured with `scripts/measure-macos.sh`"
        if let runs = values["app.runs"] { how += ": the panel shown \(runs) times with the Preview off and as often with it on" }
        if let idle = values["app.idle_seconds"] { how += ", \(idle) s for each idle reading" }
        lines.append(how)
        if values["run.mode"] == "quick" {
            lines.append(
                "- Quick run (a smaller tree and fewer runs), made to check the measurement works; not for publishing.")
        }
        lines.append("")
        lines.append("| What | Target | Result | Met |")
        lines.append("| --- | --- | --- | --- |")
        for row in rows {
            lines.append("| \(row.what) | \(row.target) | \(row.result) | \(row.met.text) |")
        }
        let details = self.details
        if !details.isEmpty {
            lines.append("")
            lines.append(contentsOf: details.map { "- \($0)" })
        }
        return lines.joined(separator: "\n") + "\n"
    }
}
