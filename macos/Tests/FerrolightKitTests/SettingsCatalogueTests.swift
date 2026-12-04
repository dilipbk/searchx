import Foundation
import XCTest

@testable import FerrolightKit

/// Listing settings pages from bundles laid out as macOS lays them out, in a
/// temporary folder.
final class SettingsCatalogueTests: XCTestCase {
    /// Writes a bundle at `relative` in `folder` with `info` as its Info.plist
    /// and, if given, `localised` as its InfoPlist.loctable.
    @discardableResult
    private func bundle(
        _ relative: String, in folder: TempFolder, info: [String: Any],
        localised: [String: [String: String]]? = nil
    ) throws -> URL {
        let contents = URL(fileURLWithPath: try folder.folder(relative + "/Contents/Resources"))
            .deletingLastPathComponent()
        try (info as NSDictionary).write(to: contents.appendingPathComponent("Info.plist"))
        if let localised {
            try (localised as NSDictionary).write(
                to: contents.appendingPathComponent("Resources/InfoPlist.loctable"))
        }
        return URL(fileURLWithPath: folder.at(relative))
    }

    /// The Info.plist of a page of System Settings.
    private func page(_ name: String?, identifier: String?) -> [String: Any] {
        var info: [String: Any] = [
            "EXAppExtensionAttributes": [
                "EXExtensionPointIdentifier": SettingsCatalogue.extensionPoint
            ]
        ]
        info["CFBundleDisplayName"] = name
        info["CFBundleIdentifier"] = identifier
        return info
    }

    private func catalogue(
        extensions: TempFolder, panes: TempFolder? = nil, languages: [String] = ["en"]
    ) -> SettingsCatalogue {
        SettingsCatalogue(
            extensionFolders: [URL(fileURLWithPath: extensions.path)],
            paneFolders: panes.map { [URL(fileURLWithPath: $0.path)] } ?? [],
            languages: languages)
    }

    func testThePagesOfSystemSettingsAreListedByNameWithTheURLThatOpensThem() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "SoundSettings.appex", in: extensions,
            info: page("Sound", identifier: "com.apple.Sound-Settings.extension"))
        try bundle(
            "DisplaysExt.appex", in: extensions,
            info: page("Displays", identifier: "com.apple.Displays-Settings.extension"))

        XCTAssertEqual(
            catalogue(extensions: extensions).pages(),
            [
                Item(
                    name: "Displays",
                    locator: "x-apple.systempreferences:com.apple.Displays-Settings.extension"),
                Item(
                    name: "Sound",
                    locator: "x-apple.systempreferences:com.apple.Sound-Settings.extension"),
            ])
    }

    func testExtensionsForOtherThingsAndPagesWithoutANameOrIdentifierAreLeftOut() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "Widget.appex", in: extensions,
            info: [
                "CFBundleDisplayName": "Weather",
                "CFBundleIdentifier": "com.apple.weather.widget",
                "EXAppExtensionAttributes": [
                    "EXExtensionPointIdentifier": "com.apple.widgetkit-extension"
                ],
            ])
        try bundle("Nameless.appex", in: extensions, info: page(nil, identifier: "com.apple.a"))
        try bundle("Anonymous.appex", in: extensions, info: page("Hidden", identifier: nil))
        try bundle(
            "Keyboard.bundle", in: extensions,
            info: page("Keyboard", identifier: "com.apple.Keyboard-Settings.extension"))

        XCTAssertEqual(catalogue(extensions: extensions).pages(), [])
    }

    func testAnExtensionMadeTheOlderWayCountsAndItsBundleNameServesWithoutADisplayName()
        throws
    {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "Trackpad.appex", in: extensions,
            info: [
                "CFBundleName": "Trackpad",
                "CFBundleIdentifier": "com.apple.Trackpad-Settings.extension",
                "NSExtension": ["NSExtensionPointIdentifier": SettingsCatalogue.extensionPoint],
            ])

        XCTAssertEqual(catalogue(extensions: extensions).pages().map(\.name), ["Trackpad"])
    }

    func testNamesAreShownInThePreferredLanguage() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "DisplaysExt.appex", in: extensions,
            info: page("Displays", identifier: "com.apple.Displays-Settings.extension"),
            localised: ["de": ["CFBundleDisplayName": "Monitore"], "en": [:]])

        XCTAssertEqual(
            catalogue(extensions: extensions, languages: ["de-DE"]).pages().map(\.name),
            ["Monitore"])
        XCTAssertEqual(
            catalogue(extensions: extensions, languages: ["en-GB"]).pages().map(\.name),
            ["Displays"])
    }

    func testPanesOtherAppsAddAreListedAfterBySystemSettingsOwnByTheirLabelOnOneLine() throws {
        let extensions = try TempFolder("settings-extensions")
        let panes = try TempFolder("settings-panes")
        try bundle(
            "Sound.appex", in: extensions,
            info: page("Sound", identifier: "com.apple.Sound-Settings.extension"))
        let java = try bundle(
            "JavaControlPanel.prefPane", in: panes,
            info: ["NSPrefPaneIconLabel": "Java\nControl Panel"])
        try bundle("Unlabelled.prefPane", in: panes, info: [:])
        // A name System Settings already lists is listed once.
        try bundle("Sound.prefPane", in: panes, info: ["CFBundleName": "sound"])

        let pages = catalogue(extensions: extensions, panes: panes).pages()

        XCTAssertEqual(pages.map(\.name), ["Sound", "Java Control Panel", "Unlabelled"])
        XCTAssertEqual(URL(string: pages[1].locator)?.path, java.path)
    }

    func testFoldersThatDoNotExistListNothing() {
        let missing = URL(fileURLWithPath: "/nonexistent-\(UUID().uuidString)")
        let catalogue = SettingsCatalogue(
            extensionFolders: [missing], paneFolders: [missing], languages: ["en"])

        XCTAssertEqual(catalogue.pages(), [])
        XCTAssertEqual(catalogue.extensionPoints(in: missing), [:])
    }

    func testExtensionPointsAreCountedForWhenNoPageIsFound() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle("A.appex", in: extensions, info: page("A", identifier: "a"))
        try bundle("B.appex", in: extensions, info: [:])

        XCTAssertEqual(
            catalogue(extensions: extensions).extensionPoints(
                in: URL(fileURLWithPath: extensions.path)),
            [SettingsCatalogue.extensionPoint: 1, "none": 1])
    }
}
