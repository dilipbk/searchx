import Foundation

/// The two requests Ferrolight makes, the exchange rates and "Check for
/// updates" (ADR 0006), are sent the same way: a plain GET in a session that
/// keeps nothing, with no cookies, no cache, no credentials and generic headers
/// in place of the system's, which would name this Mac's system version and the
/// person's languages.
public enum PlainRequest {
    /// A session configuration that stores nothing and gives up after a minute.
    public static func configuration() -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.timeoutIntervalForRequest = 30
        configuration.timeoutIntervalForResource = 60
        return configuration
    }

    /// A GET for `url` asking for `accepting`, with a generic User-Agent and
    /// language and nothing else.
    public static func request(for url: URL, accepting: String) -> URLRequest {
        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        request.httpShouldHandleCookies = false
        request.setValue("Ferrolight", forHTTPHeaderField: "User-Agent")
        request.setValue("en", forHTTPHeaderField: "Accept-Language")
        request.setValue(accepting, forHTTPHeaderField: "Accept")
        return request
    }
}
