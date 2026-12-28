import XCTest

@testable import FerrolightKit

/// Which places outside the home folder are searched too, on the Mac the tests
/// run on.
final class BuiltInDrivesTests: XCTestCase {
    func testTheSharedFolderIsOneAndTheDriveMacOSStartsFromIsNot() {
        let folders = BuiltInDrives.folders()

        XCTAssertEqual(folders.first, "/Users/Shared")
        XCTAssertFalse(folders.contains("/"), "\(folders)")
        XCTAssertFalse(folders.contains { $0.hasPrefix("/System") }, "\(folders)")
    }

    func testOnlyADriveInsideTheMacIsBuiltIn() {
        let isBuiltIn = BuiltInDrives.isBuiltIn(_:isInternal:isRemovable:)
        XCTAssertTrue(isBuiltIn("/Volumes/Data", true, false))
        // A USB drive, a card in the Mac's own reader, and a server.
        XCTAssertFalse(isBuiltIn("/Volumes/Stick", false, false))
        XCTAssertFalse(isBuiltIn("/Volumes/Card", true, true))
        XCTAssertFalse(isBuiltIn("/Volumes/Server", nil, nil))
        XCTAssertFalse(isBuiltIn("/", true, false))
    }

    /// As macOS itself describes one.
    func testAnOpenDiskImageIsNotOne() throws {
        let folder = FileManager.default.temporaryDirectory
            .appendingPathComponent("ferrolight-image-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let name = "Ferrolight \(ProcessInfo.processInfo.processIdentifier)"
        let image = folder.appendingPathComponent("image.dmg").path
        try run("create", "-size", "10m", "-fs", "APFS", "-volname", name, image)
        try run("attach", "-nobrowse", image)
        let volume = "/Volumes/\(name)"
        defer { try? run("detach", "-force", volume) }
        XCTAssertTrue(FileManager.default.fileExists(atPath: volume))

        // Not hidden from the list, as an image opened in the Finder is not.
        let values = try URL(fileURLWithPath: volume)
            .resourceValues(forKeys: [.volumeIsInternalKey, .volumeIsRemovableKey])
        let (isInternal, isRemovable) = (values.volumeIsInternal, values.volumeIsRemovable)
        XCTAssertFalse(
            BuiltInDrives.isBuiltIn(volume, isInternal: isInternal, isRemovable: isRemovable),
            "internal: \(String(describing: isInternal)), removable: \(String(describing: isRemovable))"
        )
    }

    private func run(_ arguments: String...) throws {
        let hdiutil = try Process.run(
            URL(fileURLWithPath: "/usr/bin/hdiutil"), arguments: arguments + ["-quiet"])
        hdiutil.waitUntilExit()
        XCTAssertEqual(hdiutil.terminationStatus, 0, "hdiutil \(arguments.joined(separator: " "))")
    }
}
