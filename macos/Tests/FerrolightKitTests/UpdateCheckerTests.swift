import Combine
import XCTest

@testable import FerrolightKit

/// "Check for Updates…": nothing is asked until the person chooses it, the
/// core decides what GitHub's answer means, and the request is sent with
/// nothing about the person. No test here reaches the network: every answer is
/// handed in, or served by a stand-in for the network inside the session.
@MainActor
final class UpdateCheckerTests: XCTestCase {
    private let latestRelease = URL(
        string: "https://api.github.com/repos/dilipbk/searchx/releases/latest")!
    private let page = "https://github.com/dilipbk/searchx/releases/tag/v0.2.0"

    /// A checker for a build of `current` whose requests are answered at once
    /// with `status` and `body`, recording each address asked.
    private func checker(
        _ current: String, answering status: Int, _ body: Data
    ) -> (UpdateChecker, () -> [URL]) {
        var asked: [URL] = []
        let checker = UpdateChecker(currentVersion: current) { url, done in
            asked.append(url)
            done(status, body)
        }
        return (checker, { asked })
    }

    func testTheAddressAskedIsTheLatestReleaseFromTheCore() {
        XCTAssertEqual(Core.latestReleaseURL, latestRelease)
    }

    func testNothingIsAskedUntilACheckIsChosenAndThenOnlyOnce() throws {
        let (checker, asked) = checker("0.1.0", answering: 200, try sampleRelease())

        XCTAssertEqual(checker.state, .idle)
        XCTAssertEqual(asked(), [])
        XCTAssertTrue(checker.check())
        XCTAssertEqual(asked(), [latestRelease])
    }

    func testANewerReleaseIsOfferedWithItsVersionAndPage() throws {
        let (checker, _) = checker("0.1.0", answering: 200, try sampleRelease())

        checker.check()

        XCTAssertEqual(checker.state, .finished(.newer(version: "0.2.0", page: page)))
    }

    func testTheSameReleaseIsUpToDate() throws {
        let (checker, _) = checker("0.2.0", answering: 200, try sampleRelease())

        checker.check()

        XCTAssertEqual(checker.state, .finished(.upToDate(latest: "0.2.0")))
    }

    func testAPreReleaseIsNeverOffered() throws {
        let (checker, _) = checker(
            "0.2.0", answering: 200, try sampleRelease("latest-release-prerelease.json"))

        checker.check()

        XCTAssertEqual(checker.state, .finished(.upToDate(latest: nil)))
    }

    func testNoReleaseYetIsItsOwnOutcome() throws {
        let (checker, _) = checker(
            "0.0.0", answering: 404, try sampleRelease("no-release-404.json"))

        checker.check()

        XCTAssertEqual(checker.state, .finished(.noReleaseYet))
    }

    func testEachProblemComesWithTheCoresReason() throws {
        let rateLimited = try sampleRelease("rate-limited-403.json")
        for (status, body, problem, words) in [
            (0, Data(), UpdateProblem.unreachable, "couldn't reach GitHub"),
            (403, rateLimited, .rateLimited, "too many checks"),
            (502, Data("<html>Bad gateway</html>".utf8), .refused, "error 502"),
            (200, Data("<html>".utf8), .unreadable, "couldn't be read"),
        ] {
            let (checker, _) = checker("0.1.0", answering: status, body)
            checker.check()
            guard case .finished(.couldNotCheck(let found, let reason)) = checker.state else {
                return XCTFail("status \(status): \(checker.state)")
            }
            XCTAssertEqual(found, problem, "status \(status)")
            XCTAssertTrue(reason.contains(words), reason)
        }
    }

    func testWhileCheckingNothingMoreIsAskedAndAnAnswerFromAnotherThreadIsShown() async throws {
        var asked: [URL] = []
        var answer: (@Sendable (Int, Data) -> Void)?
        let checker = UpdateChecker(currentVersion: "0.1.0") { url, done in
            asked.append(url)
            answer = done
        }

        XCTAssertTrue(checker.check())
        XCTAssertEqual(checker.state, .checking)
        XCTAssertFalse(checker.check())
        XCTAssertEqual(asked.count, 1)

        let finished = expectation(description: "the answer is shown")
        let watching = checker.$state.sink { state in
            if case .finished = state { finished.fulfill() }
        }
        let body = try sampleRelease()
        let done = try XCTUnwrap(answer)
        DispatchQueue.global().async { done(200, body) }
        await fulfillment(of: [finished], timeout: 5)
        watching.cancel()
        XCTAssertEqual(checker.state, .finished(.newer(version: "0.2.0", page: page)))
    }

    func testAnAnswerAfterTheCheckWasCancelledIsDropped() throws {
        var answer: (@Sendable (Int, Data) -> Void)?
        let checker = UpdateChecker(currentVersion: "0.1.0") { _, done in answer = done }

        checker.check()
        checker.cancel()
        try XCTUnwrap(answer)(200, try sampleRelease())

        XCTAssertEqual(checker.state, .idle)
    }

    func testABundleNamesItsOwnVersionAndABuildWithoutOneReportsTheCores() throws {
        let folder = try TempFolder("update-version")
        let bundled = URL(fileURLWithPath: folder.at("Bundled.app"))
        let contents = bundled.appendingPathComponent("Contents")
        try FileManager.default.createDirectory(at: contents, withIntermediateDirectories: true)
        let plist: [String: Any] = [
            "CFBundleIdentifier": "io.github.dilipbk.ferrolight.test-\(UUID().uuidString)",
            "CFBundleShortVersionString": "1.4.2",
        ]
        try PropertyListSerialization.data(fromPropertyList: plist, format: .xml, options: 0)
            .write(to: contents.appendingPathComponent("Info.plist"))
        let bare = URL(fileURLWithPath: folder.at("bare"), isDirectory: true)
        try FileManager.default.createDirectory(at: bare, withIntermediateDirectories: true)

        XCTAssertEqual(UpdateChecker.appVersion(bundle: try XCTUnwrap(Bundle(url: bundled))), "1.4.2")
        XCTAssertEqual(UpdateChecker.appVersion(bundle: try XCTUnwrap(Bundle(url: bare))), Core.version)
        XCTAssertFalse(Core.version.isEmpty)
    }

    func testTheRequestIsAPlainGetWithNothingAboutThePerson() throws {
        StubNetwork.answer = .status(404, try sampleRelease("no-release-404.json"))
        let answered = expectation(description: "the stand-in answered")
        let result = Answered()
        UpdateChecker.download(latestRelease, configuration: StubNetwork.configuration()) {
            result.set($0, $1)
            answered.fulfill()
        }
        wait(for: [answered], timeout: 5)

        let request = try XCTUnwrap(StubNetwork.requests.last)
        XCTAssertEqual(request.url, latestRelease)
        XCTAssertEqual(request.httpMethod, "GET")
        XCTAssertEqual(
            request.allHTTPHeaderFields?.keys.sorted(), ["Accept", "Accept-Language", "User-Agent"])
        XCTAssertEqual(request.value(forHTTPHeaderField: "User-Agent"), "Ferrolight")
        XCTAssertEqual(request.value(forHTTPHeaderField: "Accept"), "application/vnd.github+json")
        XCTAssertNil(request.value(forHTTPHeaderField: "Authorization"))
        XCTAssertNil(request.value(forHTTPHeaderField: "Cookie"))
        // An error's body reaches the core with its status: 404 is "no release yet".
        XCTAssertEqual(result.status, 404)
        XCTAssertEqual(result.body, try sampleRelease("no-release-404.json"))
    }

    func testNothingAnsweringIsStatusZero() throws {
        StubNetwork.answer = .failure(URLError(.notConnectedToInternet))
        let answered = expectation(description: "the stand-in failed")
        let result = Answered()
        UpdateChecker.download(latestRelease, configuration: StubNetwork.configuration()) {
            result.set($0, $1)
            answered.fulfill()
        }
        wait(for: [answered], timeout: 5)

        XCTAssertEqual(result.status, 0)
        XCTAssertEqual(result.body, Data())
    }

    func testTheSessionKeepsNothing() {
        let configuration = PlainRequest.configuration()

        XCTAssertNil(configuration.httpCookieStorage)
        XCTAssertNil(configuration.urlCache)
        XCTAssertNil(configuration.urlCredentialStorage)
        XCTAssertFalse(configuration.httpShouldSetCookies)
        XCTAssertEqual(configuration.httpCookieAcceptPolicy, .never)
    }
}

/// What a download called back with, set from the session's thread.
private final class Answered: @unchecked Sendable {
    private let lock = NSLock()
    private var answer: (Int, Data) = (-1, Data())

    func set(_ status: Int, _ body: Data) {
        lock.withLock { answer = (status, body) }
    }

    var status: Int { lock.withLock { answer.0 } }
    var body: Data { lock.withLock { answer.1 } }
}

/// Stands in for the network inside a session: records each request and
/// answers it as told, so nothing leaves this Mac.
final class StubNetwork: URLProtocol {
    enum Answer {
        case status(Int, Data)
        case failure(URLError)
    }

    nonisolated(unsafe) static var answer = Answer.status(200, Data())
    nonisolated(unsafe) static var requests: [URLRequest] = []

    /// The plain configuration, answered by this stand-in alone.
    static func configuration() -> URLSessionConfiguration {
        let configuration = PlainRequest.configuration()
        configuration.protocolClasses = [StubNetwork.self]
        return configuration
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        Self.requests.append(request)
        switch Self.answer {
        case .status(let status, let body):
            let response = HTTPURLResponse(
                url: request.url!, statusCode: status, httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": "application/json"])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: body)
            client?.urlProtocolDidFinishLoading(self)
        case .failure(let error):
            client?.urlProtocol(self, didFailWithError: error)
        }
    }

    override func stopLoading() {}
}

/// A response saved for the core's own tests (see
/// crates/ferrolight-updates/tests/releases.rs), read from this checkout.
func sampleRelease(_ name: String = "latest-release-v0.2.0.json") throws -> Data {
    let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightKitTests
        .deletingLastPathComponent()  // Tests
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("crates/ferrolight-updates/tests/fixtures")
        .appendingPathComponent(name)
    return try Data(contentsOf: fixture)
}
