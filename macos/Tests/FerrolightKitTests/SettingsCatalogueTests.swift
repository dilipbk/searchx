import XCTest

@testable import FerrolightKit

/// Listing the pages of System Settings: from made-up extensions laid out as
/// macOS lays out its own, and from this Mac's.
final class SettingsCatalogueTests: XCTestCase {
    /// Writes a made-up extension `file` in `folder`: an Info.plist with
    /// `info`, and InfoPlist.strings for each language in `localised`.
    private func writeExtension(
        _ file: String, in folder: TempFolder, info: [String: Any],
        localised: [String: [String: String]] = [:]
    ) throws {
        let contents = URL(fileURLWithPath: folder.at("\(file)/Contents"), isDirectory: true)
        try FileManager.default.createDirectory(at: contents, withIntermediateDirectories: true)
        XCTAssertTrue(
            NSDictionary(dictionary: info).write(
                to: contents.appendingPathComponent("Info.plist"), atomically: true))
        for (language, strings) in localised {
            let lproj = contents.appendingPathComponent("Resources/\(language).lproj")
            try FileManager.default.createDirectory(at: lproj, withIntermediateDirectories: true)
            XCTAssertTrue(
                NSDictionary(dictionary: strings).write(
                    to: lproj.appendingPathComponent("InfoPlist.strings"), atomically: true))
        }
    }

    private func page(_ identifier: String, name: String?) -> [String: Any] {
        var info: [String: Any] = [
            "CFBundleIdentifier": identifier,
            "EXAppExtensionAttributes": [
                "EXExtensionPointIdentifier": "com.apple.Settings.extension.ui"
            ],
        ]
        info["CFBundleDisplayName"] = name
        return info
    }

    func testSettingsExtensionsAreListedByNameWithTheURLThatOpensThem() throws {
        let folder = try TempFolder("settings")
        try writeExtension(
            "Displays.appex", in: folder,
            info: page("com.apple.Displays-Settings.extension", name: "Displays"))
        try writeExtension(
            "Bluetooth.appex", in: folder,
            info: page("com.apple.BluetoothSettings", name: "Bluetooth"))

        let pages = SettingsCatalogue(
            folder: URL(fileURLWithPath: folder.path), languages: ["en"]
        ).pages()

        XCTAssertEqual(
            pages,
            [
                Item(name: "Bluetooth", locator: "x-apple.systempreferences:com.apple.BluetoothSettings"),
                Item(
                    name: "Displays",
                    locator: "x-apple.systempreferences:com.apple.Displays-Settings.extension"),
            ])
    }

    func testOtherExtensionsNamelessOnesAndRepeatsAreLeftOut() throws {
        let folder = try TempFolder("settings-other")
        try writeExtension(
            "Widget.appex", in: folder,
            info: [
                "CFBundleIdentifier": "com.example.widget",
                "CFBundleDisplayName": "Widget",
                "EXAppExtensionAttributes": ["EXExtensionPointIdentifier": "com.apple.widgetkit"],
            ])
        try writeExtension("Nameless.appex", in: folder, info: page("com.example.nameless", name: nil))
        try writeExtension("Sound.appex", in: folder, info: page("com.apple.Sound", name: "Sound"))
        try writeExtension("Sound Copy.appex", in: folder, info: page("com.apple.Sound", name: "Sound"))
        try writeExtension(
            "NotAnExtension.bundle", in: folder, info: page("com.example.bundle", name: "Bundle"))

        let pages = SettingsCatalogue(folder: URL(fileURLWithPath: folder.path)).pages()

        XCTAssertEqual(pages.map(\.name), ["Sound"])
    }

    func testANameIsShownInThePreferredLanguageWhenThePageHasIt() throws {
        let folder = try TempFolder("settings-language")
        try writeExtension(
            "Sound.appex", in: folder, info: page("com.apple.Sound", name: "Sound"),
            localised: ["de": ["CFBundleDisplayName": "Ton"], "en": ["CFBundleDisplayName": "Sound"]])

        let german = SettingsCatalogue(
            folder: URL(fileURLWithPath: folder.path), languages: ["de-DE"]
        ).pages()
        let english = SettingsCatalogue(
            folder: URL(fileURLWithPath: folder.path), languages: ["en-US"]
        ).pages()

        XCTAssertEqual(german.map(\.name), ["Ton"])
        XCTAssertEqual(english.map(\.name), ["Sound"])
    }

    func testAFolderThatCannotBeReadHasNoPages() {
        let pages = SettingsCatalogue(
            folder: URL(fileURLWithPath: "/nowhere/\(UUID().uuidString)")
        ).pages()

        XCTAssertEqual(pages, [])
    }

    /// This Mac's own: the runner that tests this has System Settings.
    func testThisMacsSystemSettingsPagesAreFound() {
        let pages = SettingsCatalogue().pages()
        print("settings pages on this Mac: \(pages.map(\.name))")

        XCTAssertGreaterThan(pages.count, 5)
        XCTAssertTrue(pages.allSatisfy { $0.locator.hasPrefix("x-apple.systempreferences:") })
    }
}
