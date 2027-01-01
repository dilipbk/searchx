import FerrolightCore
import Foundation

/// A Snippet of the settings: a text saved once, pasted by its name, its Keyword
/// or its hotkey (ADR 0021).
public struct Snippet: Equatable, Sendable {
    /// The name shown and searched for, such as "Address", which no other has.
    public var name: String
    /// What it pastes, with its placeholders as written. Never logged.
    public var text: String
    /// The one word that finds it at once, such as "addr"; empty for none.
    public var keyword: String
    /// The keys that paste it into any app, as the file writes them; empty for none.
    public var hotkey: String

    public init(name: String, text: String, keyword: String = "", hotkey: String = "") {
        self.name = name
        self.text = text
        self.keyword = keyword
        self.hotkey = hotkey
    }
}

/// What the placeholders of a Snippet are filled in with. The core finds them;
/// how this Mac writes a date only the interface knows.
public struct SnippetFilling: Equatable, Sendable {
    public var date: String
    public var time: String
    public var isoDate: String
    /// The text on the clipboard; nil leaves `{clipboard}` as written.
    public var clipboard: String?

    /// The date and time `now` as this Mac writes them.
    public init(
        now: Date = Date(), clipboard: String? = nil, locale: Locale = .autoupdatingCurrent,
        timeZone: TimeZone = .autoupdatingCurrent
    ) {
        func text(_ date: Date.FormatStyle.DateStyle, _ time: Date.FormatStyle.TimeStyle) -> String {
            now.formatted(
                Date.FormatStyle(
                    date: date, time: time, locale: locale, calendar: locale.calendar,
                    timeZone: timeZone)
            )
            // macOS puts a narrow space before AM and PM, which many a form refuses.
            .replacingOccurrences(of: "\u{202F}", with: " ")
        }
        date = text(.abbreviated, .omitted)
        time = text(.omitted, .shortened)
        isoDate = now.formatted(Date.ISO8601FormatStyle(timeZone: timeZone).year().month().day())
        self.clipboard = clipboard
    }
}

/// The text of a Snippet, filled in.
public struct FilledSnippet: Equatable, Sendable {
    public let text: String
    /// Whether it has `{clipboard}` in it, filled in or not.
    public let asksForClipboard: Bool
}

extension Core {
    /// Changes the Snippet of the settings called `name` to `snippet`, or removes
    /// it for nil; with no `name`, adds `snippet`. When it is refused, the
    /// settings' `refusal` says why. Writes one small file.
    @discardableResult
    public func changeSnippet(named name: String?, to snippet: Snippet?) -> SettingChange {
        let parts = [
            name ?? "", snippet?.name ?? "", snippet?.text ?? "", snippet?.keyword ?? "",
            snippet?.hotkey ?? "",
        ]
        let code = Self.withTexts(parts) { texts, _ -> UInt32 in
            guard let texts else { return UInt32(FERROLIGHT_SET_SETTING_FAILED) }
            let given = FerrolightSnippet(
                name: texts[1].text, name_len: texts[1].len,
                text: texts[2].text, text_len: texts[2].len,
                keyword: texts[3].text, keyword_len: texts[3].len,
                hotkey: texts[4].text, hotkey_len: texts[4].len)
            return withUnsafePointer(to: given) {
                ferrolight_core_change_snippet(
                    handle, texts[0].text, texts[0].len, snippet == nil ? nil : $0)
            }
        }
        return SettingChange(code: code)
    }

    /// The text of the Snippet called `name` with its placeholders filled in;
    /// nil if there is none.
    public func fillSnippet(named name: String, with filling: SnippetFilling) -> FilledSnippet? {
        let parts = [name, filling.date, filling.time, filling.isoDate, filling.clipboard ?? ""]
        let filled = Self.withTexts(parts) { texts, _ -> OpaquePointer? in
            guard let texts else { return nil }
            let given = FerrolightFilling(
                date: texts[1].text, date_len: texts[1].len,
                time: texts[2].text, time_len: texts[2].len,
                iso_date: texts[3].text, iso_date_len: texts[3].len,
                // Null, which leaves `{clipboard}` as written, for an empty text too.
                clipboard: texts[4].text, clipboard_len: texts[4].len)
            return withUnsafePointer(to: given) {
                ferrolight_core_fill_snippet(handle, texts[0].text, texts[0].len, $0)
            }
        }
        guard let filled else { return nil }
        defer { ferrolight_snippet_text_free(filled) }
        var length = 0
        let text = Self.string(ferrolight_snippet_text(filled, &length), length)
        return FilledSnippet(
            text: text, asksForClipboard: ferrolight_snippet_text_asks_for_clipboard(filled))
    }
}
