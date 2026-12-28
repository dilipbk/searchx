import AppKit
import Carbon.HIToolbox
import Foundation
import XCTest

@testable import FerrolightKit

/// The pieces `--measure` is made of that need no window: its options, the
/// summaries of what it times, the readings of this process, the folder tree
/// it indexes and the report it writes. The run itself is checked by CI
/// running scripts/measure-macos.sh --quick.
final class MeasureOptionsTests: XCTestCase {
    func testDefaultsToTheFullMeasurement() throws {
        let options = try MeasureOptions(arguments: ["--workspace", "/tmp/w"])
        XCTAssertEqual(options.workspace, "/tmp/w")
        XCTAssertEqual(options.files, 500_000)
        XCTAssertEqual(options.runs, 30)
        XCTAssertEqual(options.idleSeconds, 180)
        XCTAssertFalse(options.writesTreeOnly)
        XCTAssertEqual(options.includes, [])
        XCTAssertNil(options.report)
        XCTAssertNil(options.profile)
        XCTAssertEqual(options.profileSeconds, 20)
    }

    func testReadsEveryOption() throws {
        let options = try MeasureOptions(arguments: [
            "--workspace", "/tmp/w", "--files", "20000", "--runs", "5", "--idle", "10",
            "--include", "/tmp/a.txt", "--include", "/tmp/b.txt", "--report", "/tmp/r.md",
            "--profile", "/tmp/p.txt", "--profile-seconds", "8", "--write-tree",
        ])
        XCTAssertEqual(options.files, 20_000)
        XCTAssertEqual(options.runs, 5)
        XCTAssertEqual(options.idleSeconds, 10)
        XCTAssertEqual(options.includes, ["/tmp/a.txt", "/tmp/b.txt"])
        XCTAssertEqual(options.report, "/tmp/r.md")
        XCTAssertEqual(options.profile, "/tmp/p.txt")
        XCTAssertEqual(options.profileSeconds, 8)
        XCTAssertTrue(options.writesTreeOnly)
    }

    func testTheTreeAndTheDataAreInsideTheWorkspace() throws {
        let options = try MeasureOptions(arguments: ["--workspace", "/tmp/w"])
        XCTAssertEqual(options.tree, "/tmp/w/home")
        XCTAssertEqual(options.data, "/tmp/w/data")
    }

    func testNeedsAWorkspace() {
        XCTAssertThrowsError(try MeasureOptions(arguments: ["--files", "10"])) {
            XCTAssertEqual($0 as? MeasureOptions.Problem, .noWorkspace)
        }
    }

    func testRefusesANumberThatIsNotOne() {
        XCTAssertThrowsError(try MeasureOptions(arguments: ["--workspace", "/w", "--files", "many"])) {
            XCTAssertEqual($0 as? MeasureOptions.Problem, .notANumber("--files", "many"))
        }
        XCTAssertThrowsError(try MeasureOptions(arguments: ["--workspace", "/w", "--runs", "0"])) {
            XCTAssertEqual($0 as? MeasureOptions.Problem, .notANumber("--runs", "0"))
        }
    }

    func testRefusesAnOptionItDoesNotKnow() {
        XCTAssertThrowsError(try MeasureOptions(arguments: ["--workspace", "/w", "--fast"])) {
            XCTAssertEqual($0 as? MeasureOptions.Problem, .unknown("--fast"))
        }
    }

    func testRefusesAnOptionWithoutItsValue() {
        XCTAssertThrowsError(try MeasureOptions(arguments: ["--workspace", "/w", "--runs"])) {
            XCTAssertEqual($0 as? MeasureOptions.Problem, .missingValue("--runs"))
        }
    }
}

final class LatencySummaryTests: XCTestCase {
    func testIsNothingWithoutSamples() {
        XCTAssertNil(LatencySummary([]))
    }

    func testTakesTheMiddleSampleAsTheMedianAndTheLargestAsTheWorst() throws {
        let summary = try XCTUnwrap(LatencySummary([5, 1, 3]))
        XCTAssertEqual(summary.count, 3)
        XCTAssertEqual(summary.median, 3)
        XCTAssertEqual(summary.worst, 5)
    }

    func testTakesTheUpperMiddleOfAnEvenCountAsTheSpeedGateDoes() throws {
        XCTAssertEqual(try XCTUnwrap(LatencySummary([4, 1, 3, 2])).median, 3)
    }

    func testTakesThe95thPercentileByNearestRank() throws {
        XCTAssertEqual(try XCTUnwrap(LatencySummary((1...20).map(Double.init))).p95, 19)
        XCTAssertEqual(try XCTUnwrap(LatencySummary((1...100).map(Double.init))).p95, 95)
        XCTAssertEqual(try XCTUnwrap(LatencySummary([7])).p95, 7)
    }

    func testWritesItselfAsMeasureValues() throws {
        let summary = try XCTUnwrap(LatencySummary([1, 2, 3]))
        XCTAssertEqual(
            summary.values(named: "app.x_ms"),
            [
                "app.x_ms.count": "3", "app.x_ms.median": "2.000", "app.x_ms.p95": "3.000",
                "app.x_ms.worst": "3.000",
            ])
    }
}

/// Keeps this thread busy until it has used `seconds` of processor time, however
/// long a busy Mac takes to give it that.
private func useProcessor(seconds: Double) {
    let end = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) + UInt64(seconds * 1e9)
    while clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) < end {}
}

final class ProcessUsageTests: XCTestCase {
    func testReadsThisProcess() throws {
        let usage = try XCTUnwrap(ProcessUsage.current())
        XCTAssertGreaterThan(usage.footprintBytes, 0)
        XCTAssertGreaterThan(usage.residentBytes, 0)
        XCTAssertGreaterThan(usage.processorSeconds, 0)
    }

    func testCountsProcessorTimeSpent() throws {
        let before = try XCTUnwrap(ProcessUsage.current())
        useProcessor(seconds: 0.2)
        let after = try XCTUnwrap(ProcessUsage.current())
        XCTAssertGreaterThan(after.processorSeconds - before.processorSeconds, 0.15)
    }

    func testCountsMemoryWritten() throws {
        let before = try XCTUnwrap(ProcessUsage.current())
        let size = 64 << 20
        let block = UnsafeMutableRawPointer.allocate(byteCount: size, alignment: 16384)
        defer { block.deallocate() }
        // Writing every page makes it count, as Activity Monitor counts it.
        for offset in stride(from: 0, to: size, by: 4096) {
            block.storeBytes(of: UInt8(truncatingIfNeeded: offset), toByteOffset: offset, as: UInt8.self)
        }
        let after = try XCTUnwrap(ProcessUsage.current())
        XCTAssertGreaterThan(Int64(after.footprintBytes) - Int64(before.footprintBytes), 32 << 20)
    }
}

final class ThreadUsageTests: XCTestCase {
    func testNamesEachThreadAndCountsItsProcessorTime() throws {
        let spun = DispatchSemaphore(value: 0)
        let done = DispatchSemaphore(value: 0)
        let spinner = Thread {
            pthread_setname_np("ferrolight-test-spinner")
            useProcessor(seconds: 0.2)
            spun.signal()
            done.wait()
        }
        spinner.start()
        spun.wait()
        defer { done.signal() }

        let threads = try XCTUnwrap(ThreadUsage.all())
        let spinning = try XCTUnwrap(threads.first { $0.name == "ferrolight-test-spinner" })
        XCTAssertGreaterThan(spinning.processorSeconds, 0.15)
        XCTAssertEqual(Set(threads.map(\.id)).count, threads.count, "each thread once")
    }

    func testNamesTheMainThread() throws {
        XCTAssertTrue(Thread.isMainThread)
        let threads = try XCTUnwrap(ThreadUsage.all())
        XCTAssertEqual(threads.filter { $0.name == ThreadUsage.mainThread }.count, 1)
    }
}

/// Where an idle reading's processor time went, thread by thread.
final class ThreadSplitTests: XCTestCase {
    private func thread(_ id: UInt64, _ name: String, _ seconds: Double) -> ThreadUsage {
        ThreadUsage(id: id, name: name, processorSeconds: seconds)
    }

    private func part(_ name: String, _ milliseconds: Double) -> ThreadSplit.Part {
        ThreadSplit.Part(name: name, milliseconds: milliseconds)
    }

    func testGivesEachThreadTheTimeItUsedDuringTheReadingMostFirst() {
        let split = ThreadSplit(
            before: [thread(1, "main thread", 1.0), thread(2, "ferrolight-index", 2.0)],
            after: [thread(1, "main thread", 1.0012), thread(2, "ferrolight-index", 2.0400)],
            processorMilliseconds: 41.2)
        XCTAssertEqual(split.parts, [part("ferrolight-index", 40.0), part("main thread", 1.2)])
    }

    func testCountsAThreadThatStartedDuringTheReadingFromItsStart() {
        let split = ThreadSplit(
            before: [thread(1, "main thread", 1.0)],
            after: [thread(1, "main thread", 1.0), thread(7, "com.apple.NSEventThread", 0.005)],
            processorMilliseconds: 5)
        XCTAssertEqual(split.parts, [part("com.apple.NSEventThread", 5.0)])
    }

    func testPutsWhatThreadsThatEndedUsedTogether() {
        let split = ThreadSplit(
            before: [thread(1, "main thread", 1.0), thread(3, "", 4.0)],
            after: [thread(1, "main thread", 1.002)],
            processorMilliseconds: 11)
        XCTAssertEqual(split.parts, [part(ThreadSplit.ended, 9.0), part("main thread", 2.0)])
    }

    func testLeavesOutTimeTheTwoReadingsDisagreeOn() {
        // The process's time is read just outside the threads', so the two can
        // differ by a little that no thread's ending explains.
        let split = ThreadSplit(
            before: [thread(1, "main thread", 1.0)], after: [thread(1, "main thread", 1.003)],
            processorMilliseconds: 2.96)
        XCTAssertEqual(split.parts, [part("main thread", 3.0)])
    }

    func testPutsThreadsWithTheSameNameTogether() {
        let split = ThreadSplit(
            before: [],
            after: [thread(4, "caulk.messenger.shared:17", 0.001), thread(5, "caulk.messenger.shared:17", 0.002)],
            processorMilliseconds: 3)
        XCTAssertEqual(split.parts, [part("caulk.messenger.shared:17 (2 threads)", 3.0)])
    }

    func testPutsUnnamedThreadsTogetherAndCountsOnlyThoseThatRan() {
        let split = ThreadSplit(
            before: [thread(4, "", 1.0), thread(5, "", 1.0), thread(6, "", 1.0)],
            after: [thread(4, "", 1.001), thread(5, "", 1.0025), thread(6, "", 1.0)],
            processorMilliseconds: 3.5)
        XCTAssertEqual(split.parts, [part("2 unnamed threads", 3.5)])
        let one = ThreadSplit(before: [], after: [thread(4, "", 0.001)], processorMilliseconds: 1)
        XCTAssertEqual(one.parts, [part("1 unnamed thread", 1.0)])
    }

    func testLeavesOutThreadsWhoseTimeRoundsToNothing() {
        let split = ThreadSplit(
            before: [thread(1, "main thread", 1.0), thread(2, "ferrolight-index", 2.0)],
            after: [thread(1, "main thread", 1.00004), thread(2, "ferrolight-index", 2.0)],
            processorMilliseconds: 0.04)
        XCTAssertEqual(split.parts, [])
    }

    func testWritesItselfAsOneMeasureValueAndReadsItBack() throws {
        let split = ThreadSplit(
            before: [thread(1, "main thread", 1.0)],
            after: [thread(1, "main thread", 1.0012), thread(2, "notify-rs fsevents loop", 0.005)],
            processorMilliseconds: 8.2)
        XCTAssertEqual(
            split.value, "5.0 notify-rs fsevents loop; 2.0 \(ThreadSplit.ended); 1.2 main thread")
        XCTAssertEqual(ThreadSplit(value: split.value), split)
        XCTAssertEqual(ThreadSplit(value: ""), ThreadSplit(parts: []))
        XCTAssertNil(ThreadSplit(value: "main thread 5.0"))
    }

    func testKeepsAThreadsNameFromBreakingTheValue() {
        let split = ThreadSplit(before: [], after: [thread(1, "odd; name\nhere", 0.001)], processorMilliseconds: 1)
        XCTAssertEqual(split.value, "1.0 odd, name here")
    }
}

final class SyntheticTreeTests: XCTestCase {
    /// Every file and folder under `root`, relative to it, sorted.
    private func contents(of root: String) throws -> (files: [String], folders: [String]) {
        var files: [String] = []
        var folders: [String] = []
        let enumerator = try XCTUnwrap(FileManager.default.enumerator(atPath: root))
        while let relative = enumerator.nextObject() as? String {
            var isFolder: ObjCBool = false
            FileManager.default.fileExists(atPath: root + "/" + relative, isDirectory: &isFolder)
            if isFolder.boolValue { folders.append(relative) } else { files.append(relative) }
        }
        return (files.sorted(), folders.sorted())
    }

    func testWritesTheFilesAndFoldersAskedFor() throws {
        let temp = try TempFolder("tree")
        let root = temp.at("home")
        let written = try SyntheticTree.write(at: root, files: 500, folders: 50)
        XCTAssertEqual(written.files, 500)
        XCTAssertEqual(written.folders, 50)
        let found = try contents(of: root)
        XCTAssertEqual(found.files.count, 500)
        XCTAssertEqual(found.folders.count, 50)
    }

    func testWritesTheSameTreeEachTime() throws {
        let first = try TempFolder("tree-a")
        let second = try TempFolder("tree-b")
        try SyntheticTree.write(at: first.at("home"), files: 300, folders: 30)
        try SyntheticTree.write(at: second.at("home"), files: 300, folders: 30)
        let a = try contents(of: first.at("home"))
        let b = try contents(of: second.at("home"))
        XCTAssertEqual(a.files, b.files)
        XCTAssertEqual(a.folders, b.folders)
    }

    func testNamesFilesAsAPersonMight() throws {
        let temp = try TempFolder("tree-names")
        try SyntheticTree.write(at: temp.at("home"), files: 400, folders: 40)
        let names = try contents(of: temp.at("home")).files.map { ($0 as NSString).lastPathComponent }
        for name in names {
            XCTAssertTrue(
                SyntheticTree.extensions.contains((name as NSString).pathExtension), name)
            XCTAssertFalse(name.hasPrefix("."), name)
        }
        // Each word of the typed Queries starts some file's name.
        for query in PerformanceMeasurement.queries where !SyntheticTree.appQueries.contains(query) {
            let word = String(query.split(separator: " ")[0])
            XCTAssertTrue(names.contains { $0.hasPrefix(word) }, "no file starts with \(word)")
        }
    }

    func testHasOneFolderForEveryTenFilesUnlessAskedOtherwise() {
        XCTAssertEqual(SyntheticTree.defaultFolders(forFiles: 500_000), 50_000)
        XCTAssertEqual(SyntheticTree.defaultFolders(forFiles: 5), 1)
    }

    func testNeverWritesIntoAFolderThatHasSomethingInIt() throws {
        let temp = try TempFolder("tree-busy")
        try temp.file("home/keep.txt")
        XCTAssertThrowsError(try SyntheticTree.write(at: temp.at("home"), files: 10, folders: 2)) {
            XCTAssertEqual($0 as? SyntheticTree.Problem, .notEmpty(temp.at("home")))
        }
        XCTAssertEqual(try contents(of: temp.at("home")).files, ["keep.txt"])
    }
}

final class TypedKeyTests: XCTestCase {
    func testTypesLettersDigitsAndSpaceWithTheirKeys() {
        XCTAssertEqual(PerformanceMeasurement.keyCode(for: "r"), UInt16(kVK_ANSI_R))
        XCTAssertEqual(PerformanceMeasurement.keyCode(for: "q"), UInt16(kVK_ANSI_Q))
        XCTAssertEqual(PerformanceMeasurement.keyCode(for: "2"), UInt16(kVK_ANSI_2))
        XCTAssertEqual(PerformanceMeasurement.keyCode(for: " "), UInt16(kVK_Space))
        XCTAssertNil(PerformanceMeasurement.keyCode(for: "é"))
    }

    func testEveryQueryCanBeTypedKeyByKey() {
        for query in PerformanceMeasurement.queries {
            for character in query {
                XCTAssertNotNil(PerformanceMeasurement.keyCode(for: character), query)
            }
        }
    }
}

final class MeasureLinesTests: XCTestCase {
    func testReadsMeasureLinesAndNothingElse() {
        let text = """
            running 1 test
            measure: speed_gate.slowest_median_ms=2.310
              measure: machine.model_name=MacBook Air
            measure: no value here
            Query  report  50  1.20ms
            measure: machine.chip=Apple M2 = fast
            """
        XCTAssertEqual(
            PerformanceReport.measureLines(in: text),
            [
                "speed_gate.slowest_median_ms": "2.310", "machine.model_name": "MacBook Air",
                "machine.chip": "Apple M2 = fast",
            ])
    }
}

final class PerformanceReportTests: XCTestCase {
    /// What a full run on a Mac that meets every target gives.
    private let full: [String: String] = [
        "machine.model_name": "MacBook Air", "machine.model_id": "Mac14,2",
        "machine.chip": "Apple M2", "machine.memory": "16 GB",
        "machine.macos": "15.1 (24B83)", "run.commit": "0123456789ab", "run.dirty": "false",
        "run.date": "2026-12-04", "run.mode": "full",
        "speed_gate.files": "1000000", "speed_gate.slowest_median_ms": "2.310",
        "speed_gate.slowest_run_ms": "4.020", "speed_gate.bytes_per_file": "120.5",
        "app.hotkey_screen_ms.median": "12.000", "app.hotkey_screen_ms.p95": "14.000",
        "app.hotkey_screen_ms.worst": "18.000", "app.hotkey_screen_ms.count": "30",
        "app.keystroke_frame_ms.median": "3.000", "app.keystroke_frame_ms.p95": "6.000",
        "app.keystroke_frame_ms.worst": "9.000", "app.keystroke_frame_ms.count": "180",
        "app.keystroke_screen_ms.median": "11.000", "app.keystroke_screen_ms.p95": "17.000",
        "app.keystroke_screen_ms.worst": "20.000", "app.keystroke_screen_ms.count": "180",
        "app.preview_keystroke_frame_ms.median": "4.000",
        "app.preview_keystroke_frame_ms.p95": "7.500",
        "app.preview_keystroke_frame_ms.worst": "9.500",
        "app.preview_keystroke_frame_ms.count": "180",
        "app.preview_draw_ms.median": "2.000", "app.preview_draw_ms.p95": "5.000",
        "app.copies_preview_arrow_frame_ms.p95": "5.500",
        "app.copies_arrow_frame_ms.p95": "4.500",
        "app.copies_preview_draw_ms.median": "3.000", "app.copies_preview_draw_ms.worst": "9.000",
        "app.preview_draw_ms.worst": "8.000", "app.preview_draw_ms.count": "120",
        "app.index_files": "500000", "app.index_folders": "50000", "app.index_seconds": "21.4",
        "app.memory_footprint_mb": "92.4", "app.memory_resident_mb": "110.0",
        "app.idle_seconds": "180", "app.idle_processor_ms": "7.0", "app.idle_wakeups": "36",
        "app.idle_clipboard_processor_ms": "60.0", "app.idle_clipboard_wakeups": "400",
        "app.display_hz": "60", "app.typing": "key events", "app.runs": "30",
    ]

    private func row(_ what: String, in values: [String: String]) throws -> PerformanceReport.Row {
        let rows = PerformanceReport(values: values).rows
        return try XCTUnwrap(rows.first { $0.what == what }, "no row \(what)")
    }

    func testMeetsEveryTargetOnAFullRun() {
        let rows = PerformanceReport(values: full).rows
        XCTAssertEqual(rows.map(\.what), PerformanceReport.measures)
        for row in rows where row.what != PerformanceReport.keystrokeOnScreen {
            XCTAssertEqual(row.met, .yes, row.what)
        }
        XCTAssertEqual(
            rows.first { $0.what == PerformanceReport.keystrokeOnScreen }?.met, .notATarget)
    }

    func testShowsTheMedianThe95thPercentileAndTheWorst() throws {
        XCTAssertEqual(
            try row(PerformanceReport.hotkey, in: full).result,
            "median 12.0 ms, 95% 14.0 ms, worst 18.0 ms (30 times)")
    }

    func testMissesALatencyTargetByIts95thPercentile() throws {
        var values = full
        values["app.hotkey_screen_ms.p95"] = "51.000"
        XCTAssertEqual(try row(PerformanceReport.hotkey, in: values).met, .no)
        values = full
        values["app.hotkey_screen_ms.worst"] = "80.000"
        XCTAssertEqual(try row(PerformanceReport.hotkey, in: values).met, .yes)
        values = full
        values["app.keystroke_frame_ms.p95"] = "16.500"
        XCTAssertEqual(try row(PerformanceReport.keystroke, in: values).met, .no)
    }

    func testThePreviewIsJudgedByTheSameTargetAndComparedWithItOff() throws {
        XCTAssertEqual(
            try row(PerformanceReport.keystrokeWithPreview, in: full).result,
            "median 4.0 ms, 95% 7.5 ms, worst 9.5 ms (180 times)")
        let line =
            "- The Preview's cost, 95th percentile of keystrokes: 7.5 ms with it on, 6.0 ms with it off, in the same run."
        XCTAssertTrue(PerformanceReport(values: full).markdown().contains(line))
        // A keystroke's frame is ready before the file is read, so drawing what
        // it holds is said on its own.
        XCTAssertTrue(
            PerformanceReport(values: full).markdown().contains(
                "- Drawing what the Preview loaded, after the keystroke's own frame: median 2.0 ms, 95% 5.0 ms, worst 8.0 ms (120 texts and pictures)."))
        var values = full
        values["app.preview_keystroke_frame_ms.p95"] = "16.500"
        XCTAssertEqual(try row(PerformanceReport.keystrokeWithPreview, in: values).met, .no)
        values["app.preview_keystroke_frame_ms.p95"] = nil
        XCTAssertFalse(
            PerformanceReport(values: values).markdown().contains("The Preview's cost, 95th"))
    }

    func testThePreviewsCostInTheClipboardHistoryIsSaidOnItsOwn() {
        XCTAssertTrue(
            PerformanceReport(values: full).markdown().contains(
                "- The Preview's cost in the clipboard history, 95th percentile of the down arrow over long texts and photos: 5.5 ms with it on, 4.5 ms with it off, in the same run; drawing each once it is read: median 3.0 ms, worst 9.0 ms."))
    }

    func testThePreviewsCostInTheClipboardHistoryIsSaidForEachKindTimed() {
        XCTAssertFalse(PerformanceReport(values: full).markdown().contains("what it lands on"))
        var values = full
        for (name, time) in [
            ("copies_preview_arrow_text", "5.000"), ("copies_arrow_text", "4.000"),
            ("copies_preview_arrow_image", "7.000"), ("copies_arrow_image", "6.000"),
        ] {
            values["app.\(name)_ms.median"] = time
            values["app.\(name)_ms.p95"] = time
        }

        XCTAssertTrue(
            PerformanceReport(values: values).markdown().contains(
                "- That down arrow by what it lands on, median and 95th percentile: text 5.0 and 5.0 ms with it on, 4.0 and 4.0 ms with it off; image 7.0 and 7.0 ms with it on, 6.0 and 6.0 ms with it off."))
    }

    func testEachQueryIsTypedWithThePreviewOffAndOnEachFirstAsOften() {
        let shows = PerformanceMeasurement.shows(runs: 16)

        XCTAssertEqual(shows.count, 32)
        for pair in 0..<16 {
            let (first, second) = (shows[2 * pair], shows[2 * pair + 1])
            XCTAssertEqual(first.query, second.query)
            XCTAssertNotEqual(first.showsPreview, second.showsPreview)
        }
        // For each Query: once with the Preview off first, once with it on first.
        for query in PerformanceMeasurement.queries {
            let firsts = (0..<16).map { shows[2 * $0] }.filter { $0.query == query }
            XCTAssertEqual(Set(firsts.map(\.showsPreview)), [false, true], query)
        }
    }

    func testTheFilesPreviewedHoldWhatTheirNamesSay() throws {
        for type in ["txt", "md", "csv", "swift"] {
            let text = try XCTUnwrap(SyntheticTree.contents(ofType: type))
            XCTAssertGreaterThan(text.count, 16_384)
            XCTAssertNotNil(String(data: text, encoding: .utf8))
        }
        let image = try XCTUnwrap(SyntheticTree.contents(ofType: "png"))
        XCTAssertNotNil(NSBitmapImageRep(data: image))
        XCTAssertNil(SyntheticTree.contents(ofType: "zip"))
    }

    func testTheSearchCoreIsJudgedAsTheSpeedGateJudgesIt() throws {
        var values = full
        values["speed_gate.slowest_median_ms"] = "10.000"
        let core = try row(PerformanceReport.searchCore, in: values)
        XCTAssertEqual(core.met, .no)
        XCTAssertEqual(core.result, "slowest Query's median 10.00 ms, slowest single run 4.02 ms")
    }

    func testJudgesMemoryOnlyWithAFullSizedIndex() throws {
        var values = full
        values["app.memory_footprint_mb"] = "151.0"
        XCTAssertEqual(try row(PerformanceReport.memory, in: values).met, .no)
        values = full
        values["app.index_files"] = "20000"
        let small = try row(PerformanceReport.memory, in: values)
        XCTAssertEqual(small.met, .notApplicable)
        XCTAssertEqual(small.result, "92.4 MB with 20,000 files")
    }

    func testCountsUnderOneThousandthOfAProcessorAsNoProcessorUse() throws {
        var values = full
        values["app.idle_processor_ms"] = "179.0"
        let idle = try row(PerformanceReport.idle, in: values)
        XCTAssertEqual(idle.met, .yes)
        XCTAssertEqual(idle.result, "0.099% of one core (179 ms in 180 s), 0.20 wakeups a second")
        values["app.idle_processor_ms"] = "181.0"
        XCTAssertEqual(try row(PerformanceReport.idle, in: values).met, .no)
    }

    func testSaysWhichThreadsUsedTheProcessorWhileHidden() {
        var values = full
        values["app.idle_threads"] = "5.0 notify-rs fsevents loop; 1.2 main thread"
        values["app.idle_clipboard_threads"] = "40.0 main thread; 2.0 \(ThreadSplit.ended)"
        let markdown = PerformanceReport(values: values).markdown()
        XCTAssertTrue(
            markdown.contains(
                "- Processor time while hidden, by thread: notify-rs fsevents loop 5.0 ms, main thread 1.2 ms."),
            markdown)
        XCTAssertTrue(
            markdown.contains(
                "- Processor time while hidden with clipboard history on, by thread: main thread 40.0 ms, threads that ended during the reading 2.0 ms."),
            markdown)
        values["app.idle_threads"] = ""
        XCTAssertTrue(
            PerformanceReport(values: values).markdown().contains(
                "- Processor time while hidden, by thread: no thread used 0.1 ms or more."))
        XCTAssertFalse(PerformanceReport(values: full).markdown().contains("by thread"))
    }

    func testSaysWhatWasNotMeasured() throws {
        var values = full
        values = values.filter { !$0.key.hasPrefix("speed_gate.") && !$0.key.hasPrefix("app.idle_clipboard") }
        XCTAssertEqual(try row(PerformanceReport.searchCore, in: values).met, .notMeasured)
        XCTAssertEqual(try row(PerformanceReport.searchCore, in: values).result, "not measured")
        XCTAssertEqual(try row(PerformanceReport.idleWithClipboard, in: values).met, .notMeasured)
    }

    func testWritesAMarkdownTableWithTheMacAndTheCommit() {
        let markdown = PerformanceReport(values: full).markdown()
        XCTAssertTrue(markdown.contains("MacBook Air (Mac14,2), Apple M2, 16 GB, macOS 15.1 (24B83)"), markdown)
        XCTAssertTrue(markdown.contains("0123456789ab"), markdown)
        XCTAssertTrue(markdown.contains("| What | Target | Result | Met |"), markdown)
        XCTAssertTrue(markdown.contains("| --- | --- | --- | --- |"), markdown)
        XCTAssertTrue(
            markdown.contains(
                "| \(PerformanceReport.hotkey) | within 50 ms | median 12.0 ms, 95% 14.0 ms, worst 18.0 ms (30 times) | yes |"),
            markdown)
        XCTAssertFalse(markdown.contains("Quick run"), markdown)
        XCTAssertFalse(markdown.contains("uncommitted"), markdown)
    }

    func testSaysWhenARunIsNotOneToPublish() {
        var values = full
        values["run.mode"] = "quick"
        values["run.dirty"] = "true"
        let markdown = PerformanceReport(values: values).markdown()
        XCTAssertTrue(markdown.contains("Quick run"), markdown)
        XCTAssertTrue(markdown.contains("with uncommitted changes"), markdown)
    }

    func testMarksAMissedTargetInBold() {
        var values = full
        values["app.memory_footprint_mb"] = "200.0"
        XCTAssertTrue(
            PerformanceReport(values: values).markdown().contains("| 200.0 MB with 500,000 files | **no** |"))
    }
}

/// What `--measure` prints while it runs, so a run that is only waiting can be
/// told from one that is stuck, and a stuck one says where.
final class MeasureProgressTests: XCTestCase {
    private let utc = TimeZone(identifier: "UTC")!

    func testSaysHowManyTimesThePanelWillBeShown() {
        XCTAssertEqual(
            MeasureProgress.showing(runs: 30),
            "showing the panel and typing a Query into it, 30 times")
        XCTAssertEqual(
            MeasureProgress.showing(runs: 1),
            "showing the panel and typing a Query into it, once")
    }

    func testReportsEveryFifthRunAndTheLast() {
        XCTAssertNil(MeasureProgress.shown(run: 1, of: 30))
        XCTAssertNil(MeasureProgress.shown(run: 4, of: 30))
        XCTAssertEqual(MeasureProgress.shown(run: 5, of: 30), "  shown 5 of 30 times")
        XCTAssertEqual(MeasureProgress.shown(run: 30, of: 30), "  shown 30 of 30 times")
        XCTAssertEqual(MeasureProgress.shown(run: 7, of: 7), "  shown 7 of 7 times")
    }

    func testSaysWhenEachIdleReadingEnds() {
        let start = Date(timeIntervalSince1970: 1_796_397_600)  // 15:20:00 UTC
        XCTAssertEqual(
            MeasureProgress.idle(reading: 1, seconds: 180, watchingClipboard: false, from: start, in: utc),
            "idle reading 1 of 2, hidden: 180 s, until 15:23:00")
        XCTAssertEqual(
            MeasureProgress.idle(reading: 2, seconds: 20, watchingClipboard: true, from: start, in: utc),
            "idle reading 2 of 2, hidden and watching the clipboard: 20 s, until 15:20:20")
    }
}

/// Where a keystroke's time goes, so a missed keystroke target says what to fix.
final class KeystrokeSplitTests: XCTestCase {
    private func key(
        _ total: Double, search: Double = 0, icons: Double = 0, asked: Int = 0,
        resize: Double = 0, resizes: Int = 0, handled: Double = 0, busy: Double = 0, gigahertz: Double = 0,
        typed: String = "r", showing: Int = 1
    ) -> KeystrokeTiming {
        KeystrokeTiming(
            totalMilliseconds: total, searchMilliseconds: search, iconMilliseconds: icons, iconsAsked: asked,
            resizeMilliseconds: resize, resizes: resizes, handledMilliseconds: handled,
            busyMilliseconds: busy, gigahertz: gigahertz, typed: typed, showing: showing)
    }

    func testIsNothingWithoutKeys() {
        XCTAssertNil(KeystrokeSplit([]))
    }

    func testTheRestIsWhatSearchIconsAndResizingLeaveOver() {
        XCTAssertEqual(key(10, search: 2, icons: 3, asked: 4, resize: 1, resizes: 1).restMilliseconds, 4)
        // Never below nothing, should the parts be timed a little apart from the whole.
        XCTAssertEqual(key(4, search: 2, icons: 3, asked: 4).restMilliseconds, 0)
    }

    func testWhatFollowsTheKeysHandlingIsTheWaitForItsFrame() {
        XCTAssertEqual(key(10, handled: 4).afterHandlingMilliseconds, 6)
        XCTAssertEqual(key(4, handled: 5).afterHandlingMilliseconds, 0)
    }

    func testTakesTheMedianOfEachPart() throws {
        let split = try XCTUnwrap(KeystrokeSplit([
            key(10, search: 1, icons: 2, asked: 3, handled: 4, busy: 8, gigahertz: 3),
            key(12, search: 2, icons: 4, asked: 9, resize: 1, resizes: 1, handled: 5, busy: 9, gigahertz: 2),
            key(30, search: 3, icons: 20, asked: 9, resize: 2, resizes: 1, handled: 9, busy: 11, gigahertz: 1),
            key(14, search: 2, icons: 2, asked: 3, handled: 6, busy: 10, gigahertz: 3),
        ]))
        // Rests of 7, 5, 5 and 10; waits after handling of 6, 7, 21 and 8: each
        // part is its own median (the upper middle), not a share of the whole.
        // The window resized on half the keys.
        XCTAssertEqual(
            split.median,
            KeystrokeSplit.Part(
                search: 2, icons: 4, iconsAsked: 9, resize: 1, resizedShare: 0.5, rest: 7, handling: 6,
                afterHandling: 8, busy: 10, gigahertz: 3))
    }

    func testAveragesTheSlowestTwentiethOfKeysAndAtLeastOne() throws {
        var keys = (1...38).map { _ in key(10, search: 1, icons: 2, asked: 3, handled: 3) }
        keys.append(key(40, search: 2, icons: 30, asked: 9, resize: 4, resizes: 1, handled: 20, busy: 16, gigahertz: 1))
        keys.append(key(20, search: 4, icons: 10, asked: 7, handled: 10, busy: 12, gigahertz: 2))
        let split = try XCTUnwrap(KeystrokeSplit(keys))
        XCTAssertEqual(split.slowCount, 2)
        XCTAssertEqual(
            split.slowest,
            KeystrokeSplit.Part(
                search: 3, icons: 20, iconsAsked: 8, resize: 2, resizedShare: 0.5, rest: 5, handling: 15,
                afterHandling: 15, busy: 14, gigahertz: 1.5))

        let one = try XCTUnwrap(KeystrokeSplit([key(10, search: 1, icons: 2, asked: 3), key(20, search: 2, icons: 4, asked: 5)]))
        XCTAssertEqual(one.slowCount, 1)
        XCTAssertEqual(
            one.slowest,
            KeystrokeSplit.Part(
                search: 2, icons: 4, iconsAsked: 5, resize: 0, resizedShare: 0, rest: 14, handling: 0,
                afterHandling: 20, busy: 0, gigahertz: 0))
    }

    func testComparesTheKeysThatResizedTheWindowWithTheOthers() throws {
        let split = try XCTUnwrap(KeystrokeSplit([
            key(10), key(12), key(11),
            key(30, resize: 2, resizes: 1), key(20, resize: 1, resizes: 1),
        ]))
        XCTAssertEqual(split.resized, LatencySummary([30, 20]))
        XCTAssertEqual(split.unresized, LatencySummary([10, 12, 11]))

        let none = try XCTUnwrap(KeystrokeSplit([key(10), key(12)]))
        XCTAssertNil(none.resized)
        XCTAssertEqual(none.unresized, LatencySummary([10, 12]))
    }

    func testWritesItselfAsMeasureValuesTheReportShows() throws {
        let split = try XCTUnwrap(KeystrokeSplit([
            key(10, search: 1, icons: 2, asked: 3, handled: 4),
            key(20, search: 2, icons: 12, asked: 9, resize: 3, resizes: 1, handled: 8),
        ]))
        let values = split.values(named: "app.keystroke_split")
        XCTAssertEqual(values["app.keystroke_split.median_search_ms"], "2.000")
        XCTAssertEqual(values["app.keystroke_split.slow_count"], "1")
        XCTAssertEqual(values["app.keystroke_split.slow_icons_asked"], "9.0")
        XCTAssertEqual(values["app.keystroke_split.median_resized_share"], "0.500")
        XCTAssertEqual(values["app.keystroke_split.resized_ms.count"], "1")
        XCTAssertEqual(values["app.keystroke_split.unresized_ms.median"], "10.000")

        let markdown = PerformanceReport(values: values).markdown()
        XCTAssertTrue(
            markdown.contains(
                "- Where a keystroke's time went, median of each part: search 2.0 ms, icons 12.0 ms (9 asked for),"
                    + " resizing the window 3.0 ms (on 50% of keys), the rest 7.0 ms;"
                    + " on average over the slowest 1 in 20 keys (1): search 2.0 ms, icons 12.0 ms (9 asked for),"
                    + " resizing the window 3.0 ms (on 100% of keys), the rest 3.0 ms."),
            markdown)
        XCTAssertTrue(
            markdown.contains(
                "- Before and after the panel handled a key, median: 8.0 ms handling it, 12.0 ms more until its frame was ready;"
                    + " on average over the slowest 1 in 20 keys: 8.0 ms and 12.0 ms."),
            markdown)
        XCTAssertTrue(
            markdown.contains(
                "- Keys that resized the window (1 of 2): median 20.0 ms, 95th percentile 20.0 ms to the frame ready;"
                    + " the others: median 10.0 ms, 95th percentile 10.0 ms."),
            markdown)
    }

    func testNamesTheSlowestTwentiethOfKeysSlowestFirst() throws {
        var keys = (1...38).map { _ in key(10) }
        keys.append(key(20, handled: 5, typed: "budget ", showing: 4))
        keys.append(key(40, search: 2, icons: 30, asked: 9, resize: 4, resizes: 1, handled: 20, busy: 12, gigahertz: 1.25, typed: "b", showing: 3))
        let split = try XCTUnwrap(KeystrokeSplit(keys))
        XCTAssertEqual(split.slowKeys, [keys[39], keys[38]])

        let slow =
            "\"b\" 40.0 ms (showing 3, 20.0 ms handling it, search 2.0 ms, icons 30.0 ms, resizing 4.0 ms, at work 12.0 ms at 1.25 GHz);"
            + " \"budget \" 20.0 ms (showing 4, 5.0 ms handling it, search 0.0 ms, icons 0.0 ms, resizing 0.0 ms, at work 0.0 ms at 0.00 GHz)"
        let values = split.values(named: "app.keystroke_split")
            .merging(split.values(named: "app.preview_keystroke_split")) { $1 }
        let markdown = PerformanceReport(values: values).markdown()
        for preview in ["off", "on"] {
            XCTAssertTrue(
                markdown.contains(
                    "- The slowest 1 in 20 keys with the Preview \(preview), by the Query once typed: \(slow).\n"),
                markdown)
        }
    }

    func testSaysHowMuchOfAKeyWasWorkAndHowFastTheProcessorRan() throws {
        var keys = (1...39).map { _ in key(10, busy: 8, gigahertz: 3.2) }
        keys.append(key(40, busy: 12, gigahertz: 1.25))
        keys.append(key(40, busy: 14, gigahertz: 1.75))
        keys.append(key(40, busy: 16, gigahertz: 1.5))
        let values = try XCTUnwrap(KeystrokeSplit(keys)).values(named: "app.keystroke_split")

        let markdown = PerformanceReport(values: values).markdown()
        XCTAssertTrue(
            markdown.contains(
                "- The main thread at work on a key, median: 8.0 ms, with the processor at 3.20 GHz;"
                    + " on average over the slowest 1 in 20 keys: 14.0 ms at 1.50 GHz.\n"),
            markdown)
    }

    func testCountsTheWorkOfTheCallingThread() {
        let before = ProcessorCount.current()
        let started = CACurrentMediaTime()
        while CACurrentMediaTime() - started < 0.02 {}
        let after = ProcessorCount.current()

        let worked = after.threadSeconds - before.threadSeconds
        XCTAssertGreaterThan(worked, 0)
        XCTAssertLessThan(worked, CACurrentMediaTime() - started + 0.001)
        XCTAssertGreaterThanOrEqual(after.processSeconds - before.processSeconds, worked - 0.001)
        // Nothing done since is no speed, not a division by nothing.
        XCTAssertEqual(after.gigahertz(since: after), 0)
    }

    func testSaysWhenNoKeyOrEveryKeyResizedTheWindow() throws {
        let none = try XCTUnwrap(KeystrokeSplit([key(10), key(12)])).values(named: "app.keystroke_split")
        XCTAssertTrue(PerformanceReport(values: none).markdown().contains("- No key resized the window.\n"))

        let every = try XCTUnwrap(KeystrokeSplit([key(10, resizes: 1), key(12, resizes: 1)]))
            .values(named: "app.keystroke_split")
        XCTAssertTrue(
            PerformanceReport(values: every).markdown().contains(
                "- Every key resized the window: median 12.0 ms, 95th percentile 12.0 ms to the frame ready.\n"))
    }
}

/// The icons the measurement times: the same icons, each call timed.
final class TimedIconsTests: XCTestCase {
    func testGivesTheSameIconsAndTimesEachCall() {
        let picture = NSImage(size: NSSize(width: 4, height: 4))
        var asked: [String] = []
        let icons = IconProvider({ _, locator in
            asked.append(locator)
            return picture
        })
        var timed: [Double] = []
        let timedIcons = icons.timed { timed.append($0) }
        let result = SearchResult(name: "a.pdf", locator: "/tmp/a.pdf", kind: .file, tier: .exactName)

        XCTAssertTrue(timedIcons.icon(for: result) === picture)
        XCTAssertTrue(timedIcons.icon(for: result) === picture)

        XCTAssertEqual(asked, ["/tmp/a.pdf", "/tmp/a.pdf"])
        XCTAssertEqual(timed.count, 2)
        XCTAssertTrue(timed.allSatisfy { $0 >= 0 && $0 < 1 })
    }
}

/// What the measurement times as a keystroke happens: icons fetched and the
/// panel resized.
final class KeystrokePartsTests: XCTestCase {
    func testAddsUpTheIconsRecordedSinceItWasLastTaken() {
        let parts = KeystrokeParts()
        parts.recordIcon(0.002)
        parts.recordIcon(0.003)
        let first = parts.take()
        XCTAssertEqual(first.iconMilliseconds, 5, accuracy: 1e-9)
        XCTAssertEqual(first.iconsAsked, 2)
        XCTAssertEqual(first.resizes, 0)
        XCTAssertEqual(parts.take(), KeystrokeParts.Taken(iconMilliseconds: 0, iconsAsked: 0, resizeMilliseconds: 0, resizes: 0))
    }

    func testTimesEachResizeWithoutTheIconsItAskedFor() {
        var now = 10.0
        let parts = KeystrokeParts(clock: { now })
        var resized = false
        parts.timeResize {
            resized = true
            now += 0.008
            // Drawing the panel at its new size fetched an icon: that time is the icons'.
            parts.recordIcon(0.003)
            now += 0.003
        }
        parts.timeResize { now += 0.001 }

        XCTAssertTrue(resized)
        let taken = parts.take()
        XCTAssertEqual(taken.resizes, 2)
        XCTAssertEqual(taken.resizeMilliseconds, 9, accuracy: 1e-6)
        XCTAssertEqual(taken.iconMilliseconds, 3, accuracy: 1e-6)
        XCTAssertEqual(taken.iconsAsked, 1)
        XCTAssertEqual(parts.take().resizes, 0)
    }

    func testAnIconOutsideAResizeIsNotTakenFromTheNextResize() {
        var now = 0.0
        let parts = KeystrokeParts(clock: { now })
        parts.recordIcon(0.004)
        parts.timeResize { now += 0.002 }
        XCTAssertEqual(parts.take().resizeMilliseconds, 2, accuracy: 1e-6)
    }
}

/// The untimed pass of typing that macOS's `sample` tool records, so a missed
/// keystroke target shows which code the time went to.
final class KeystrokeProfileTests: XCTestCase {
    func testAsksSampleForEveryMillisecondOfTheGivenSecondsIntoTheFile() {
        XCTAssertEqual(
            KeystrokeProfile.sampleArguments(pid: 123, seconds: 20, file: "/tmp/p.txt"),
            ["123", "20", "1", "-file", "/tmp/p.txt"])
    }

    func testWritesTheHomeFolderAsATilde() {
        let text = "Path: /Users/ada/src/searchx/macos/.build/release/Ferrolight\n  /Users/adam/lib.dylib\n"
        XCTAssertEqual(
            KeystrokeProfile.scrubbed(text, home: "/Users/ada"),
            "Path: ~/src/searchx/macos/.build/release/Ferrolight\n  /Users/adam/lib.dylib\n")
    }

    func testSaysWhatItIsDoing() {
        XCTAssertEqual(
            MeasureProgress.profiling(seconds: 20),
            "typing again for 20 s, untimed, while sample records where the time goes")
    }
}
