import FerrolightKit
import Foundation

/// A screen state of "Check for Updates…": the version this build reports,
/// and GitHub's answer (its status, 0 for none, and the name of a body saved
/// for the core's tests), or nil while the answer has not come.
struct UpdateCheckState {
    let name: String
    var current = "0.1.0"
    var answer: (status: Int, body: String?)?
}

let updateCheckStates: [UpdateCheckState] = [
    UpdateCheckState(name: "checking", answer: nil),
    UpdateCheckState(name: "up-to-date", current: "0.2.0", answer: (200, "latest-release-v0.2.0.json")),
    UpdateCheckState(name: "newer", answer: (200, "latest-release-v0.2.0.json")),
    UpdateCheckState(name: "no-release-yet", current: "0.0.0", answer: (404, "no-release-404.json")),
    UpdateCheckState(name: "offline", answer: (0, nil)),
    UpdateCheckState(name: "rate-limited", answer: (403, "rate-limited-403.json")),
    UpdateCheckState(name: "refused", answer: (503, nil)),
    UpdateCheckState(name: "unreadable", answer: (200, nil)),
]

/// A response saved for the core's update tests, read from this checkout.
func sampleRelease(_ name: String) throws -> Data {
    let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightSnapshots
        .deletingLastPathComponent()  // Sources
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("crates/ferrolight-updates/tests/fixtures")
        .appendingPathComponent(name)
    return try Data(contentsOf: fixture)
}

/// A checker that the state's answer reaches, read by the real core.
@MainActor
func updateChecker(for state: UpdateCheckState) throws -> UpdateChecker {
    let body: Data
    if let name = state.answer?.body {
        body = try sampleRelease(name)
    } else {
        body = Data("<html><body>Service unavailable</body></html>".utf8)
    }
    let answer = state.answer.map { ($0.status, $0.status == 0 ? Data() : body) }
    return UpdateChecker(currentVersion: state.current) { _, done in
        if let answer { done(answer.0, answer.1) }
    }
}
