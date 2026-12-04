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
    }

    func testReadsEveryOption() throws {
        let options = try MeasureOptions(arguments: [
            "--workspace", "/tmp/w", "--files", "20000", "--runs", "5", "--idle", "10",
            "--include", "/tmp/a.txt", "--include", "/tmp/b.txt", "--report", "/tmp/r.md",
            "--write-tree",
        ])
        XCTAssertEqual(options.files, 20_000)
        XCTAssertEqual(options.runs, 5)
        XCTAssertEqual(options.idleSeconds, 10)
        XCTAssertEqual(options.includes, ["/tmp/a.txt", "/tmp/b.txt"])
        XCTAssertEqual(options.report, "/tmp/r.md")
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

final class ProcessUsageTests: XCTestCase {
    func testReadsThisProcess() throws {
        let usage = try XCTUnwrap(ProcessUsage.current())
        XCTAssertGreaterThan(usage.footprintBytes, 0)
        XCTAssertGreaterThan(usage.residentBytes, 0)
        XCTAssertGreaterThan(usage.processorSeconds, 0)
    }

    func testCountsProcessorTimeSpent() throws {
        let before = try XCTUnwrap(ProcessUsage.current())
        let started = Date()
        var spin: UInt64 = 0
        while Date().timeIntervalSince(started) < 0.3 { spin &+= 1 }
        XCTAssertGreaterThan(spin, 0)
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
    private func key(_ total: Double, search: Double, icons: Double, asked: Int) -> KeystrokeTiming {
        KeystrokeTiming(totalMilliseconds: total, searchMilliseconds: search, iconMilliseconds: icons, iconsAsked: asked)
    }

    func testIsNothingWithoutKeys() {
        XCTAssertNil(KeystrokeSplit([]))
    }

    func testTheRestIsWhatSearchAndIconsLeaveOver() {
        XCTAssertEqual(key(10, search: 2, icons: 3, asked: 4).restMilliseconds, 5)
        // Never below nothing, should the parts be timed a little apart from the whole.
        XCTAssertEqual(key(4, search: 2, icons: 3, asked: 4).restMilliseconds, 0)
    }

    func testTakesTheMedianOfEachPart() throws {
        let split = try XCTUnwrap(KeystrokeSplit([
            key(10, search: 1, icons: 2, asked: 3),
            key(12, search: 2, icons: 4, asked: 9),
            key(30, search: 3, icons: 20, asked: 9),
        ]))
        // Rests of 7, 6 and 7: each part is its own median, not a share of the whole.
        XCTAssertEqual(split.median, KeystrokeSplit.Part(search: 2, icons: 4, iconsAsked: 9, rest: 7))
    }

    func testAveragesTheSlowestTwentiethOfKeysAndAtLeastOne() throws {
        var keys = (1...38).map { _ in key(10, search: 1, icons: 2, asked: 3) }
        keys.append(key(40, search: 2, icons: 30, asked: 9))
        keys.append(key(20, search: 4, icons: 10, asked: 7))
        let split = try XCTUnwrap(KeystrokeSplit(keys))
        XCTAssertEqual(split.slowCount, 2)
        XCTAssertEqual(split.slowest, KeystrokeSplit.Part(search: 3, icons: 20, iconsAsked: 8, rest: 7))

        let one = try XCTUnwrap(KeystrokeSplit([key(10, search: 1, icons: 2, asked: 3), key(20, search: 2, icons: 4, asked: 5)]))
        XCTAssertEqual(one.slowCount, 1)
        XCTAssertEqual(one.slowest, KeystrokeSplit.Part(search: 2, icons: 4, iconsAsked: 5, rest: 14))
    }

    func testWritesItselfAsMeasureValuesTheReportShows() throws {
        let split = try XCTUnwrap(KeystrokeSplit([
            key(10, search: 1, icons: 2, asked: 3),
            key(20, search: 2, icons: 12, asked: 9),
        ]))
        let values = split.values(named: "app.keystroke_split")
        XCTAssertEqual(values["app.keystroke_split.median_search_ms"], "2.000")
        XCTAssertEqual(values["app.keystroke_split.slow_count"], "1")
        XCTAssertEqual(values["app.keystroke_split.slow_icons_asked"], "9.0")

        let markdown = PerformanceReport(values: values).markdown()
        XCTAssertTrue(
            markdown.contains(
                "- Where a keystroke's time went, median of each part: search 2.0 ms, icons 12.0 ms (9 asked for), the rest 7.0 ms;"
                    + " on average over the slowest 1 in 20 keys (1): search 2.0 ms, icons 12.0 ms (9 asked for), the rest 6.0 ms."),
            markdown)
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

final class IconTimingTests: XCTestCase {
    func testAddsUpWhatWasRecordedSinceItWasLastTaken() {
        let timing = IconTiming()
        timing.record(0.002)
        timing.record(0.003)
        let first = timing.take()
        XCTAssertEqual(first.milliseconds, 5, accuracy: 1e-9)
        XCTAssertEqual(first.asked, 2)
        let second = timing.take()
        XCTAssertEqual(second.milliseconds, 0)
        XCTAssertEqual(second.asked, 0)
    }
}
