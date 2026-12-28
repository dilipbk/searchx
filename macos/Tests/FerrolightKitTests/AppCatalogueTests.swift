import XCTest

@testable import FerrolightKit

/// The app catalogue, run against temporary folders holding fake app bundles.
final class AppCatalogueTests: XCTestCase {
    private var root: URL!

    override func setUpWithError() throws {
        root = FileManager.default.temporaryDirectory
            .appendingPathComponent("ferrolight-catalogue-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: root)
    }

    /// Makes a fake app bundle at `relativePath` under the root, with an Info.plist
    /// holding the given keys (none at all when `info` is nil).
    @discardableResult
    private func makeApp(_ relativePath: String, info: [String: String]? = [:]) throws -> URL {
        let app = root.appendingPathComponent(relativePath, isDirectory: true)
        let contents = app.appendingPathComponent("Contents", isDirectory: true)
        try FileManager.default.createDirectory(
            at: contents.appendingPathComponent("MacOS"), withIntermediateDirectories: true)
        if let info {
            let data = try PropertyListSerialization.data(
                fromPropertyList: info, format: .xml, options: 0)
            try data.write(to: contents.appendingPathComponent("Info.plist"))
        }
        return app
    }

    /// Writes `Contents/Resources/<language>.lproj/InfoPlist.strings` into `app`.
    private func localise(_ app: URL, language: String, _ strings: [String: String]) throws {
        let folder = app.appendingPathComponent("Contents/Resources/\(language).lproj")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let text = strings.map { "\"\($0.key)\" = \"\($0.value)\";" }.joined(separator: "\n")
        try Data(text.utf8).write(to: folder.appendingPathComponent("InfoPlist.strings"))
    }

    private func folder(_ relativePath: String) -> URL {
        root.appendingPathComponent(relativePath, isDirectory: true)
    }

    private func path(_ relativePath: String) -> String {
        folder(relativePath).path
    }

    private func apps(
        in folders: [URL], bundles: [URL] = [], languages: [String] = ["en"]
    ) -> Set<InstalledApp> {
        Set(AppCatalogue(folders: folders, bundles: bundles, languages: languages).apps())
    }

    func testListsEachAppAtTheTopOfAFolderWithItsPath() throws {
        try makeApp("Applications/Safari.app", info: ["CFBundleName": "Safari"])
        try makeApp("Applications/Notes.app", info: ["CFBundleName": "Notes"])

        XCTAssertEqual(
            apps(in: [folder("Applications")]),
            [
                InstalledApp(name: "Safari", path: path("Applications/Safari.app")),
                InstalledApp(name: "Notes", path: path("Applications/Notes.app")),
            ])
    }

    func testListsAppsThreeFoldersDownButNoDeeper() throws {
        try makeApp("Applications/Utilities/Terminal.app", info: ["CFBundleName": "Terminal"])
        try makeApp("Applications/Vendor/Suite/Tools/Deep.app", info: ["CFBundleName": "Deep"])
        try makeApp("Applications/Vendor/Suite/Tools/Old/Older.app")

        XCTAssertEqual(
            apps(in: [folder("Applications")]),
            [
                InstalledApp(name: "Terminal", path: path("Applications/Utilities/Terminal.app")),
                InstalledApp(name: "Deep", path: path("Applications/Vendor/Suite/Tools/Deep.app")),
            ])
    }

    func testListsTheAppsXcodeKeepsInsideIt() throws {
        try makeApp("Applications/Xcode.app", info: ["CFBundleName": "Xcode"])
        let instruments = "Applications/Xcode.app/Contents/Applications/Instruments.app"
        let simulator = "Applications/Xcode.app/Contents/Developer/Applications/Simulator.app"
        try makeApp(instruments)
        try makeApp(simulator)

        XCTAssertEqual(
            apps(in: [folder("Applications")]),
            [
                InstalledApp(name: "Xcode", path: path("Applications/Xcode.app")),
                InstalledApp(name: "Instruments", path: path(instruments)),
                InstalledApp(name: "Simulator", path: path(simulator)),
            ])
    }

    func testLooksNowhereElseInsideAnAppAndLeavesOutItsHelpers() throws {
        try makeApp("Applications/Editor.app", info: ["CFBundleName": "Editor"])
        try makeApp("Applications/Editor.app/Contents/Frameworks/Renderer.app")
        try makeApp("Applications/Editor.app/Inner.app")
        try makeApp(
            "Applications/Editor.app/Contents/Applications/Agent.app", info: ["LSUIElement": "1"])

        XCTAssertEqual(apps(in: [folder("Applications")]).map(\.name), ["Editor"])
    }

    func testAFolderLinkedToTheOneItIsInIsNotSearchedAgain() throws {
        try makeApp("Applications/Vendor/Notes.app", info: ["CFBundleName": "Notes"])
        try FileManager.default.createSymbolicLink(
            at: folder("Applications/Vendor/Back"), withDestinationURL: folder("Applications"))

        XCTAssertEqual(
            AppCatalogue(folders: [folder("Applications")], bundles: [], languages: ["en"])
                .apps().map(\.path), [path("Applications/Vendor/Notes.app")])
    }

    func testIgnoresWhatIsNotAnApp() throws {
        try FileManager.default.createDirectory(
            at: folder("Applications/Plugin.bundle"), withIntermediateDirectories: true)
        try Data("text".utf8).write(to: folder("Applications/Read Me.txt"))
        try Data("text".utf8).write(to: folder("Applications/Fake.app"))
        try makeApp("Applications/Notes.app", info: ["CFBundleName": "Notes"])

        XCTAssertEqual(apps(in: [folder("Applications")]).map(\.name), ["Notes"])
    }

    func testPrefersTheDisplayNameToTheBundleName() throws {
        try makeApp(
            "Applications/Notes.app",
            info: ["CFBundleName": "Notes", "CFBundleDisplayName": "Notes and Sketches"])

        XCTAssertEqual(apps(in: [folder("Applications")]).map(\.name), ["Notes and Sketches"])
    }

    func testUsesTheFileNameWhenTheBundleHasNoNames() throws {
        try makeApp("Applications/Nameless Tool.app", info: [:])
        try makeApp("Applications/No Info.app", info: nil)

        XCTAssertEqual(
            apps(in: [folder("Applications")]).map(\.name).sorted(), ["Nameless Tool", "No Info"])
    }

    func testUsesTheFileNameWhenItDiffersFromTheBundlesOwnNames() throws {
        // As Finder does: an app whose file is not named after its bundle (Visual
        // Studio Code calls itself "Code") or that a person renamed shows its file name.
        try makeApp(
            "Applications/Visual Studio Code.app",
            info: ["CFBundleName": "Code", "CFBundleDisplayName": "Code"])

        XCTAssertEqual(apps(in: [folder("Applications")]).map(\.name), ["Visual Studio Code"])
    }

    func testUsesTheDisplayNameLocalisedForThePreferredLanguage() throws {
        let app = try makeApp("Applications/Calculator.app", info: ["CFBundleName": "Calculator"])
        try localise(app, language: "en", ["CFBundleDisplayName": "Calculator"])
        try localise(app, language: "de", ["CFBundleDisplayName": "Rechner"])

        XCTAssertEqual(
            apps(in: [folder("Applications")], languages: ["de-DE", "en"]).map(\.name), ["Rechner"])
        XCTAssertEqual(
            apps(in: [folder("Applications")], languages: ["en"]).map(\.name), ["Calculator"])
    }

    func testFallsBackToTheLocalisedBundleNameWhenThereIsNoDisplayName() throws {
        let app = try makeApp("Applications/Notes.app", info: ["CFBundleName": "Notes"])
        try localise(app, language: "fr", ["CFBundleName": "Notes de Travail"])

        XCTAssertEqual(
            apps(in: [folder("Applications")], languages: ["fr"]).map(\.name), ["Notes de Travail"])
    }

    func testUsesTheLocalisedNameFromALocalisationTable() throws {
        let app = try makeApp("Applications/Calendar.app", info: ["CFBundleName": "Calendar"])
        let resources = app.appendingPathComponent("Contents/Resources")
        try FileManager.default.createDirectory(at: resources, withIntermediateDirectories: true)
        let table: [String: [String: String]] = [
            "en": ["CFBundleDisplayName": "Calendar"],
            "de": ["CFBundleDisplayName": "Kalender"],
        ]
        try PropertyListSerialization.data(fromPropertyList: table, format: .binary, options: 0)
            .write(to: resources.appendingPathComponent("InfoPlist.loctable"))

        XCTAssertEqual(
            apps(in: [folder("Applications")], languages: ["de"]).map(\.name), ["Kalender"])
    }

    func testAMissingFolderIsSkipped() throws {
        try makeApp("Applications/Notes.app", info: ["CFBundleName": "Notes"])

        XCTAssertEqual(
            apps(in: [folder("Nowhere"), folder("Applications")]).map(\.name), ["Notes"])
    }

    func testAnAppReachedThroughTwoFoldersIsListedOnce() throws {
        try makeApp("Applications/Utilities/Terminal.app", info: ["CFBundleName": "Terminal"])

        let listed = AppCatalogue(
            folders: [folder("Applications"), folder("Applications/Utilities")], bundles: [],
            languages: ["en"]
        ).apps()

        XCTAssertEqual(listed.map(\.name), ["Terminal"])
    }

    func testAnAppReachedThroughALinkedFolderIsListedOnce() throws {
        try makeApp("Applications/Notes.app", info: ["CFBundleName": "Notes"])
        try FileManager.default.createSymbolicLink(
            at: folder("Linked"), withDestinationURL: folder("Applications"))

        let listed = AppCatalogue(
            folders: [folder("Applications"), folder("Linked")], bundles: [], languages: ["en"]
        ).apps()

        XCTAssertEqual(listed.map(\.path), [path("Applications/Notes.app")])
    }

    func testTheDefaultFoldersAreWhereMacOSKeepsApps() {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        XCTAssertEqual(
            AppCatalogue.defaultFolders.map(\.path),
            [
                "/Applications",
                "/System/Applications",
                "/System/Applications/Utilities",
                "/System/Library/CoreServices/Applications",
                "/System/Library/CoreServices/Finder.app/Contents/Applications",
                "\(home)/Applications",
            ])
    }

    func testListsAnAppGivenByItsOwnPath() throws {
        // As Finder, which sits among background programs no one opens.
        try makeApp("CoreServices/Finder.app", info: ["CFBundleName": "Finder"])
        try makeApp("CoreServices/Dock.app", info: ["CFBundleName": "Dock"])

        XCTAssertEqual(
            apps(in: [], bundles: [folder("CoreServices/Finder.app")]),
            [InstalledApp(name: "Finder", path: path("CoreServices/Finder.app"))])
    }

    func testAnAppGivenByAPathThatIsNotAnAppIsSkipped() throws {
        try FileManager.default.createDirectory(
            at: folder("CoreServices/Plain"), withIntermediateDirectories: true)
        try makeApp("CoreServices/Finder.app", info: ["CFBundleName": "Finder"])

        XCTAssertEqual(
            apps(
                in: [],
                bundles: [
                    folder("CoreServices/Gone.app"), folder("CoreServices/Plain"),
                    folder("CoreServices/Finder.app"),
                ]
            ).map(\.name), ["Finder"])
    }

    func testAnAppGivenByItsPathAndFoundInAFolderIsListedOnce() throws {
        try makeApp("Applications/Notes.app", info: ["CFBundleName": "Notes"])

        let listed = AppCatalogue(
            folders: [folder("Applications")], bundles: [folder("Applications/Notes.app")],
            languages: ["en"]
        ).apps()

        XCTAssertEqual(listed.map(\.path), [path("Applications/Notes.app")])
    }

    func testTheDefaultBundlesAreTheAppsMacOSKeepsOutsideItsAppFolders() {
        XCTAssertEqual(
            AppCatalogue.defaultBundles.map(\.path), ["/System/Library/CoreServices/Finder.app"])
    }

    /// On the Mac the tests run on, as a person searching "finder" or
    /// "airdrop" would see them.
    func testListsFinderAndTheWindowsItOpensOnThisMac() {
        let listed = AppCatalogue(languages: ["en"]).apps()
        let finder = "/System/Library/CoreServices/Finder.app"

        for app in [
            InstalledApp(name: "Finder", path: finder),
            InstalledApp(name: "AirDrop", path: finder + "/Contents/Applications/AirDrop.app"),
            InstalledApp(name: "Recents", path: finder + "/Contents/Applications/Recents.app"),
        ] {
            XCTAssertTrue(
                listed.contains(app), "\(app.name) is not among the \(listed.count) apps listed")
        }
    }
}
