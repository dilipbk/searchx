import XCTest

@testable import FerrolightKit

/// The boundary between Swift and the core, seen through the Swift wrapper. The
/// ranking rules themselves are specified in Rust; these only prove that data
/// crosses the boundary intact in both directions.
final class CoreTests: XCTestCase {
    func testLinkedCoreReportsTheExpectedABIVersion() {
        XCTAssertEqual(Core.abiVersion, Core.expectedABIVersion)
        XCTAssertEqual(Core.abiVersion, 2)
    }

    func testAppsGivenToTheCoreComeBackAsResultsWithNameLocatorKindAndTier() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: [
                Item(name: "Safari", locator: "/Applications/Safari.app"),
                Item(name: "Notes", locator: "/System/Applications/Notes.app"),
            ])

        XCTAssertEqual(
            core.search("saf", limit: 50),
            [
                SearchResult(
                    name: "Safari", locator: "/Applications/Safari.app", kind: .app,
                    tier: .namePrefix)
            ])
    }

    func testResultsKeepTheOrderTheCoreRanksThemIn() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: [
                Item(name: "Notes Helper", locator: "/Applications/Notes Helper.app"),
                Item(name: "Notes", locator: "/Applications/Notes.app"),
            ])

        XCTAssertEqual(
            core.search("notes", limit: 50),
            [
                SearchResult(
                    name: "Notes", locator: "/Applications/Notes.app", kind: .app,
                    tier: .exactName),
                SearchResult(
                    name: "Notes Helper", locator: "/Applications/Notes Helper.app", kind: .app,
                    tier: .namePrefix),
            ])
    }

    func testANonASCIINameLocatorAndQueryCrossIntact() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: [Item(name: "Café Ünïcode 東京", locator: "/Applications/Café 東京.app")])

        XCTAssertEqual(
            core.search("café", limit: 50),
            [
                SearchResult(
                    name: "Café Ünïcode 東京", locator: "/Applications/Café 東京.app", kind: .app,
                    tier: .namePrefix)
            ])
        XCTAssertEqual(core.search("東京", limit: 50).map(\.name), ["Café Ünïcode 東京"])
    }

    func testReplacingTheAppsForgetsTheOldOnes() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])

        core.replaceItems(kind: .app, items: [Item(name: "Notes", locator: "/Applications/Notes.app")])

        XCTAssertEqual(core.search("safari", limit: 50), [])
        XCTAssertEqual(core.search("notes", limit: 50).map(\.locator), ["/Applications/Notes.app"])
    }

    func testTheLimitCapsTheNumberOfResults() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Two", "Notes Three"].map { Item(name: $0, locator: "/\($0)") })

        XCTAssertEqual(core.search("notes", limit: 2).count, 2)
    }

    func testAnEmptyQueryHasNoResults() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])

        XCTAssertEqual(core.search("", limit: 50), [])
    }
}
