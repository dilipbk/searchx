import AppKit
import ServiceManagement
import XCTest

@testable import FerrolightKit

/// How the app applies the settings it applies itself.
final class SettingsAppliersTests: XCTestCase {
    func testEachThemeIsAnAppearanceOrFollowsMacOS() {
        XCTAssertNil(Theme.system.appearance)
        XCTAssertEqual(Theme.light.appearance?.name, .aqua)
        XCTAssertEqual(Theme.dark.appearance?.name, .darkAqua)
    }

    func testTurningStartAtLoginOnSetsUpTheLoginItem() {
        XCTAssertEqual(
            LoginItem.step(wanted: true, status: .notRegistered, atLaunch: false), .register)
        XCTAssertEqual(
            LoginItem.step(wanted: true, status: .notRegistered, atLaunch: true), .register)
        XCTAssertEqual(LoginItem.step(wanted: true, status: .enabled, atLaunch: false), .nothing)
    }

    func testTurningItOnWhenMacOSWantsApprovalOpensSystemSettings() {
        XCTAssertEqual(
            LoginItem.step(wanted: true, status: .requiresApproval, atLaunch: false),
            .openSystemSettings)
        XCTAssertEqual(
            LoginItem.step(wanted: true, status: .requiresApproval, atLaunch: true), .nothing)
    }

    func testTurningItOffRemovesTheLoginItem() {
        XCTAssertEqual(
            LoginItem.step(wanted: false, status: .enabled, atLaunch: false), .unregister)
        XCTAssertEqual(
            LoginItem.step(wanted: false, status: .requiresApproval, atLaunch: false),
            .unregister)
        XCTAssertEqual(
            LoginItem.step(wanted: false, status: .notRegistered, atLaunch: false), .nothing)
    }

    func testAtLaunchALoginItemThePersonTurnedOnInSystemSettingsIsLeftOn() {
        XCTAssertEqual(LoginItem.step(wanted: false, status: .enabled, atLaunch: true), .nothing)
    }

    /// macOS says `notFound`, not `notRegistered`, for an app that never set up
    /// its login item.
    func testAnAppThatNeverSetUpItsLoginItemSetsItUpWhenWanted() {
        for atLaunch in [true, false] {
            XCTAssertEqual(
                LoginItem.step(wanted: true, status: .notFound, atLaunch: atLaunch), .register)
            XCTAssertEqual(
                LoginItem.step(wanted: false, status: .notFound, atLaunch: atLaunch), .nothing)
        }
    }
}
