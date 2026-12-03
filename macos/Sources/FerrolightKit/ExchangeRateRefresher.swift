import Foundation

/// Downloads the exchange rates when the core says they are due: the only
/// network request Ferrolight makes.
///
/// The core decides when a download is due and reads what comes back (ADR 0004);
/// this only asks it, now and then, and does the request. It sends a plain GET to
/// the one URL the core gives, with no cookies, no cache, no identifiers and a
/// generic User-Agent and language, and nothing at all while downloading is not
/// allowed. A failure is only logged; the next check, about an hour later, tries
/// again if the rates are still due.
@MainActor
public final class ExchangeRateRefresher {
    /// Fetches the URL and calls back, on any thread, with the body of a
    /// successful response, or nil.
    public typealias Fetch = (_ url: URL, _ completion: @escaping @Sendable (Data?) -> Void) -> Void

    /// How often the core is asked whether a download is due.
    public static let checkEvery: TimeInterval = 60 * 60

    private let core: Core
    private let isAllowed: () -> Bool
    private let fetch: Fetch
    private var timer: Timer?
    private var downloading = false

    /// Asks `core` whether the rates are due and fetches them with `fetch`, only
    /// while `isAllowed` says downloading is on.
    public init(
        core: Core, isAllowed: @escaping () -> Bool,
        fetch: @escaping Fetch = ExchangeRateRefresher.download
    ) {
        self.core = core
        self.isAllowed = isAllowed
        self.fetch = fetch
    }

    /// Checks now, then every `checkEvery` seconds until stopped.
    public func start() {
        check()
        guard timer == nil else { return }
        let timer = Timer(timeInterval: Self.checkEvery, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { _ = self?.check() }
        }
        // A few minutes either way do not matter; let the system batch the wake-up.
        timer.tolerance = 5 * 60
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    public func stop() {
        timer?.invalidate()
        timer = nil
    }

    /// Downloads the rates and hands them to the core if downloading is allowed,
    /// no download is under way and the core says they are due. Returns whether
    /// a download started. With a `fetch` that calls back at once, the rates are
    /// in the core when this returns.
    @discardableResult
    public func check() -> Bool {
        guard isAllowed(), !downloading, core.exchangeRatesAreDue(),
            let url = Core.exchangeRatesURL
        else { return false }
        downloading = true
        let core = self.core
        fetch(url) { [weak self] response in
            if let response, !core.acceptExchangeRates(response) {
                NSLog(
                    "Ferrolight could not use the exchange rates downloaded (%@ bytes)",
                    String(response.count))
            }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.downloading = false }
            }
        }
        return true
    }

    /// Sends a plain GET to `url` in a session that keeps nothing, and calls back
    /// with the body of a 200 response, or nil after logging what went wrong.
    nonisolated public static func download(
        _ url: URL, completion: @escaping @Sendable (Data?) -> Void
    ) {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.timeoutIntervalForRequest = 30
        configuration.timeoutIntervalForResource = 60
        let session = URLSession(configuration: configuration)
        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        request.httpShouldHandleCookies = false
        // Generic values in place of the system's, which would name this Mac's
        // system version and the person's languages.
        request.setValue("Ferrolight", forHTTPHeaderField: "User-Agent")
        request.setValue("en", forHTTPHeaderField: "Accept-Language")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        let task = session.dataTask(with: request) { data, response, error in
            if let error {
                NSLog(
                    "Ferrolight could not download the exchange rates: %@",
                    error.localizedDescription)
                completion(nil)
                return
            }
            let status = (response as? HTTPURLResponse)?.statusCode ?? 0
            guard status == 200, let data else {
                NSLog(
                    "Ferrolight could not download the exchange rates: HTTP status %@",
                    String(status))
                completion(nil)
                return
            }
            completion(data)
        }
        task.resume()
        // The session ends once its one request has.
        session.finishTasksAndInvalidate()
    }
}
