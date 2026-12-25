import AppKit
import XCTest

@testable import FerrolightKit

/// The icons beside Results: a plain file takes its type's icon, looked up once
/// for every file of that type, while apps, folders and files with an icon of
/// their own are looked up by path, as Finder shows them.
final class IconProviderTests: XCTestCase {
    private let typeIcon = NSImage(size: NSSize(width: 1, height: 1))
    private let pathIcon = NSImage(size: NSSize(width: 2, height: 2))
    private var byPath: [String] = []
    private var byExtension: [String] = []
    private var decided: [String] = []

    private func makeIcons(
        typeIconFor: ((String) -> NSImage?)? = nil, takesTypeIcon: @escaping (String) -> Bool = { _ in true }
    ) -> IconProvider {
        IconProvider.workspace(
            clipboardEntries: nil,
            byPath: { [unowned self] path in
                self.byPath.append(path)
                return self.pathIcon
            },
            byExtension: typeIconFor ?? { [unowned self] (ext: String) -> NSImage? in
                self.byExtension.append(ext)
                return self.typeIcon
            },
            takesTypeIcon: { [unowned self] path in
                self.decided.append(path)
                return takesTypeIcon(path)
            })
    }

    private func result(_ kind: Kind, _ locator: String) -> SearchResult {
        SearchResult(
            name: (locator as NSString).lastPathComponent, locator: locator, kind: kind, tier: .exactName)
    }

    func testFilesOfOneTypeShareOneLookupWhateverTheCaseOfTheirExtension() {
        let icons = makeIcons()
        XCTAssertTrue(icons.icon(for: result(.file, "/a/report 1.pdf")) === typeIcon)
        XCTAssertTrue(icons.icon(for: result(.file, "/b/report 2.PDF")) === typeIcon)
        XCTAssertTrue(icons.icon(for: result(.file, "/c/notes.md")) === typeIcon)
        XCTAssertEqual(byExtension, ["pdf", "md"])
        XCTAssertEqual(byPath, [])
    }

    func testAFileWithAnIconOfItsOwnIsLookedUpByPath() {
        let icons = makeIcons(takesTypeIcon: { $0 != "/a/custom.pdf" })
        XCTAssertTrue(icons.icon(for: result(.file, "/a/custom.pdf")) === pathIcon)
        XCTAssertTrue(icons.icon(for: result(.file, "/a/plain.pdf")) === typeIcon)
        XCTAssertEqual(byPath, ["/a/custom.pdf"])
    }

    func testAppsFoldersAndFilesWithoutAnExtensionAreLookedUpByPath() {
        let icons = makeIcons()
        XCTAssertTrue(icons.icon(for: result(.app, "/Applications/Safari.app")) === pathIcon)
        XCTAssertTrue(icons.icon(for: result(.folder, "/Users/me/Downloads")) === pathIcon)
        XCTAssertTrue(icons.icon(for: result(.file, "/Users/me/Makefile")) === pathIcon)
        XCTAssertEqual(byPath, ["/Applications/Safari.app", "/Users/me/Downloads", "/Users/me/Makefile"])
        XCTAssertEqual(byExtension, [])
    }

    func testEachPathIsDecidedOnceAndKept() {
        let icons = makeIcons()
        for _ in 0..<3 {
            _ = icons.icon(for: result(.file, "/a/report.pdf"))
        }
        XCTAssertEqual(decided, ["/a/report.pdf"])
        XCTAssertEqual(byExtension, ["pdf"])
    }

    func testATypeWithNoIconIsLookedUpByPath() {
        let icons = makeIcons(typeIconFor: { _ in nil })
        XCTAssertTrue(icons.icon(for: result(.file, "/a/odd.zzq")) === pathIcon)
        XCTAssertEqual(byPath, ["/a/odd.zzq"])
    }
}

/// The pictures beside clipboard entries.
@MainActor
final class ClipboardPicturesTests: XCTestCase {
    /// A core whose clipboard history holds a copy of the file at `path`, and
    /// what lists it.
    private func copied(_ path: String, in folder: TempFolder) throws -> (Core, ClipboardDetails) {
        let core = try XCTUnwrap(Core())
        XCTAssertEqual(
            core.openClipboard(directory: folder.path, key: Data(repeating: 7, count: 32)), .opened)
        guard
            case .added = core.recordClipboard(Copied(content: .files([path]), copiedAt: Date()))
        else { throw CocoaError(.fileWriteUnknown) }
        return (core, try XCTUnwrap(core.search("/clipboard ", limit: 1).first?.clipboard))
    }

    func testAnImageFilesPictureIsMadeOnceAndTold() async throws {
        let folder = try TempFolder("clip-picture")
        let (core, entry) = try copied("/a/photo.jpg", in: folder)
        let photo = NSImage(size: NSSize(width: 3, height: 2))
        var asked: [String] = []
        let pictures = ClipboardPictures(
            core: core, appIcon: { _ in NSImage() },
            filePicture: { path in
                asked.append(path)
                return photo
            })
        let made = expectation(forNotification: ClipboardPictures.made, object: nil)

        XCTAssertNil(pictures.picture(for: entry))
        XCTAssertNil(pictures.picture(for: entry))
        await fulfillment(of: [made], timeout: 10)

        XCTAssertTrue(pictures.picture(for: entry) === photo)
        XCTAssertEqual(asked, ["/a/photo.jpg"])
    }

    func testAnAppsPictureIsItsIconAndAnyOtherFileHasNone() throws {
        let folder = try TempFolder("clip-app")
        let icon = NSImage(size: NSSize(width: 1, height: 1))
        let (core, app) = try copied("/a/Notes.app", in: folder)
        let other = try TempFolder("clip-video")
        let (otherCore, video) = try copied("/a/b.mp4", in: other)

        XCTAssertTrue(
            ClipboardPictures(core: core, appIcon: { _ in icon }).picture(for: app) === icon)
        XCTAssertNil(
            ClipboardPictures(core: otherCore, appIcon: { _ in icon }).picture(for: video))
    }

    func testTheFilePictureIsReadFromDiskAndAGoneFileHasNone() async throws {
        let folder = try TempFolder("clip-file")
        let path = folder.path + "/photo.png"
        try pngImage(width: 60, height: 40).write(to: URL(fileURLWithPath: path))

        let picture = await ClipboardPictures.picture(ofFile: path)
        let gone = await ClipboardPictures.picture(ofFile: folder.path + "/gone.png")

        XCTAssertNotNil(picture)
        XCTAssertNil(gone)
    }
}

/// Which files on disk can take their type's icon: plain files only.
final class TakesTypeIconTests: XCTestCase {
    private var folder: URL!

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory
            .appendingPathComponent("ferrolight-icons-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    private func file(_ name: String) throws -> String {
        let path = folder.appendingPathComponent(name).path
        XCTAssertTrue(FileManager.default.createFile(atPath: path, contents: Data("x".utf8)))
        return path
    }

    /// Sets the Finder flags of `path`'s Finder info, as Finder does.
    private func setFinderFlags(_ flags: UInt16, of path: String) throws {
        var info = [UInt8](repeating: 0, count: 32)
        info[8] = UInt8(flags >> 8)
        info[9] = UInt8(flags & 0xFF)
        let status = setxattr(path, "com.apple.FinderInfo", info, info.count, 0, 0)
        XCTAssertEqual(status, 0, "setxattr failed: \(errno)")
    }

    func testAPlainFileTakesItsTypeIcon() throws {
        XCTAssertTrue(IconProvider.takesTypeIcon(try file("plain.pdf")))
    }

    func testAFileWithACustomIconDoesNot() throws {
        let path = try file("custom.pdf")
        try setFinderFlags(0x0400, of: path)
        XCTAssertFalse(IconProvider.takesTypeIcon(path))
    }

    func testAFinderAliasDoesNot() throws {
        let path = try file("alias.pdf")
        try setFinderFlags(0x8000, of: path)
        XCTAssertFalse(IconProvider.takesTypeIcon(path))
    }

    func testOtherFinderFlagsLeaveAPlainFilePlain() throws {
        let path = try file("labelled.pdf")
        try setFinderFlags(0x000E, of: path)  // a colour label
        XCTAssertTrue(IconProvider.takesTypeIcon(path))
    }

    func testALinkAndAFolderDoNot() throws {
        let target = try file("target.pdf")
        let link = folder.appendingPathComponent("link.pdf").path
        try FileManager.default.createSymbolicLink(atPath: link, withDestinationPath: target)
        XCTAssertFalse(IconProvider.takesTypeIcon(link))
        XCTAssertFalse(IconProvider.takesTypeIcon(folder.path))
        XCTAssertFalse(IconProvider.takesTypeIcon(folder.appendingPathComponent("missing.pdf").path))
    }
}
