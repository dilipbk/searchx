//! The row that offers to search the web for a Query that finds nothing on
//! this device. It only carries the address for the interface to open when it
//! is chosen: nothing is sent before then.

/// The search engine a web search uses.
const ENGINE: &str = "Google";
/// Its address, to which the Query is added, encoded.
const SEARCH_ADDRESS: &str = "https://www.google.com/search?q=";

/// The words shown before the Query on the row.
pub(crate) const LEAD: &str = "Search the web for";

/// A web search for a Query: what to show, and the address to open.
pub(crate) struct WebSearch {
    /// The Query, without spaces at its ends.
    pub query: String,
    /// The search engine, shown as the row's note.
    pub engine: &'static str,
    /// The address that searches for the Query.
    pub address: String,
}

/// The web search for `query`; none when nothing is typed.
pub(crate) fn web_search(query: &str) -> Option<WebSearch> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    Some(WebSearch {
        query: query.to_string(),
        engine: ENGINE,
        address: format!("{SEARCH_ADDRESS}{}", encode(query)),
    })
}

/// `text` as a form value in an address: letters, digits and `-._~` as they
/// are, spaces as `+`, and every other byte of its UTF-8 as `%` and two
/// hexadecimal digits.
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 3);
    for &byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(char::from(byte));
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreserved_characters_stay_spaces_become_plus_and_everything_else_is_escaped() {
        assert_eq!(encode("Rust-1.0_x~y"), "Rust-1.0_x~y");
        assert_eq!(encode("a b"), "a+b");
        assert_eq!(encode("a+b"), "a%2Bb");
        assert_eq!(encode("é"), "%C3%A9");
        assert_eq!(
            encode("नमस्ते"),
            "%E0%A4%A8%E0%A4%AE%E0%A4%B8%E0%A5%8D%E0%A4%A4%E0%A5%87"
        );
        assert_eq!(encode("\n\t"), "%0A%09");
    }

    #[test]
    fn nothing_typed_is_no_web_search() {
        assert!(web_search("").is_none());
        assert!(web_search(" \t ").is_none());
    }
}
