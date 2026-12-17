import Foundation
import XCTest

@testable import FerrolightKit

/// Listing settings pages from bundles laid out as macOS lays them out, in a
/// temporary folder.
final class SettingsCatalogueTests: XCTestCase {
    /// Writes a bundle at `relative` in `folder` with `info` as its Info.plist
    /// and, if given, `localised` as its `table` loctable.
    @discardableResult
    private func bundle(
        _ relative: String, in folder: TempFolder, info: [String: Any],
        localised: [String: [String: String]]? = nil, table: String = "InfoPlist"
    ) throws -> URL {
        let contents = URL(fileURLWithPath: try folder.folder(relative + "/Contents/Resources"))
            .deletingLastPathComponent()
        try (info as NSDictionary).write(to: contents.appendingPathComponent("Info.plist"))
        if let localised {
            try (localised as NSDictionary).write(
                to: contents.appendingPathComponent("Resources/\(table).loctable"))
        }
        return URL(fileURLWithPath: folder.at(relative))
    }

    /// The Info.plist of a page of System Settings that can be opened by its
    /// URL, with `settings` among its settings attributes.
    private func page(
        _ name: String?, identifier: String?, settings: [String: Any] = [:]
    ) -> [String: Any] {
        var attributes = settings
        attributes["allowsXAppleSystemPreferencesURLScheme"] =
            attributes["allowsXAppleSystemPreferencesURLScheme"] ?? true
        var info: [String: Any] = [
            "EXAppExtensionAttributes": [
                "EXExtensionPointIdentifier": SettingsCatalogue.extensionPoint,
                "SettingsExtensionAttributes": attributes,
            ]
        ]
        info["CFBundleDisplayName"] = name
        info["CFBundleIdentifier"] = identifier
        return info
    }

    /// Shown only on a Mac with `fact`, and hidden on one without it, as the
    /// Trackpad page says.
    private func onlyWith(_ fact: String) -> [String: Any] {
        [
            "representations": [
                ["predicate": "\(fact) == YES"],
                ["predicate": "\(fact) != YES", "hidden": true],
            ]
        ]
    }

    private func catalogue(
        extensions: TempFolder, panes: TempFolder? = nil, languages: [String] = ["en"],
        facts: [String: Bool] = [:], preferences: [String: Bool] = [:]
    ) -> SettingsCatalogue {
        SettingsCatalogue(
            extensionFolders: [URL(fileURLWithPath: extensions.path)],
            paneFolders: panes.map { [URL(fileURLWithPath: $0.path)] } ?? [],
            languages: languages, facts: facts, preference: { key, domain in
                preferences["\(domain) \(key)"]
            })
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
                "NSExtension": [
                    "NSExtensionPointIdentifier": SettingsCatalogue.extensionPoint,
                    "NSExtensionAttributes": [
                        "SettingsExtensionAttributes": [
                            "allowsXAppleSystemPreferencesURLScheme": true
                        ]
                    ],
                ],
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

    // Pages as System Settings shows them on this Mac.

    func testAPageThisMacHidesIsLeftOutAndOneItShowsIsListed() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "TrackpadExtension.appex", in: extensions,
            info: page(
                "Trackpad", identifier: "com.apple.Trackpad-Settings.extension",
                settings: onlyWith("device.trackpad")))
        try bundle(
            "CDs & DVDs Settings Extension.appex", in: extensions,
            info: page(
                "CDs & DVDs", identifier: "com.apple.CD-DVD-Settings.extension",
                settings: onlyWith("device.cddvd")))

        // A Mac mini with no trackpad and no disc drive.
        XCTAssertEqual(
            catalogue(
                extensions: extensions,
                facts: ["device.trackpad": false, "device.cddvd": false]
            ).pages(), [])
        XCTAssertEqual(
            catalogue(
                extensions: extensions,
                facts: ["device.trackpad": true, "device.cddvd": false]
            ).pages().map(\.name), ["Trackpad"])
    }

    func testAPageIsNamedAsItsSidebarNamesItOnThisMacTranslated() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "PowerPreferences.appex", in: extensions,
            info: page(
                "PowerPreferences", identifier: "com.apple.Battery-Settings.extension",
                settings: [
                    "representations": [
                        [
                            "predicate": "powersource.battery != YES",
                            "sidebar-name": "ENERGY_SAVER_PREF_TITLE",
                        ],
                        [
                            "predicate": "powersource.battery == YES",
                            "sidebar-name": "BATTERY_PREF_TITLE",
                        ],
                    ]
                ]),
            localised: [
                "en": ["ENERGY_SAVER_PREF_TITLE": "Energy", "BATTERY_PREF_TITLE": "Battery"],
                "de": ["ENERGY_SAVER_PREF_TITLE": "Energie", "BATTERY_PREF_TITLE": "Batterie"],
            ],
            table: "Localizable")

        XCTAssertEqual(
            catalogue(extensions: extensions, facts: ["powersource.battery": false])
                .pages().map(\.name), ["Energy"])
        XCTAssertEqual(
            catalogue(extensions: extensions, facts: ["powersource.battery": true])
                .pages().map(\.name), ["Battery"])
        XCTAssertEqual(
            catalogue(
                extensions: extensions, languages: ["de-DE"], facts: ["powersource.battery": true]
            ).pages().map(\.name), ["Batterie"])
    }

    func testASidebarNameWrittenOutIsShownAndAKeyNoTableHoldsIsNot() throws {
        let extensions = try TempFolder("settings-extensions")
        let touchID: [String: Any] = [
            "representations": [
                ["predicate": "user.isguest == YES", "hidden": true],
                ["predicate": "device.touchID != YES", "sidebar-name": "Login Password"],
                ["predicate": "device.touchID == YES", "sidebar-name": "Touch ID & Password"],
            ]
        ]
        try bundle(
            "Touch ID & Password.appex", in: extensions,
            info: page(
                "Touch ID & Password", identifier: "com.apple.Touch-ID-Settings.extension",
                settings: touchID))
        try bundle(
            "Untranslated.appex", in: extensions,
            info: page(
                "Untranslated", identifier: "com.example.untranslated",
                settings: [
                    "representations": [
                        ["predicate": "user.isguest != YES", "sidebar-name": "NO_SUCH_KEY"]
                    ]
                ]))

        let mini = catalogue(
            extensions: extensions, facts: ["user.isguest": false, "device.touchID": false])
        XCTAssertEqual(mini.pages().map(\.name), ["Login Password", "Untranslated"])
        let guest = catalogue(
            extensions: extensions, facts: ["user.isguest": true, "device.touchID": true])
        // The guest sees no Login Password page; nothing hides the other.
        XCTAssertEqual(guest.pages().map(\.name), ["Untranslated"])
    }

    func testAPageShownByAPreferenceIsListedOnlyWhileItIsOn() throws {
        let extensions = try TempFolder("settings-extensions")
        let read = [["key": "showGCPrefsPane", "domain": "com.apple.GameController"]]
        try bundle(
            "GameControllerMacSettings.appex", in: extensions,
            info: page(
                "Game Controllers", identifier: "com.apple.Game-Controller-Settings.extension",
                settings: [
                    "representations": [
                        ["values_from_preferences": read, "predicate": "showGCPrefsPane == YES"],
                        [
                            "values_from_preferences": read, "predicate": "showGCPrefsPane != YES",
                            "hidden": true,
                        ],
                    ]
                ]))

        XCTAssertEqual(catalogue(extensions: extensions).pages(), [])
        XCTAssertEqual(
            catalogue(
                extensions: extensions,
                preferences: ["com.apple.GameController showGCPrefsPane": true]
            ).pages().map(\.name), ["Game Controllers"])
    }

    func testAPredicateOnSomethingNotKnownLeavesThePageAsItIs() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "SiriPreferenceExtension.appex", in: extensions,
            info: page(
                "Siri", identifier: "com.apple.Siri-Settings.extension",
                settings: onlyWith("supports.systemAssistantExperience")))

        XCTAssertEqual(catalogue(extensions: extensions).pages().map(\.name), ["Siri"])
    }

    func testAPageThatCannotBeOpenedByItsURLIsLeftOut() throws {
        let extensions = try TempFolder("settings-extensions")
        try bundle(
            "HomePrivacySettingsExtension.appex", in: extensions,
            info: page(
                "Home", identifier: "com.apple.Home.PrivacySettingsExtension",
                settings: ["allowsXAppleSystemPreferencesURLScheme": false]))

        XCTAssertEqual(catalogue(extensions: extensions).pages(), [])
    }

    func testOnlyAPredicateComparingANameWithYesOrNoIsRead() {
        let facts = ["device.mouse": true]
        XCTAssertEqual(SettingsCatalogue.holds("device.mouse == YES", given: facts), true)
        XCTAssertEqual(SettingsCatalogue.holds("device.mouse != YES", given: facts), false)
        XCTAssertEqual(SettingsCatalogue.holds("device.mouse == NO", given: facts), false)
        for predicate in [
            "device.trackpad == YES", "device.mouse == 1", "device.mouse > YES",
            "device.mouse == YES AND device.trackpad == YES", "", "FUNCTION(x, 'y') == YES",
        ] {
            XCTAssertNil(SettingsCatalogue.holds(predicate, given: facts), predicate)
        }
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
