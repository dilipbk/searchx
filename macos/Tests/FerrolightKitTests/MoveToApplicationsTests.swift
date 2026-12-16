import XCTest

@testable import FerrolightKit

/// The offer to move Ferrolight to Applications, and the move, in folders made
/// for each test, with a folder standing in for the Trash (#186).
@MainActor
final class MoveToApplicationsTests: XCTestCase {
    private let files = FileManager.default
    private var root: URL!
    private var downloads: URL!
    private var system: URL!
    private var home: URL!
    private var trashFolder: URL!

    override func setUpWithError() throws {
        root = files.temporaryDirectory
            .appendingPathComponent("ferrolight-move-\(UUID().uuidString)", isDirectory: true)
            .resolvingSymlinksInPath()
        downloads = root.appendingPathComponent("Downloads", isDirectory: true)
        system = root.appendingPathComponent("Applications", isDirectory: true)
        home = root.appendingPathComponent("home/Applications", isDirectory: true)
        trashFolder = root.appendingPathComponent("Trash", isDirectory: true)
        for folder in [downloads, system, trashFolder] {
            try files.createDirectory(at: folder!, withIntermediateDirectories: true)
        }
    }

    override func tearDownWithError() throws {
        for folder in [system!, downloads!] {
            try? files.setAttributes([.posixPermissions: 0o755], ofItemAtPath: folder.path)
        }
        try files.removeItem(at: root)
    }

    /// Makes an app bundle and returns it.
    @discardableResult
    private func app(
        _ name: String = "Ferrolight.app", in folder: URL, version: String,
        identifier: String = "io.github.dilipbk.ferrolight"
    ) throws -> URL {
        let bundle = folder.appendingPathComponent(name, isDirectory: true)
        let contents = bundle.appendingPathComponent("Contents", isDirectory: true)
        try files.createDirectory(
            at: contents.appendingPathComponent("MacOS"), withIntermediateDirectories: true)
        let plist = ["CFBundleIdentifier": identifier, "CFBundleShortVersionString": version]
        try PropertyListSerialization.data(fromPropertyList: plist, format: .xml, options: 0)
            .write(to: contents.appendingPathComponent("Info.plist"))
        try Data(version.utf8).write(to: contents.appendingPathComponent("MacOS/Ferrolight"))
        return bundle
    }

    private func version(of bundle: URL) -> String? {
        MoveToApplications.info(of: bundle)?["CFBundleShortVersionString"] as? String
    }

    private func offer(
        _ running: URL, keptAt: URL? = nil, version: String = "1.4.0"
    ) -> MoveToApplications? {
        MoveToApplications(
            running: running, keptAt: keptAt ?? running, version: version, folders: [system, home])
    }

    private func trash(_ item: URL) throws -> URL {
        let place = trashFolder.appendingPathComponent(
            "\(UUID().uuidString)-\(item.lastPathComponent)")
        try files.moveItem(at: item, to: place)
        return place
    }

    private func names(_ folder: URL) throws -> [String] {
        try files.contentsOfDirectory(atPath: folder.path).sorted()
    }

    // MARK: When it offers

    func testACopyInDownloadsIsOfferedTheMove() throws {
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        XCTAssertEqual(move.destination.path, system.path + "/Ferrolight.app")
        XCTAssertNil(move.replacedVersion)
    }

    func testACopyInEitherApplicationsFolderIsNotAsked() throws {
        try files.createDirectory(at: home, withIntermediateDirectories: true)
        XCTAssertNil(offer(try app(in: system, version: "1.4.0")))
        XCTAssertNil(offer(try app(in: home, version: "1.4.0")))
        let utilities = system.appendingPathComponent("Utilities", isDirectory: true)
        XCTAssertNil(offer(try app(in: utilities, version: "1.4.0")))
    }

    func testAFolderWhoseNameOnlyStartsLikeApplicationsIsOutside() throws {
        let similar = root.appendingPathComponent("Applications old", isDirectory: true)
        XCTAssertNotNil(offer(try app(in: similar, version: "1.4.0")))
    }

    func testACopyMacOSRunsFromARandomPathIsJudgedByWhereItIsKept() throws {
        let random = try app(
            in: root.appendingPathComponent("AppTranslocation/1/d"), version: "1.4.0")
        XCTAssertNil(offer(random, keptAt: system.appendingPathComponent("Ferrolight.app")))
        XCTAssertNotNil(offer(random, keptAt: downloads.appendingPathComponent("Ferrolight.app")))
    }

    func testLocalBuildsAreNotAsked() throws {
        XCTAssertNil(offer(try app(in: downloads, version: "0.0.0"), version: "0.0.0"))
        XCTAssertNil(offer(downloads), "a program outside a bundle, as with swift run")
    }

    // MARK: Where it goes

    func testGoesWhereAFerrolightAlreadyIs() throws {
        let running = try app("Ferrolight 2.app", in: downloads, version: "1.4.0")
        try app(in: home, version: "1.3.0")
        let move = try XCTUnwrap(offer(running))
        XCTAssertEqual(move.destination.path, home.path + "/Ferrolight.app")
        XCTAssertEqual(move.replacedVersion, "1.3.0")

        try app(in: system, version: "1.2.0")
        XCTAssertEqual(offer(running)?.replacedVersion, "1.2.0", "/Applications comes first")
    }

    func testGoesToTheHomeFolderWhenApplicationsCannotBeChanged() throws {
        try files.setAttributes([.posixPermissions: 0o555], ofItemAtPath: system.path)
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        XCTAssertEqual(move.destination.path, home.path + "/Ferrolight.app")
        try move.move(trash: trash)
        XCTAssertEqual(version(of: move.destination), "1.4.0", "the folder is made if need be")
    }

    // MARK: The move

    func testMovesTheAppAndTrashesTheDownload() throws {
        let running = try app("Ferrolight 2.app", in: downloads, version: "1.4.0")
        let move = try XCTUnwrap(offer(running))
        try move.move(trash: trash)
        XCTAssertEqual(try names(system), ["Ferrolight.app"])
        XCTAssertEqual(version(of: move.destination), "1.4.0")
        XCTAssertEqual(try names(downloads), [])
        XCTAssertEqual(try names(trashFolder).count, 1)
    }

    func testTheReplacedCopyGoesToTheTrash() throws {
        try app(in: system, version: "1.3.0")
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        var trashed: [String?] = []
        try move.move(trash: {
            trashed.append(self.version(of: $0))
            return try self.trash($0)
        })
        XCTAssertEqual(trashed, ["1.3.0", "1.4.0"])
        XCTAssertEqual(version(of: move.destination), "1.4.0")
        XCTAssertEqual(try names(system), ["Ferrolight.app"])
    }

    func testTheMovedCopyIsNoLongerMarkedAsDownloaded() throws {
        let running = try app(in: downloads, version: "1.4.0")
        let mark = Array("0083;00000000;Safari;".utf8)
        for path in [running.path, running.path + "/Contents/MacOS/Ferrolight"] {
            XCTAssertEqual(setxattr(path, "com.apple.quarantine", mark, mark.count, 0, 0), 0)
        }
        let move = try XCTUnwrap(offer(running))
        try move.move(trash: trash)
        for path in [move.destination.path, move.destination.path + "/Contents/MacOS/Ferrolight"] {
            XCTAssertEqual(getxattr(path, "com.apple.quarantine", nil, 0, 0, 0), -1, path)
        }
    }

    func testADownloadThatCannotBeTrashedDoesNotFailTheMove() throws {
        let running = try app(in: downloads, version: "1.4.0")
        let move = try XCTUnwrap(offer(running))
        try move.move(trash: { _ in throw CocoaError(.fileWriteNoPermission) })
        XCTAssertEqual(version(of: move.destination), "1.4.0")
        XCTAssertEqual(version(of: running), "1.4.0")
    }

    func testWithNoKnownPlaceTheDownloadIsLeftWhereItIs() throws {
        let random = try app(in: root.appendingPathComponent("random"), version: "1.4.0")
        let move = try XCTUnwrap(
            MoveToApplications(
                running: random, keptAt: nil, version: "1.4.0", folders: [system, home]))
        try move.move(trash: { _ in
            XCTFail("nothing to put in the Trash")
            return nil
        })
        XCTAssertEqual(version(of: move.destination), "1.4.0")
        XCTAssertEqual(version(of: random), "1.4.0")
    }

    // MARK: When it fails

    func testACopyThatFailsLeavesTheOldOneInPlace() throws {
        let old = try app(in: system, version: "1.3.0")
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        try files.setAttributes([.posixPermissions: 0o555], ofItemAtPath: system.path)
        XCTAssertThrowsError(try move.move(trash: trash))
        XCTAssertEqual(version(of: old), "1.3.0")
        XCTAssertEqual(try names(system), ["Ferrolight.app"])
        XCTAssertEqual(try names(downloads), ["Ferrolight.app"])
    }

    func testAnOldCopyThatCannotBeTrashedStaysAndNothingIsLeftBehind() throws {
        let old = try app(in: system, version: "1.3.0")
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        XCTAssertThrowsError(
            try move.move(trash: { _ in throw CocoaError(.fileWriteNoPermission) }))
        XCTAssertEqual(version(of: old), "1.3.0")
        XCTAssertEqual(try names(system), ["Ferrolight.app"], "no temporary copy")
    }

    func testWhenTheNewCopyCannotTakeItsPlaceTheOldOneIsPutBack() throws {
        let old = try app(in: system, version: "1.3.0")
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        XCTAssertThrowsError(
            try move.move(
                trash: trash, rename: { _, _ in throw CocoaError(.fileWriteUnknown) }))
        XCTAssertEqual(version(of: old), "1.3.0")
        XCTAssertEqual(try names(system), ["Ferrolight.app"])
        XCTAssertEqual(try names(trashFolder), [])
        XCTAssertEqual(try names(downloads), ["Ferrolight.app"])
    }

    func testAnotherAppCalledFerrolightIsNotReplaced() throws {
        let other = try app(in: system, version: "9.0", identifier: "com.example.other")
        let move = try XCTUnwrap(offer(app(in: downloads, version: "1.4.0")))
        XCTAssertNil(move.replacedVersion)
        XCTAssertThrowsError(try move.move(trash: trash)) {
            XCTAssertTrue($0.localizedDescription.contains("another app"), "\($0)")
        }
        XCTAssertEqual(version(of: other), "9.0")
    }

    // MARK: What it says

    func testTheOfferNamesBothVersionsWhenOneIsReplaced() throws {
        let running = try app(in: downloads, version: "1.4.0")
        XCTAssertEqual(
            offer(running)?.offerText,
            "It is in “Downloads” now. Kept in Applications, an update replaces it instead of leaving two copies on this Mac.")
        try app(in: system, version: "1.3.0")
        XCTAssertEqual(
            offer(running)?.offerText,
            "Ferrolight 1.3.0 is already in Applications. It will be replaced by this one, 1.4.0, and moved to the Trash.")
    }

    func testAppManagementIsNamedOnlyWhenItIsWhatRefused() {
        let refused = CocoaError(
            .fileWriteNoPermission,
            userInfo: [NSUnderlyingErrorKey: NSError(domain: NSPOSIXErrorDomain, code: Int(EPERM))])
        let notAllowed = CocoaError(
            .fileWriteNoPermission,
            userInfo: [NSUnderlyingErrorKey: NSError(domain: NSPOSIXErrorDomain, code: Int(EACCES))])
        XCTAssertTrue(MoveToApplications.failureText(refused).contains("App Management"))
        XCTAssertFalse(MoveToApplications.failureText(notAllowed).contains("App Management"))
    }
}
