import AppKit
import FerrolightKit

/// Builds the objects the app runs with, lists this Mac's real apps, indexes a
/// small folder tree made for the check (never the home folder), checks a few
/// Queries and the Instant Answers, without entering the run loop or using the
/// network. Returns the exit status.
@MainActor
func selfCheck() -> Int32 {
    func fail(_ message: String) -> Int32 {
        print("self-check failed: \(message)")
        return 1
    }

    let version = Core.abiVersion
    print("core ABI version: \(version)")
    guard version == Core.expectedABIVersion else {
        return fail("expected core ABI version \(Core.expectedABIVersion)")
    }
    let app = NSApplication.shared
    // Inside the bundle, LSUIElement already makes this an accessory app and the
    // call reports false, so check the policy that results instead.
    app.setActivationPolicy(.accessory)
    guard app.activationPolicy() == .accessory else {
        return fail("could not become an accessory app")
    }

    guard let controller = AppController() else { return fail("could not create the core") }
    let panel = controller.panel
    guard panel.isFloatingPanel, panel.styleMask.contains(.borderless),
        panel.styleMask.contains(.nonactivatingPanel), panel.canBecomeKey, !panel.isVisible,
        panel.contentView != nil, panel.frame.width > 0, panel.frame.height > 0
    else {
        return fail("search panel was not built as expected")
    }

    let count = controller.loadApps()
    print("apps found: \(count)")
    guard count > 0 else { return fail("no apps found") }

    for (query, expected) in [("saf", "Safari"), ("term", "Terminal")] {
        controller.model.query = query
        guard let first = controller.model.results.first else {
            return fail("Query \"\(query)\" found nothing")
        }
        print("Query \"\(query)\": first Result \(first.name) (\(first.locator))")
        guard first.name == expected else {
            return fail("Query \"\(query)\" should have \(expected) first")
        }
    }
    controller.model.query = ""

    if let problem = checkAnswers(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkFileIndex(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    // A runner may refuse a global hotkey, so this is reported, not checked.
    let status = controller.registerHotKey()
    print("hotkey \(HotKey.optionSpace): \(status)")

    print("self-check ok")
    return 0
}

/// A response from the exchange-rate source, saved on 3 December 2026 and cut
/// down to a few of its rows, a crypto asset and gold among them (both are left
/// out by the core).
let sampleExchangeRates = Data(
    #"""
    [{"date":"2026-12-02","base":"EUR","quote":"BTC","rate":1.8093e-05},
    {"date":"2026-12-03","base":"EUR","quote":"EUR","rate":1.0},
    {"date":"2026-12-03","base":"EUR","quote":"GBP","rate":0.83453},
    {"date":"2026-12-03","base":"EUR","quote":"JPY","rate":174.78},
    {"date":"2026-12-03","base":"EUR","quote":"NPR","rate":161.64},
    {"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885},
    {"date":"2026-12-03","base":"EUR","quote":"XAU","rate":0.00029932}]
    """#.utf8)

/// Checks Instant Answers through the app's own core and the same calls the app
/// makes: the answer first, the exchange rates handed over by the same refresher
/// the app downloads with (given the saved response instead of the network),
/// and a calculation recorded, recalled with "=" and cleared. The rates and the
/// history are kept in a temporary folder, never the app's own. Returns what
/// went wrong, or nil.
@MainActor
func checkAnswers(_ controller: AppController) -> String? {
    let model = controller.model
    let core = controller.core

    model.query = "120 + 15%"
    guard let answer = model.results.first, answer.kind == .answer, answer.name == "138",
        answer.copied == "138"
    else {
        return "Query \"120 + 15%\" should have the answer 138 first: \(model.results)"
    }
    print("Query \"120 + 15%\": first Result \(answer.kind.label) \(answer.name)")

    model.query = "saf"
    guard model.results.first?.name == "Safari",
        !model.results.contains(where: { $0.kind == .answer })
    else {
        return "Query \"saf\" should have Safari first and no answer: \(model.results)"
    }
    print("Query \"saf\": first Result Safari, no answer")

    let files = FileManager.default
    let data = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-answers-\(UUID().uuidString)", isDirectory: true)
    defer { try? files.removeItem(at: data) }
    guard core.setDataDirectory(data.path) else { return "the core refused \(data.path)" }

    guard let url = Core.exchangeRatesURL, url.scheme == "https" else {
        return "the exchange-rate URL should be https: \(String(describing: Core.exchangeRatesURL))"
    }
    print("exchange rates URL: \(url.absoluteString)")
    guard core.exchangeRatesAreDue() else {
        return "exchange rates should be due with none saved"
    }
    // Downloading turned off: nothing is fetched, even though the rates are due.
    var fetched: [URL] = []
    let off = ExchangeRateRefresher(
        core: core, isAllowed: { false }, fetch: { url, _ in fetched.append(url) })
    guard !off.check(), fetched.isEmpty else {
        return "a refresher with downloading off should fetch nothing"
    }
    let sample = sampleExchangeRates
    let refresher = ExchangeRateRefresher(
        core: core, isAllowed: { true },
        fetch: { url, done in
            fetched.append(url)
            done(sample)
        })
    guard refresher.check(), fetched == [url] else {
        return "the refresher should have fetched \(url) once: \(fetched)"
    }
    guard !core.exchangeRatesAreDue() else {
        return "exchange rates are still due after the saved response was handed over"
    }
    let rateNote = "Exchange rates from 3 Dec 2026 · Frankfurter"
    let conversions = [
        ("100 usd to eur", "91.87 EUR"), ("100 usd to npr", "14,849.79 NPR"),
        ("100 usd to nrs", "14,849.79 NPR"),
    ]
    for (query, expected) in conversions {
        model.query = query
        guard let converted = model.results.first, converted.kind == .answer,
            converted.name == expected, converted.note == rateNote
        else {
            return "Query \"\(query)\" should be answered \(expected) with \"\(rateNote)\": "
                + "\(model.results)"
        }
        print(
            "Query \"\(query)\": first Result \(converted.name)"
                + " (\(converted.note ?? "no note"))")
    }
    model.query = "1 xau to usd"
    guard !model.results.contains(where: { $0.kind == .answer }) else {
        return "gold should not be converted: \(model.results)"
    }
    print("Query \"1 xau to usd\": no answer")

    // A name several currencies share, read as the one of the region the
    // core is given: in Nepal, 100 / 161.64 × 1.0885 = 0.67 US dollars.
    guard core.setRegion("NP") else { return "the core refused the region NP" }
    model.query = "100 rs to usd"
    guard let rupees = model.results.first, rupees.kind == .answer, rupees.name == "0.67 USD"
    else {
        return "Query \"100 rs to usd\" in Nepal should be answered 0.67 USD: \(model.results)"
    }
    print("Query \"100 rs to usd\" in Nepal: first Result \(rupees.name)")
    core.setRegion("")

    // Return on an answer, through a model that copies into a list rather than
    // onto this Mac's pasteboard.
    var copied: [String] = []
    let recorder = SearchModel(core: core, open: { _ in }, copy: { copied.append($0) })
    recorder.query = "120 + 15%"
    recorder.openSelection()
    guard copied == ["138"] else { return "Return on 138 should copy it: \(copied)" }
    recorder.query = "="
    guard let recalled = recorder.results.first, recalled.kind == .answer,
        recalled.lead == "120 + 15% =", recalled.name == "138", recalled.copied == "138"
    else {
        return "Query \"=\" should recall \"120 + 15% =\" 138: \(recorder.results)"
    }
    print("Query \"=\": first Result \(recalled.lead ?? "") \(recalled.name)")
    guard core.clearCalculations() else { return "the calculation history was not cleared" }
    recorder.showCalculationHistory()
    guard recorder.query == "=", let notice = recorder.results.first,
        recorder.results.count == 1, notice.name == "No calculations yet", !notice.isChoosable
    else {
        return "Query \"=\" should say \"No calculations yet\" once cleared: \(recorder.results)"
    }
    recorder.openSelection()
    guard copied == ["138"] else { return "Return on the notice should copy nothing: \(copied)" }
    print("calculation history cleared; Query \"=\": \(notice.name) (\(notice.note ?? "no note"))")
    return nil
}

/// Indexes a temporary folder tree through the app's own core and checks what a
/// Query finds in it. Returns what went wrong, or nil.
@MainActor
func checkFileIndex(_ controller: AppController) -> String? {
    let files = FileManager.default
    let base = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-\(UUID().uuidString)", isDirectory: true)
    defer { try? files.removeItem(at: base) }
    let tree = base.appendingPathComponent("home", isDirectory: true).path
    let data = base.appendingPathComponent("data", isDirectory: true).path

    let receipt = tree + "/Documents/Taxes/Ferrolight receipt 2024.pdf"
    let taxes = tree + "/Documents/Taxes"
    let dotfile = tree + "/.ferrolightrc"
    let dependency = tree + "/Projects/site/node_modules/left-pad/ferrolight dependency.js"
    let package = tree + "/Applications/Ferrolight Sample.app"
    do {
        for file in [receipt, dotfile, dependency, package + "/Contents/Info.plist"] {
            try files.createDirectory(
                atPath: (file as NSString).deletingLastPathComponent,
                withIntermediateDirectories: true)
            guard files.createFile(atPath: file, contents: Data()) else {
                return "could not create \(file)"
            }
        }
        try files.createDirectory(atPath: data, withIntermediateDirectories: true)
    } catch {
        return "could not create the folder tree to index: \(error)"
    }

    let core = controller.core
    let started = core.indexFolder(tree, dataDirectory: data)
    guard started == .started else { return "indexing \(tree) did not start: \(started)" }
    let deadline = Date().addingTimeInterval(30)
    while core.indexStatus().state != .watching {
        guard Date() < deadline else {
            return "the file index was not watching after 30 s: \(core.indexStatus())"
        }
        Thread.sleep(forTimeInterval: 0.1)
    }
    let status = core.indexStatus()
    print(
        "file index: \(status.files) files, \(status.folders) folders,"
            + " \(status.unreadableFolders) unreadable folders, \(status.state)")

    /// The Result of `query` at `path`, if the model shows one.
    func found(_ query: String, at path: String) -> SearchResult? {
        controller.model.query = query
        return controller.model.results.first { $0.locator == path }
    }

    controller.model.query = "ferrolight receipt"
    guard let first = controller.model.results.first, first.kind == .file,
        first.locator == receipt
    else {
        return "Query \"ferrolight receipt\" should find the receipt file first: "
            + "\(controller.model.results)"
    }
    print("Query \"ferrolight receipt\": first Result \(first.kind.label) \(first.locator)")

    guard found("taxes", at: taxes)?.kind == .folder else {
        return "Query \"taxes\" should find the folder \(taxes)"
    }
    print("Query \"taxes\": Folder \(taxes)")

    guard found("ferrolight dependency", at: dependency) == nil else {
        return "the file inside node_modules was found: \(dependency)"
    }
    print("Query \"ferrolight dependency\": nothing inside node_modules")

    guard found("ferrolightrc", at: dotfile) == nil else {
        return "the dotfile was found by a Query without a leading dot"
    }
    guard found(".ferrolightrc", at: dotfile)?.kind == .file else {
        return "Query \".ferrolightrc\" should find the dotfile \(dotfile)"
    }
    print("Query \".ferrolightrc\": File \(dotfile), not found without the dot")

    guard found("ferrolight sample", at: package)?.kind == .file,
        found("info", at: package + "/Contents/Info.plist") == nil
    else {
        return "the .app package should be one file, with nothing inside it found"
    }
    print("Query \"ferrolight sample\": File \(package), nothing inside it")

    guard core.saveIndex() else { return "the file index could not be saved" }
    let saved = (try? files.contentsOfDirectory(atPath: data)) ?? []
    guard !saved.isEmpty else { return "saving left nothing in \(data)" }
    print("saved file index: \(saved.sorted().joined(separator: ", "))")
    return nil
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var controller: AppController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        MainActor.assumeIsolated {
            guard let controller = AppController() else {
                FileHandle.standardError.write(Data("Ferrolight: could not create the core\n".utf8))
                NSApp.terminate(nil)
                return
            }
            controller.start()
            self.controller = controller
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        MainActor.assumeIsolated {
            controller?.saveIndexBeforeQuitting()
        }
    }
}

MainActor.assumeIsolated {
    if CommandLine.arguments.contains("--self-check") {
        exit(selfCheck())
    }
    guard Core.abiVersion == Core.expectedABIVersion else {
        FileHandle.standardError.write(Data("Ferrolight: the core does not match this app\n".utf8))
        exit(1)
    }
    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    app.setActivationPolicy(.accessory)
    app.run()
}
