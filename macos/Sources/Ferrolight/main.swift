import AppKit
import FerrolightKit

/// Builds the objects the app runs with, lists this Mac's real apps and
/// settings pages, indexes a small folder tree made for the check (never the
/// home folder), checks a few Queries, the Commands, the Instant Answers, the
/// clipboard history, Scopes, Completion, Query History, the settings file and
/// a walk through first-run setup,
/// without entering
/// the run loop, using the network, running a Command, or touching this Mac's
/// pasteboard, keychain or data directory. Returns the exit status.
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

    if let problem = checkSettingsPages(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkCommands(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkWebSearch(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkAnswers(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkUpdateCheck(controller) {
        return fail(problem)
    }

    if let problem = checkClipboard(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkFileIndex(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkHelpWhileTyping(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkSettings(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    if let problem = checkSetup(controller) {
        return fail(problem)
    }

    // A runner may refuse a global hotkey, so this is reported, not checked.
    let status = controller.registerHotKey()
    print("hotkey \(controller.hotKeyCombination.symbols): \(status)")
    // Some releases of macOS 15 refused hotkeys of Option alone, or Shift and
    // Option, with a letter (ADR 0020), so whether this one does is reported too.
    for keys in ["Option+P", "Option+Shift+P", "Option+Q", "Option+Shift+1", "Control+Option+P"] {
        guard let combination = HotKeyCombination(keys) else {
            return fail("\(keys) should be a hotkey")
        }
        let hotKey = HotKey(combination, id: 99) {}
        print("hotkey \(combination.symbols): \(hotKey.register())")
        hotKey.unregister()
    }

    print("self-check ok")
    return 0
}

/// Reads a settings file written as a person would in a text editor, in a
/// folder made for the check, and changes a setting through the core. Returns
/// what went wrong, or nil.
@MainActor
func checkSettings(_ controller: AppController) -> String? {
    let core = controller.core
    let files = FileManager.default
    let data = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-settings-\(UUID().uuidString)", isDirectory: true)
    defer { try? files.removeItem(at: data) }
    guard core.setDataDirectory(data.path), let defaults = core.settings() else {
        return "the core refused \(data.path)"
    }
    guard defaults.hotkey == "Option+Space", defaults.theme == .system,
        files.fileExists(atPath: defaults.path)
    else { return "a new settings file should hold the defaults: \(defaults)" }

    let edited = "[general]\nhotkey = \"cmd+shift+k\"\ntheme = \"dark\"\n\n[web]\nsearch_engine = \"kagi\"\n"
    guard (try? edited.write(toFile: defaults.path, atomically: true, encoding: .utf8)) != nil,
        core.reloadSettings(), let settings = core.settings()
    else { return "could not edit \(defaults.path)" }
    guard let combination = HotKeyCombination(settings.hotkey), combination.symbols == "⇧⌘K",
        settings.theme == .dark, settings.searchEngine == "kagi", settings.problems.isEmpty
    else { return "the edited settings should be read: \(settings)" }
    print("settings.toml edited: hotkey \(settings.hotkey) (\(combination.symbols)), theme dark")

    guard core.setSetting(SettingKey.theme, to: "purple") == .invalid,
        core.setSetting(SettingKey.theme, to: "light") == .saved,
        let saved = try? String(contentsOfFile: defaults.path, encoding: .utf8),
        saved.contains("theme = \"light\""), saved.contains("search_engine = \"kagi\"")
    else { return "changing the theme should keep the rest of the file" }
    print("theme changed through the core to light; the rest of the file kept")

    // The settings window's model, recording a hotkey the core refuses, then one it takes.
    guard let window = SettingsModel(core: core, home: NSHomeDirectory()) else {
        return "the settings window has no settings"
    }
    window.startRecordingHotKey()
    window.recordHotKey(keyCode: 40, modifiers: [])  // K alone
    guard window.isRecordingHotKey, let refused = window.notice?.text else {
        return "the core should refuse K alone as the hotkey"
    }
    window.recordHotKey(keyCode: 40, modifiers: [.control, .option])
    guard !window.isRecordingHotKey, window.settings.hotkey == "Control+Option+K" else {
        return "Control-Option-K should be the hotkey: \(window.settings.hotkey)"
    }
    print("settings window: K alone refused (\(refused)); ⌃⌥K recorded")

    // A Snippet made there, filled in with what this Mac writes for the date.
    window.addSnippet(text: "{date}, {time}, {isodate}")
    window.snippetEdit?.snippet.name = "Now"
    window.saveSnippet()
    let filling = SnippetFilling()
    guard window.notice == nil, let filled = core.fillSnippet(named: "Now", with: filling),
        filled.text == "\(filling.date), \(filling.time), \(filling.isoDate)"
    else { return "a Snippet should be saved and filled in: \(window.settings.snippets)" }
    print("snippet: saved and filled in as \(filled.text)")
    return nil
}

/// Walks through first-run setup in a data folder made for the check, as a
/// person would, with macOS's answers stood in for: past the welcome, ⌘Space chosen, Spotlight
/// turned off, folders allowed but one, the clipboard kept for a week and
/// starting at login, then checks the core saved each answer and recorded
/// setup as finished. Returns what went wrong, or nil.
@MainActor
func checkSetup(_ controller: AppController) -> String? {
    let core = controller.core
    let files = FileManager.default
    let data = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-setup-\(UUID().uuidString)", isDirectory: true)
    defer { try? files.removeItem(at: data) }
    guard core.setDataDirectory(data.path), core.setupDue(),
        let settings = SettingsModel(core: core, home: "/Users/you")
    else { return "setup should be due in a new data folder" }

    var spotlightOn = true
    var indexingStarted = false
    let folders = ["Desktop", "Documents", "Downloads"].map {
        SetupModel.ProtectedFolder(name: $0, path: "/Users/you/\($0)")
    }
    let setup = SetupModel(
        settings: settings, folders: folders,
        senses: SetupModel.Senses(
            spotlightHoldsCommandSpace: { spotlightOn },
            startIndexing: { indexingStarted = true },
            checkAccess: { path, done in done(!path.hasSuffix("Downloads")) },
            openKeyboardSettings: {}, openPrivacySettings: {},
            finish: { core.finishSetup() }))

    guard setup.page == .welcome, setup.canContinue else {
        return "setup should open with the welcome page: \(setup.page)"
    }
    setup.goForward()
    setup.chooseHotKey(.commandSpace)
    setup.hotKeyApplied(.registered)
    setup.goForward()
    guard setup.page == .spotlight, setup.spotlightHoldsCommandSpace else {
        return "choosing ⌘Space should lead to the Spotlight page: \(setup.page)"
    }
    spotlightOn = false
    setup.checkSpotlight()
    setup.goForward()
    guard setup.page == .files, !indexingStarted, !setup.canContinue else {
        return "indexing should wait for Allow Access on the files page"
    }
    setup.allowAccess()
    guard indexingStarted, setup.anyDenied, setup.access(folders[0]) == .allowed else {
        return "Allow Access should start indexing and tick each folder"
    }
    setup.goForward()
    guard setup.page == .clipboard, !setup.canContinue else {
        return "the clipboard question should be answered before going on"
    }
    setup.setKeepsClipboardHistory(true)
    setup.setClipboardKeepDays(7)
    setup.goForward()
    setup.setStartsAtLogin(true)
    guard core.setupDue() else { return "setup should be due until its last page" }
    setup.goForward()
    guard setup.page == .done, setup.isFinished, !core.setupDue(),
        let saved = core.settings(), saved.hotkey == "Command+Space",
        saved.keepsClipboardHistory == true, saved.clipboardKeepDays == 7, saved.startsAtLogin
    else { return "setup should save every answer and be finished: \(String(describing: core.settings()))" }
    print("setup: ⌘Space, Spotlight off, Downloads denied, clipboard 7 days, start at login; \(setup.tryItText)")
    return nil
}

/// Lists this Mac's settings pages as the app does, and finds one through the
/// settings Scope, entered and left. Returns what went wrong, or nil.
@MainActor
func checkSettingsPages(_ controller: AppController) -> String? {
    let count = controller.loadSettingsPages()
    let names = controller.settings.pages().map(\.name)
    print("settings pages found: \(count): \(names.joined(separator: ", "))")
    let facts = controller.settings.facts
    print(
        "this Mac, as settings pages ask: "
            + facts.keys.sorted().map { "\($0) \(facts[$0]!)" }.joined(separator: ", "))
    // A page this Mac hides would open System Settings on its first page.
    if facts["device.trackpad"] == false, names.contains("Trackpad") {
        return "Trackpad is listed on a Mac without a trackpad: \(names)"
    }
    guard count > 0 else {
        let folder = SettingsCatalogue.systemExtensionsFolder
        let points = controller.settings.extensionPoints(in: folder)
        return "no settings pages found; extensions in \(folder.path) by extension point: "
            + "\(points)"
    }
    let model = controller.model
    model.query = "/settings keyboard"
    guard let first = model.results.first, first.kind == .settingsPage, first.name == "Keyboard",
        first.locator.hasPrefix(SettingsCatalogue.urlPrefix)
    else {
        return "Query \"/settings keyboard\" should have the Keyboard page first: \(model.results)"
    }
    guard model.chip?.label == "Settings pages", model.fieldText == "keyboard" else {
        return "\"/settings \" should be entered before \"keyboard\": "
            + "\(String(describing: model.chip)), \"\(model.fieldText)\""
    }
    print(
        "Query \"/settings keyboard\": in \(model.chip?.label ?? ""),"
            + " first Result \(first.name) (\(first.locator))")
    guard model.removeScope(), model.query == "keyboard", model.chip == nil else {
        return "Backspace should leave the Scope and keep \"keyboard\": \"\(model.query)\""
    }
    print("Scope left: Query \"\(model.query)\"")
    model.query = "clip"
    guard model.chip == nil, model.fieldText == "clip", model.results.first?.kind == .scope,
        model.enterScope(), model.chip?.label == "Clipboard history", model.fieldText.isEmpty
    else {
        return "\"clip\" should offer the clipboard history and Tab enter it: \(model.results)"
    }
    model.cancel()
    guard model.query == "clip", model.chip == nil else {
        return "Esc should go back to \"clip\": \"\(model.query)\""
    }
    print("Query \"clip\": Tab searches in the clipboard history; Esc goes back")
    return nil
}

/// Checks Completion and Query History through the app's own core and a
/// model that opens nothing, with what is learned kept in a temporary folder:
/// Terminal chosen for "term" completes "ter", Tab types the rest, and "te"
/// suggests "term" until the history is cleared. Returns what went wrong, or nil.
@MainActor
func checkHelpWhileTyping(_ controller: AppController) -> String? {
    let core = controller.core
    let files = FileManager.default
    let data = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-typing-\(UUID().uuidString)", isDirectory: true)
    defer { try? files.removeItem(at: data) }
    guard core.setDataDirectory(data.path) else { return "the core refused \(data.path)" }

    var opened: [String] = []
    let model = SearchModel(core: core, open: { opened.append($0.name) }, copy: { _ in })
    model.query = "term"
    model.openSelection()
    guard opened == ["Terminal"] else { return "Return on \"term\" should open Terminal: \(opened)" }

    model.query = "ter"
    guard model.results.first?.name == "Terminal", model.completion == "minal" else {
        return "Query \"ter\" should be completed \"minal\": \"\(model.completion)\""
    }
    guard model.acceptCompletion(), model.query == "terminal",
        model.results.first?.name == "Terminal"
    else { return "Tab should type \"terminal\": \"\(model.query)\"" }
    print("Query \"ter\": Completion \"minal\"; Tab: Query \"\(model.query)\"")

    model.query = "te"
    guard model.results.contains(where: { $0.kind == .suggestion && $0.name == "term" }) else {
        return "Query \"te\" should suggest \"term\": \(model.results)"
    }
    core.queryHistoryIsPaused = true
    guard core.queryHistoryIsPaused, core.clearQueryHistory() else {
        return "the query history should pause and clear"
    }
    core.queryHistoryIsPaused = false
    model.query = "te"
    guard !model.results.contains(where: { $0.kind == .suggestion }) else {
        return "a cleared query history should suggest nothing: \(model.results)"
    }
    print("Query \"te\": suggests \"term\" until the query history is cleared")
    return nil
}

/// Checks the Commands through the app's own core: each is found by its name,
/// as a Command, matching it whole, and this Mac has what performs it; and
/// Restart asks before it runs, through a model that records the Command it
/// would run instead of running it. Returns what went wrong, or nil.
@MainActor
func checkCommands(_ controller: AppController) -> String? {
    let model = controller.model
    for command in SystemCommand.allCases {
        model.query = command.name
        // Apps that match come first, and a settings page of the same name
        // ("Lock Screen") matches as well and comes before it until the Command
        // is chosen, as the core ranks them (ferrolight-core tests/commands.rs),
        // so the Command need not be first.
        guard let found = model.results.first(where: { $0.kind == .command }),
            found.name == command.name, found.locator == command.rawValue,
            found.tier == .exactName
        else {
            return "Query \"\(command.name)\" should find the Command by its whole name: "
                + "\(model.results)"
        }
        guard CommandRunner.isAvailable(command) else {
            return "this Mac has nothing that performs \(command.name)"
        }
    }
    let names = SystemCommand.allCases.map(\.name).joined(separator: ", ")
    print("Commands found by their whole names, each with what performs it: \(names)")

    var ran: [SystemCommand] = []
    let recorder = SearchModel(
        core: controller.core, open: { _ in }, copy: { _ in }, run: { ran.append($0) })
    recorder.query = "restart"
    recorder.openSelection()
    guard ran.isEmpty, recorder.confirming?.name == "Restart" else {
        return "Return on Restart should ask first: ran \(ran), asking "
            + "\(String(describing: recorder.confirming))"
    }
    recorder.openSelection()
    guard ran == [.restart] else { return "Return again on Restart should run it: \(ran)" }
    let question = SystemCommand.restart.confirmation?.question ?? ""
    print("Query \"restart\": Return asks \"\(question)\", Return again runs it")
    return nil
}

/// Checks the offer to search the web through the app's own core: a Query
/// that finds nothing on this device ends with it, searching Google for the
/// Query, and Return hands it to be opened, through a model that records what
/// it would open instead of opening a browser. Nothing is learned from it, and
/// a Query that finds an app is not offered it. Returns what went wrong, or nil.
@MainActor
func checkWebSearch(_ controller: AppController) -> String? {
    var opened: [SearchResult] = []
    let recorder = SearchModel(
        core: controller.core, open: { opened.append($0) }, copy: { _ in })
    let query = "zqxwv jkqz"
    let address = "https://www.google.com/search?q=zqxwv+jkqz"
    recorder.query = query
    guard let offer = recorder.results.last, offer.kind == .webSearch, offer.name == query,
        offer.locator == address, offer.note == "Google"
    else {
        return "Query \"\(query)\" should end with a search of the web: \(recorder.results)"
    }
    recorder.select(at: recorder.results.count - 1)
    recorder.openSelection()
    guard opened.map(\.locator) == [address] else {
        return "Return on the web search should open \(address): \(opened)"
    }
    guard !controller.core.recordPick(query: query, result: offer) else {
        return "a web search was recorded as a Pick"
    }
    recorder.query = "saf"
    guard !recorder.results.contains(where: { $0.kind == .webSearch }) else {
        return "Query \"saf\" finds Safari, so it should not offer the web: \(recorder.results)"
    }
    print("Query \"\(query)\": last Result searches Google, opened with Return: \(address)")
    return nil
}

/// Checks the list Command-K opens for the file at `path`, selected: every
/// action a file has, and Open With listing the apps this Mac offers for it,
/// the default first if it has one. Nothing is revealed, copied or opened.
/// Returns what went wrong, or nil.
@MainActor
func checkActions(_ controller: AppController, on path: String) -> String? {
    let model = controller.model
    defer { model.closeActions() }
    guard model.selectedResult?.locator == path, model.toggleActions(),
        let list = model.actionList, list.result.locator == path
    else {
        return "Command-K on \(path) should list what can be done with it: "
            + "\(String(describing: model.actionList))"
    }
    let expected: [ResultAction] = [
        .choose, .revealInFinder, .copyPath, .copyName, .openWith, .setKeys, .togglePreview,
    ]
    guard list.actions == expected else {
        return "Command-K on \(path) should list \(expected): \(list.actions)"
    }
    let defaults = list.apps.filter(\.isDefault)
    guard defaults.count <= 1, defaults.isEmpty || list.apps.first?.isDefault == true else {
        return "Open With should list the default app first, once: \(list.apps)"
    }
    let titles = list.actions.map { $0.title(for: list.result, showsPreview: model.showsPreview) }
        .joined(separator: ", ")
    let apps = list.apps.map { $0.isDefault ? "\($0.name) (default)" : $0.name }
    print("Command-K on the receipt: \(titles); Open With: \(apps.joined(separator: ", "))")
    return nil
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

/// GitHub's answer about the latest release, shaped as the REST API sends it
/// but cut down to the fields the core reads and a few it ignores, for a
/// release tagged `tag`.
func sampleRelease(tag: String, prerelease: Bool = false) -> Data {
    Data(
        #"""
        {"url":"https://api.github.com/repos/dilipbk/searchx/releases/1",
        "html_url":"https://github.com/dilipbk/searchx/releases/tag/\#(tag)",
        "id":1,"tag_name":"\#(tag)","target_commitish":"main","name":"Ferrolight \#(tag)",
        "draft":false,"prerelease":\#(prerelease),"created_at":"2026-12-01T09:12:44Z",
        "published_at":"2026-12-01T09:31:02Z","assets":[{"name":"Ferrolight.app.zip",
        "uploader":{"login":"dilipbk"},"size":7340032}],"body":"What\u2019s new"}
        """#.utf8)
}

/// GitHub's answer, saved on 4 December 2026, while no release was published.
let sampleNoRelease = Data(
    #"{"message":"Not Found","documentation_url":"https://docs.github.com/rest/releases/releases#get-the-latest-release","status":"404"}"#
        .utf8)

/// Checks "Check for Updates…" through the app's own checker and core, handing
/// saved answers from GitHub to the core through the same calls the app makes
/// instead of using the network: it never ran on its own, the address is
/// GitHub's over HTTPS, a newer release, the same release, a pre-release, no
/// release yet and nothing answering are each decided by the core, and this
/// build's own version is one the core can read. Returns what went wrong, or
/// nil.
@MainActor
func checkUpdateCheck(_ controller: AppController) -> String? {
    guard controller.updates.checker.state == .idle, !controller.updates.isVisible else {
        return "the update check should not run until it is chosen"
    }
    guard let url = Core.latestReleaseURL, url.scheme == "https", url.host == "api.github.com"
    else {
        return "the latest-release URL should be GitHub's API over https: "
            + String(describing: Core.latestReleaseURL)
    }
    print("latest release URL: \(url.absoluteString)")
    let version = UpdateChecker.appVersion()
    print("this build's version: \(version) (the core's: \(Core.version))")

    let page = "https://github.com/dilipbk/searchx/releases/tag/v0.2.0"
    let cases: [(String, Int, Data, String, UpdateOutcome)] = [
        ("a newer release", 200, sampleRelease(tag: "v0.2.0"), "0.1.0",
            .newer(version: "0.2.0", page: page)),
        ("the same release", 200, sampleRelease(tag: "v0.2.0"), "0.2.0",
            .upToDate(latest: "0.2.0")),
        ("a pre-release", 200, sampleRelease(tag: "v0.3.0-beta.1", prerelease: true), "0.2.0",
            .upToDate(latest: nil)),
        ("no release yet", 404, sampleNoRelease, version, .noReleaseYet),
        // This build's own version, as a release: the core reads it, so it is
        // this very release, not an older one.
        ("this build's version", 200, sampleRelease(tag: "v\(version)"), version,
            .upToDate(latest: version)),
    ]
    for (what, status, body, current, expected) in cases {
        var asked: [URL] = []
        let checker = UpdateChecker(currentVersion: current) { url, done in
            asked.append(url)
            done(status, body)
        }
        guard checker.check(), asked == [url], checker.state == .finished(expected) else {
            return "\(what) for \(current) should be \(expected): \(checker.state), asked \(asked)"
        }
        print("update check, \(what) for \(current): \(expected)")
    }
    let offline = UpdateChecker(currentVersion: version) { _, done in done(0, Data()) }
    offline.check()
    guard case .finished(.couldNotCheck(.unreachable, let reason)) = offline.state,
        reason.contains("couldn't reach GitHub")
    else {
        return "nothing answering should be unreachable: \(offline.state)"
    }
    print("update check, nothing answering: \(reason)")
    return nil
}

/// A small PNG image of `width` by `height` pixels, with `marker` after its end,
/// where image readers ignore it, so the files on disk can be searched for it.
func markedImage(width: Int, height: Int, marker: String) -> Data? {
    guard
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0),
        let png = bitmap.representation(using: .png, properties: [:])
    else { return nil }
    return png + Data(marker.utf8)
}

/// Checks the clipboard history through the app's own core and search model,
/// with a watcher reading a pasteboard held in memory and a key held in memory,
/// in a temporary folder: never this Mac's pasteboard, keychain or data
/// directory. Returns what went wrong, or nil.
@MainActor
func checkClipboard(_ controller: AppController) -> String? {
    let core = controller.core
    let model = controller.model
    let files = FileManager.default
    let folder = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-clipboard-\(UUID().uuidString)", isDirectory: true)
    defer {
        core.closeClipboard()
        try? files.removeItem(at: folder)
    }

    model.query = "/clipboard "
    guard model.results.map(\.name) == ["Clipboard history is off"] else {
        return "Query \"/clipboard \" should say the history is off before it opens: \(model.results)"
    }
    let keys = InMemoryKeyStore()
    let history = ClipboardHistory(core: core, directory: folder, keys: keys)
    guard history.open() == .opened, (try? keys.key())?.count == 32 else {
        return "the clipboard history did not open with a new key"
    }
    print("clipboard history opened in a temporary folder with a key held in memory")

    // Each copy carries a marker word, looked for in the files on disk below.
    let pasteboard = MemoryPasteboard()
    var clock = Date().addingTimeInterval(-600)
    var recordings: [ClipboardRecording] = []
    let watcher = ClipboardWatcher(
        pasteboard: pasteboard,
        frontmostApp: { ClipboardSourceApp(identifier: "com.apple.TextEdit", name: "TextEdit") },
        now: { clock },
        record: { recordings.append(core.recordClipboard($0)) })
    guard let image = markedImage(width: 40, height: 30, marker: "FERROIMAGE") else {
        return "could not make an image to copy"
    }
    let copies: [[String: Data]] = [
        [PasteboardTypes.plainText: Data("Invoice FERROPLAIN 2291 for March".utf8)],
        [
            PasteboardTypes.plainText: Data("Quarterly FERRORICH review".utf8),
            PasteboardTypes.rtf: Data("{\\rtf1 FERRORTF}".utf8),
            PasteboardTypes.html: Data("<b>FERROHTML</b>".utf8),
        ],
        [PasteboardTypes.png: image],
        [
            PasteboardTypes.fileURL: Data(
                URL(fileURLWithPath: "/Users/ana/Documents/FERROPATH invoice.pdf")
                    .absoluteString.utf8)
        ],
        [
            PasteboardTypes.concealed: Data(),
            PasteboardTypes.plainText: Data("FERROSECRET hunter2".utf8),
        ],
        [PasteboardTypes.plainText: Data("FERROONCE 481516".utf8), PasteboardTypes.transient: Data()],
    ]
    for copy in copies {
        clock = clock.addingTimeInterval(60)
        pasteboard.copy([copy])
        watcher.check()
    }
    let kept = recordings.prefix(4).allSatisfy { recording in
        if case .added = recording { return true }
        return false
    }
    guard recordings.count == 6, kept,
        Array(recordings.suffix(2)) == [.refusedConcealed, .refusedTransient]
    else {
        return "the four copies should be kept and the concealed and transient ones refused: \(recordings)"
    }
    print("copied text, rich text, an image and a file: kept; a concealed and a transient copy: refused")

    let listed = [
        "FERROPATH invoice.pdf", "Image 40 × 30", "Quarterly FERRORICH review",
        "Invoice FERROPLAIN 2291 for March",
    ]
    model.query = "/clipboard "
    guard model.results.map(\.name) == listed,
        model.results.compactMap(\.clipboard?.content) == [.files, .image, .richText, .text],
        model.results.allSatisfy({ $0.clipboard?.sourceApp == "TextEdit" })
    else {
        return "Query \"/clipboard \" should list the four kept copies newest first: \(model.results)"
    }
    print("Query \"/clipboard \": \(model.results.map(\.name).joined(separator: " | "))")

    model.query = "/c invoice"
    guard model.results.map(\.name) == [listed[0], listed[3]] else {
        return "Query \"/c invoice\" should find the file and the invoice: \(model.results)"
    }
    print("Query \"/c invoice\": \(model.results.map(\.name).joined(separator: " | "))")

    model.query = "/clipboard "
    model.select(at: 3)
    guard model.togglePinOfSelection(), model.selectedIndex == 0,
        model.results.first?.name == listed[3], model.results.first?.clipboard?.isPinned == true
    else {
        return "pinning the invoice should list it first: \(model.results)"
    }
    print("pinned \"\(listed[3])\": now first")
    model.select(at: 2)
    guard model.selectedResult?.name == listed[1], model.deleteSelection(),
        model.results.map(\.name) == [listed[3], listed[0], listed[2]]
    else {
        return "deleting the image should leave three entries: \(model.results)"
    }
    print("deleted the image: \(model.results.count) entries left")
    guard model.undoDelete(), model.selectedResult?.name == listed[1], model.results.count == 4,
        model.deleteSelection()
    else {
        return "undoing the delete should list the image where it was: \(model.results)"
    }
    print("undone, the image is back; deleted again")

    let markers = [
        "FERROPLAIN", "FERRORICH", "FERRORTF", "FERROHTML", "FERROIMAGE", "FERROPATH",
        "FERROSECRET", "FERROONCE", "TextEdit",
    ]
    let stored = (try? files.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? []
    guard !stored.isEmpty else { return "the clipboard history left no file in \(folder.path)" }
    for file in stored {
        guard let bytes = try? Data(contentsOf: file) else {
            return "could not read \(file.lastPathComponent)"
        }
        if let marker = markers.first(where: { bytes.range(of: Data($0.utf8)) != nil }) {
            return "\(marker) can be read in \(file.lastPathComponent)"
        }
    }
    print(
        "none of what was copied can be read in \(stored.map(\.lastPathComponent).sorted().joined(separator: ", "))"
    )

    history.close()
    do {
        try keys.save(Data(repeating: 1, count: 32))
    } catch {
        return "could not replace the key held in memory: \(error)"
    }
    guard history.open() == .startedOver else {
        return "opening with another key should erase the history and start over"
    }
    model.query = "/clipboard "
    guard model.results.map(\.name) == ["Nothing copied yet"] else {
        return "the history started over should be empty: \(model.results)"
    }
    print("opened with another key: erased and started over; Query \"/clipboard \": Nothing copied yet")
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

    if let problem = checkActions(controller, on: receipt) {
        return problem
    }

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
            // Before anything opens the data folder or takes the hotkey.
            guard OtherCopies.takeOver() else {
                NSApp.activate()
                OtherCopies.stillRunningAlert().runModal()
                NSApp.terminate(nil)
                return
            }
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
    // scripts/measure-macos.sh: the speed, memory and idle numbers of
    // docs/PERFORMANCE.md, over a folder tree in a workspace of its own.
    if let start = CommandLine.arguments.firstIndex(of: "--measure") {
        // Each line as it is printed, even into a pipe, so progress shows as it happens.
        setvbuf(stdout, nil, _IOLBF, 0)
        let options: MeasureOptions
        do {
            options = try MeasureOptions(arguments: Array(CommandLine.arguments[(start + 1)...]))
        } catch {
            print("measure failed: \(error)")
            exit(2)
        }
        if options.writesTreeOnly {
            exit(PerformanceMeasurement.writeTree(options))
        }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        // The icons Finder shows, as a normal launch uses, each one timed.
        let parts = KeystrokeParts()
        guard let controller = AppController(icons: IconProvider.workspace.timed(parts.recordIcon)) else {
            print("measure failed: could not create the core")
            exit(1)
        }
        let measurement = PerformanceMeasurement(
            controller: controller, options: options, parts: parts)
        Task { @MainActor in
            exit(await measurement.run())
        }
        app.run()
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
