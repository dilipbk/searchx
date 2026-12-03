//! Reading a response from the exchange-rate source: Frankfurter's
//! `/v2/providers/ecb/rates`, the European Central Bank's reference rates.
//!
//! The response is a JSON array with one object per currency, such as
//! `{"date":"2026-12-02","base":"EUR","quote":"USD","rate":1.0856}`: the units
//! of `quote` that one unit of `base` bought on `date`. JSON is read here by a
//! small reader of its own rather than a dependency, since this is the only JSON
//! the core reads.

use jiff::civil::Date;

use crate::ExchangeRates;

/// The largest response read; the source's is about 2 KB.
const MAX_RESPONSE: usize = 1 << 20;

/// How deeply arrays and objects may nest; the source's nest two deep.
const MAX_DEPTH: usize = 8;

/// The exchange rates in a response from the source, or nothing if the bytes
/// are not such a response.
///
/// Every entry must have the same base currency. An entry without a date, a
/// currency code or a positive rate is left out, and the response is refused
/// if no other currency remains. The rates are dated by the earliest date among
/// them, so none is older than the note on an answer says.
pub(crate) fn exchange_rates(response: &[u8]) -> Option<ExchangeRates> {
    if response.len() > MAX_RESPONSE {
        return None;
    }
    let text = std::str::from_utf8(response).ok()?;
    let Value::Array(entries) = Reader::new(text).document()? else {
        return None;
    };
    let mut base: Option<String> = None;
    let mut date: Option<Date> = None;
    let mut rates = Vec::with_capacity(entries.len());
    for entry in &entries {
        let Value::Object(fields) = entry else {
            return None;
        };
        let field = |name: &str| fields.iter().find(|(key, _)| key == name).map(|(_, v)| v);
        let Some(Value::String(entry_base)) = field("base") else {
            return None;
        };
        let entry_base = entry_base.to_ascii_uppercase();
        if !is_code(&entry_base) || base.as_ref().is_some_and(|base| *base != entry_base) {
            return None;
        }
        base = Some(entry_base.clone());
        let (
            Some(Value::String(entry_date)),
            Some(Value::String(quote)),
            Some(&Value::Number(rate)),
        ) = (field("date"), field("quote"), field("rate"))
        else {
            continue;
        };
        let Ok(entry_date) = entry_date.parse::<Date>() else {
            continue;
        };
        let quote = quote.to_ascii_uppercase();
        if !is_code(&quote) || quote == entry_base || !(rate.is_finite() && rate > 0.0) {
            continue;
        }
        date = Some(date.map_or(entry_date, |date| date.min(entry_date)));
        rates.push((quote, rate));
    }
    let (Some(base), Some(date)) = (base, date) else {
        return None;
    };
    Some(ExchangeRates::new(date, &base, rates))
}

/// Whether `text` reads as a currency code: a few ASCII letters.
fn is_code(text: &str) -> bool {
    (3..=5).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphabetic())
}

/// A JSON value.
#[derive(Debug)]
enum Value {
    Null,
    Bool,
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

/// Reads one JSON document from the front of a text; `None` on anything that is
/// not JSON.
struct Reader<'a> {
    bytes: &'a [u8],
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Reader<'a> {
        Reader {
            bytes: text.as_bytes(),
            text,
            at: 0,
        }
    }

    /// The whole text as one value, with nothing but white space around it.
    fn document(mut self) -> Option<Value> {
        let value = self.value(0)?;
        self.skip_space();
        (self.at == self.bytes.len()).then_some(value)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    /// Consumes `byte` after any white space, or returns `None`.
    fn expect(&mut self, byte: u8) -> Option<()> {
        self.skip_space();
        (self.peek() == Some(byte)).then(|| self.at += 1)
    }

    /// Consumes `word` exactly, or returns `None`.
    fn word(&mut self, word: &str) -> Option<()> {
        let end = self.at.checked_add(word.len())?;
        (self.bytes.get(self.at..end)? == word.as_bytes()).then(|| self.at = end)
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_space();
        match self.peek()? {
            b'[' => self.array(depth),
            b'{' => self.object(depth),
            b'"' => self.string().map(Value::String),
            b't' => self.word("true").map(|()| Value::Bool),
            b'f' => self.word("false").map(|()| Value::Bool),
            b'n' => self.word("null").map(|()| Value::Null),
            b'-' | b'0'..=b'9' => self.number().map(Value::Number),
            _ => None,
        }
    }

    fn array(&mut self, depth: usize) -> Option<Value> {
        self.expect(b'[')?;
        let mut values = Vec::new();
        if self.expect(b']').is_some() {
            return Some(Value::Array(values));
        }
        loop {
            values.push(self.value(depth + 1)?);
            if self.expect(b']').is_some() {
                return Some(Value::Array(values));
            }
            self.expect(b',')?;
        }
    }

    fn object(&mut self, depth: usize) -> Option<Value> {
        self.expect(b'{')?;
        let mut fields = Vec::new();
        if self.expect(b'}').is_some() {
            return Some(Value::Object(fields));
        }
        loop {
            self.skip_space();
            let key = self.string()?;
            self.expect(b':')?;
            fields.push((key, self.value(depth + 1)?));
            if self.expect(b'}').is_some() {
                return Some(Value::Object(fields));
            }
            self.expect(b',')?;
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.at += 1;
        let mut string = String::new();
        loop {
            // Copy everything up to the next quote or escape at once.
            let start = self.at;
            while !matches!(self.peek()?, b'"' | b'\\') {
                if self.peek()? < 0x20 {
                    return None;
                }
                self.at += 1;
            }
            string.push_str(&self.text[start..self.at]);
            let byte = self.peek()?;
            self.at += 1;
            if byte == b'"' {
                return Some(string);
            }
            let escaped = self.peek()?;
            self.at += 1;
            string.push(match escaped {
                b'"' => '"',
                b'\\' => '\\',
                b'/' => '/',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => self.escaped_character()?,
                _ => return None,
            });
        }
    }

    /// The character of a `\u` escape whose four hex digits come next, reading a
    /// second escape for the low half of a surrogate pair.
    fn escaped_character(&mut self) -> Option<char> {
        let first = self.hex4()?;
        if !(0xD800..0xDC00).contains(&first) {
            return char::from_u32(first);
        }
        self.word("\\u")?;
        let second = self.hex4()?;
        if !(0xDC00..0xE000).contains(&second) {
            return None;
        }
        char::from_u32(0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00))
    }

    fn hex4(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at.checked_add(4)?)?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(digits, 16).ok()
    }

    /// A number as JSON writes one: `-`, an integer part with no leading zero, an
    /// optional fraction and an optional exponent.
    fn number(&mut self) -> Option<f64> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek()? {
            b'0' => self.at += 1,
            b'1'..=b'9' => self.digits(),
            _ => return None,
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            self.digits();
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            self.digits();
        }
        self.text[start..self.at].parse().ok()
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.at += 1;
        }
    }
}
