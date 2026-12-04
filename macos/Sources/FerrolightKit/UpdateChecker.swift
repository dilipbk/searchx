import Combine
import Foundation
import FerrolightCore

/// Why checking for updates found nothing either way.
public enum UpdateProblem: Equatable, Sendable {
    /// Nothing answered: the Mac is offline, or GitHub could not be reached.
    case unreachable
    /// GitHub had too many checks from this network.
    case rateLimited
    /// GitHub answered with an error instead of the release.
    case refused
    /// GitHub's answer was not a release that can be read.
    case unreadable
}

/// What checking for updates found, as the core decided it (ADR 0004).
public enum UpdateOutcome: Equatable, Sendable {
    /// Nothing newer than this build is published; `latest` is the newest
    /// release's version, when there is one that may be offered.
    case upToDate(latest: String?)
    /// A newer release: its version, and its page on GitHub to open.
    case newer(version: String, page: String)
    /// No release has been published yet.
    case noReleaseYet
    /// The check could not be made; `reason` says why, in the core's words.
    case couldNotCheck(UpdateProblem, reason: String)
}

extension Core {
    /// The address "Check for Updates…" asks: GitHub's latest release of
    /// Ferrolight. Nil only if the core's text is not a URL.
    public static var latestReleaseURL: URL? {
        var length = 0
        return URL(string: string(ferrolight_latest_release_url(&length), length))
    }

    /// The core's own version, the workspace's in Cargo.toml.
    public static var version: String {
        var length = 0
        return string(ferrolight_version(&length), length)
    }

    /// What GitHub's answer to `latestReleaseURL` means for a build of
    /// `current`: its HTTP `status`, 0 when nothing answered, and its body.
    /// Quick, and safe on any thread.
    public static func readLatestRelease(status: Int, response: Data, current: String)
        -> UpdateOutcome
    {
        var current = current
        let check = response.withUnsafeBytes { body in
            current.withUTF8 { version in
                ferrolight_read_latest_release(
                    UInt32(clamping: status), body.bindMemory(to: UInt8.self).baseAddress,
                    body.count, version.baseAddress, version.count)
            }
        }
        // Only if the core failed; it words every reason itself.
        let unreadable = UpdateOutcome.couldNotCheck(.unreadable, reason: unreadableReason)
        guard let check else { return unreadable }
        defer { ferrolight_release_check_free(check) }
        var read = FerrolightReleaseOutcome()
        guard ferrolight_release_check_outcome(check, &read) else { return unreadable }
        let version = string(read.version, read.version_len)
        let reason = string(read.reason, read.reason_len)
        switch read.outcome {
        case UInt32(FERROLIGHT_RELEASE_UP_TO_DATE):
            return .upToDate(latest: version.isEmpty ? nil : version)
        case UInt32(FERROLIGHT_RELEASE_NEWER):
            return .newer(version: version, page: string(read.page, read.page_len))
        case UInt32(FERROLIGHT_RELEASE_NO_RELEASE_YET):
            return .noReleaseYet
        case UInt32(FERROLIGHT_RELEASE_UNREACHABLE):
            return .couldNotCheck(.unreachable, reason: reason)
        case UInt32(FERROLIGHT_RELEASE_RATE_LIMITED):
            return .couldNotCheck(.rateLimited, reason: reason)
        case UInt32(FERROLIGHT_RELEASE_REFUSED):
            return .couldNotCheck(.refused, reason: reason)
        default:
            return .couldNotCheck(.unreadable, reason: reason.isEmpty ? unreadableReason : reason)
        }
    }

    private static let unreadableReason =
        "GitHub's answer couldn't be read, so Ferrolight can't tell whether a newer version is out. Try again later."
}

/// "Check for Updates…" (ADR 0006): asks GitHub for the latest release only
/// when `check` is called, which happens only when the person chooses it, and
/// shows what the core decided. Nothing is downloaded or installed.
@MainActor
public final class UpdateChecker: ObservableObject {
    /// Fetches the URL and calls back, on any thread, with the HTTP status and
    /// body of whatever answered, or status 0 and no body if nothing did.
    public typealias Fetch = (
        _ url: URL, _ completion: @escaping @Sendable (_ status: Int, _ body: Data) -> Void
    ) -> Void

    public enum State: Equatable {
        /// Nothing asked yet, or the last check was cancelled.
        case idle
        /// Waiting for GitHub's answer.
        case checking
        case finished(UpdateOutcome)
    }

    @Published public private(set) var state = State.idle
    /// The running build's version, compared with the latest release's.
    public let currentVersion: String
    private let fetch: Fetch
    /// Counts checks, so an answer to one that was cancelled is dropped.
    private var asked = 0

    public init(
        currentVersion: String = UpdateChecker.appVersion(),
        fetch: @escaping Fetch = { UpdateChecker.download($0, completion: $1) }
    ) {
        self.currentVersion = currentVersion
        self.fetch = fetch
    }

    /// The version of the running app: the bundle's CFBundleShortVersionString,
    /// which scripts/bundle-macos-app.sh writes from the workspace's version,
    /// or, for a build run from its build folder (`swift run`) with no bundle,
    /// the core's version, which is that same workspace version.
    nonisolated public static func appVersion(bundle: Bundle = .main) -> String {
        if let version = bundle.object(forInfoDictionaryKey: "CFBundleShortVersionString")
            as? String, !version.isEmpty
        {
            return version
        }
        return Core.version
    }

    /// Asks GitHub for the latest release, unless a check is under way.
    /// Returns whether a request was made. With a `fetch` that calls back at
    /// once on the main thread, the outcome is shown when this returns.
    @discardableResult
    public func check() -> Bool {
        guard state != .checking, let url = Core.latestReleaseURL else { return false }
        asked += 1
        let check = asked
        let current = currentVersion
        state = .checking
        fetch(url) { [weak self] status, body in
            let outcome = Core.readLatestRelease(status: status, response: body, current: current)
            if Thread.isMainThread {
                MainActor.assumeIsolated { self?.finish(check, outcome) }
            } else {
                DispatchQueue.main.async {
                    MainActor.assumeIsolated { self?.finish(check, outcome) }
                }
            }
        }
        return true
    }

    /// Stops waiting for the answer to the check under way; it is dropped.
    public func cancel() {
        guard state == .checking else { return }
        asked += 1
        state = .idle
    }

    private func finish(_ check: Int, _ outcome: UpdateOutcome) {
        guard check == asked, state == .checking else { return }
        state = .finished(outcome)
    }

    /// Sends a plain GET to `url` (see PlainRequest), following redirects, and
    /// calls back with the status and body of whatever answered, an error
    /// included, so the core can tell "no release yet" and a rate limit apart;
    /// or with status 0 and no body when nothing answered.
    nonisolated public static func download(
        _ url: URL, configuration: URLSessionConfiguration = PlainRequest.configuration(),
        completion: @escaping @Sendable (_ status: Int, _ body: Data) -> Void
    ) {
        let session = URLSession(configuration: configuration)
        let request = PlainRequest.request(for: url, accepting: "application/vnd.github+json")
        let task = session.dataTask(with: request) { data, response, error in
            if let error {
                NSLog("Ferrolight could not check for updates: %@", error.localizedDescription)
                completion(0, Data())
                return
            }
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            completion(status, data ?? Data())
        }
        task.resume()
        // The session ends once its one request has.
        session.finishTasksAndInvalidate()
    }
}
