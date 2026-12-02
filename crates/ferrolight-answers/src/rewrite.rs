//! The rewrite step in front of the engine: it turns a Query into the expression
//! the engine should evaluate, fixing what the engine reads differently from a
//! person.

use crate::gate::is_function;
use crate::tokens::{self, Kind, Lexeme, Token};
use crate::ExchangeRates;

/// A token the rewrite step owns, so it can change and insert them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    kind: Kind,
    text: String,
}

impl Piece {
    fn symbol(text: &str) -> Piece {
        Piece {
            kind: Kind::Symbol,
            text: text.to_string(),
        }
    }

    fn word(text: &str) -> Piece {
        Piece {
            kind: Kind::Word,
            text: text.to_string(),
        }
    }

    fn space() -> Piece {
        Piece {
            kind: Kind::Space,
            text: " ".to_string(),
        }
    }

    fn is(&self, symbol: &str) -> bool {
        self.kind == Kind::Symbol && self.text == symbol
    }

    fn is_word(&self, words: &[&str]) -> bool {
        self.kind == Kind::Word && words.iter().any(|w| w.eq_ignore_ascii_case(&self.text))
    }
}

impl Lexeme for Piece {
    fn kind(&self) -> Kind {
        self.kind
    }

    fn text(&self) -> &str {
        &self.text
    }
}

/// What the engine should evaluate, and how its answer is written.
pub(crate) struct Expression {
    pub(crate) text: String,
    /// The base the answer is written in, when the Query asks for one other than ten.
    pub(crate) base: Option<u32>,
}

/// The expression the engine should evaluate for these tokens. The exchange
/// rates tell which words are currencies.
pub(crate) fn rewrite(tokens: &[Token], rates: Option<&ExchangeRates>) -> Expression {
    let mut pieces: Vec<Piece> = tokens
        .iter()
        .map(|token| Piece {
            kind: token.kind,
            text: token.text.to_string(),
        })
        .collect();
    let conversion = tokens::conversion(tokens);
    let base = conversion.and_then(|index| target_base(&pieces, index));
    if let Some(index) = conversion {
        name_temperature_scales(&mut pieces, index);
    }
    write_times_signs(&mut pieces);
    write_percent_signs(&mut pieces);
    name_data_sizes(&mut pieces);
    name_currency_symbols(&mut pieces);
    name_currencies(&mut pieces);
    read_pounds_as_money(&mut pieces, rates);
    bracket_angle_arguments(&mut pieces);
    bracket_powered_calls(&mut pieces);
    apply_added_percentages(&mut pieces);
    divide_other_percentages(&mut pieces);
    let mut text: String = pieces.iter().map(|piece| piece.text.as_str()).collect();
    if conversion.is_none() && pieces.iter().any(is_prefixed_number) {
        // The engine would answer in the base of the first number; a person
        // who wants that base says so ("to hex").
        text = format!("({text}) to decimal");
    }
    Expression { text, base }
}

/// `3 x 4` becomes `3 * 4`; the lexer has already told this `x` from a letter.
fn write_times_signs(pieces: &mut [Piece]) {
    for piece in pieces.iter_mut() {
        if piece.is("x") || piece.is("X") {
            piece.text = "*".to_string();
        }
    }
}

/// `15 percent of 80` becomes `15% of 80`, which the percentage rules below then
/// read like any other.
fn write_percent_signs(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].is_word(&["percent"]) {
            if let Some(number) =
                previous_solid(pieces, index).filter(|&number| pieces[number].kind == Kind::Number)
            {
                pieces[index] = Piece::symbol("%");
                pieces.drain(number + 1..index);
                index = number + 1;
            }
        }
        index += 1;
    }
}

/// The engine's name for a data size or rate typed all in lower case. The engine
/// reads `mb` as millibits and `gb` as gigabits; a person means megabytes and
/// gigabytes. Written with capitals (`Mb`), a unit is left as typed.
fn data_size(word: &str) -> Option<&'static str> {
    Some(match word {
        "kb" => "kB",
        "mb" => "MB",
        "gb" => "GB",
        "tb" => "TB",
        "pb" => "PB",
        "kib" => "KiB",
        "mib" => "MiB",
        "gib" => "GiB",
        "tib" => "TiB",
        "mbps" => "Mbps",
        "gbps" => "Gbps",
        "tbps" => "Tbps",
        _ => return None,
    })
}

/// `1.5 gb in mb` becomes `1.5 GB in MB`.
fn name_data_sizes(pieces: &mut [Piece]) {
    for piece in pieces.iter_mut().filter(|piece| piece.kind == Kind::Word) {
        if let Some(unit) = data_size(&piece.text) {
            piece.text = unit.to_string();
        }
    }
}

/// `€50`, `€ 50`, `50€` and `50 €` become `50 EUR`. The engine would read `€50`
/// as one unknown name.
fn name_currency_symbols(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        let code = match pieces[index].kind {
            Kind::Symbol => tokens::currency_symbol(&pieces[index].text),
            _ => None,
        };
        if let Some(code) = code {
            let number_after = next_solid(pieces, index + 1)
                .filter(|&i| pieces[i].kind == Kind::Number && i <= index + 2);
            let number_before = previous_solid(pieces, index)
                .is_some_and(|i| pieces[i].kind == Kind::Number && i + 2 >= index);
            if let Some(number) = number_after {
                // The number moves in front, then the code.
                pieces.splice(number + 1..number + 1, [Piece::space(), Piece::word(code)]);
                pieces.drain(index..number);
                index += 2;
            } else if number_before {
                pieces[index] = Piece::word(code);
                if pieces[index - 1].kind != Kind::Space {
                    pieces.insert(index, Piece::space());
                    index += 1;
                }
            }
        }
        index += 1;
    }
}

/// The ISO 4217 code for a currency name. The engine knows dollars and euros
/// itself, but answers in the name typed; the code is what an answer shows.
fn currency_name(word: &str) -> Option<&'static str> {
    Some(match word.to_ascii_lowercase().as_str() {
        "dollar" | "dollars" => "USD",
        "euro" | "euros" => "EUR",
        "yen" => "JPY",
        "yuan" | "renminbi" => "CNY",
        _ => return None,
    })
}

/// `100 dollars in yen` becomes `100 USD in JPY`.
fn name_currencies(pieces: &mut [Piece]) {
    for piece in pieces.iter_mut().filter(|piece| piece.kind == Kind::Word) {
        if let Some(code) = currency_name(&piece.text) {
            piece.text = code.to_string();
        }
    }
}

/// Names of the pound sterling that are also, or only, a mass.
const POUNDS: &[&str] = &["pound", "pounds", "sterling"];

/// "Pound" is a mass (`5 pounds to kg`) unless the other side of the conversion
/// is a currency, one the exchange rates have: `100 pounds to usd` and
/// `10 usd in pounds` mean sterling. `lb` is only ever a mass. Runs after
/// currency names have become codes.
fn read_pounds_as_money(pieces: &mut [Piece], rates: Option<&ExchangeRates>) {
    let Some(conversion) = tokens::conversion(pieces) else {
        return;
    };
    let (Some(source), Some(target)) = (
        previous_solid(pieces, conversion),
        next_solid(pieces, conversion + 1),
    ) else {
        return;
    };
    let is_money = |piece: &Piece| {
        piece.kind == Kind::Word && rates.is_some_and(|rates| rates.has(&piece.text))
    };
    if pieces[source].is_word(POUNDS) && is_money(&pieces[target]) {
        pieces[source].text = "GBP".to_string();
    } else if is_money(&pieces[source]) && pieces[target].is_word(POUNDS) {
        pieces[target].text = "GBP".to_string();
    }
}

/// True for a number written with a base prefix, such as `0xff` or `0b1010`.
fn is_prefixed_number(piece: &Piece) -> bool {
    let bytes = piece.text.as_bytes();
    piece.kind == Kind::Number
        && bytes.len() > 2
        && bytes[0] == b'0'
        && matches!(bytes[1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
}

/// The base the conversion word at `conversion` asks for, such as 16 for
/// `255 to hex`; nothing for decimal or a unit.
fn target_base(pieces: &[Piece], conversion: usize) -> Option<u32> {
    let target = next_solid(pieces, conversion + 1)?;
    let base = match pieces[target].text.to_ascii_lowercase().as_str() {
        "hex" | "hexadecimal" => 16,
        "bin" | "binary" => 2,
        "oct" | "octal" => 8,
        "ternary" => 3,
        "senary" | "seximal" => 6,
        "base" => {
            let number = next_solid(pieces, target + 1)?;
            pieces[number].text.parse().ok()?
        }
        _ => return None,
    };
    (base != 10).then_some(base)
}

/// The engine's name for a temperature scale written the short way a person
/// types it. Only used when both sides of a conversion are temperatures, since
/// alone `c` is the speed of light and `f` a femto prefix.
fn temperature_scale(word: &str) -> Option<&'static str> {
    match word.to_ascii_lowercase().as_str() {
        "c" | "°c" | "celsius" | "centigrade" => Some("°C"),
        "f" | "°f" | "fahrenheit" => Some("°F"),
        "k" | "°k" | "kelvin" | "kelvins" => Some("K"),
        _ => None,
    }
}

/// `100 f to c` and `100 degrees f in c` become `100 °F to °C`.
fn name_temperature_scales(pieces: &mut Vec<Piece>, conversion: usize) {
    let Some(source) = previous_solid(pieces, conversion) else {
        return;
    };
    let Some(target) = next_solid(pieces, conversion + 1) else {
        return;
    };
    let (Some(from), Some(to)) = (
        temperature_scale(&pieces[source].text),
        temperature_scale(&pieces[target].text),
    ) else {
        return;
    };
    if pieces[source].kind != Kind::Word || pieces[target].kind != Kind::Word {
        return;
    }
    pieces[source].text = from.to_string();
    pieces[target].text = to.to_string();
    // "degrees" before either scale says nothing more.
    for index in [target, source] {
        if let Some(before) = previous_solid(pieces, index) {
            if matches!(
                pieces[before].text.to_ascii_lowercase().as_str(),
                "degrees" | "degree" | "deg"
            ) {
                pieces.drain(before..index);
            }
        }
    }
}

/// Any other percentage is a fraction: `200 * 15%` is 30, where the engine would
/// write 3000%. A `%` followed by an operand is left alone: `15% of 80` is the
/// engine's own, and `10 % 3` is a remainder.
fn divide_other_percentages(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].is("%") {
            let followed_by_operand = next_solid(pieces, index + 1).is_some_and(|after| {
                matches!(pieces[after].kind, Kind::Number | Kind::Word) || pieces[after].is("(")
            });
            let first = previous_solid(pieces, index).and_then(|last| {
                if pieces[last].kind == Kind::Number {
                    Some(last)
                } else if pieces[last].is(")") {
                    matching_open(pieces, last)
                } else {
                    None
                }
            });
            if let (false, Some(first)) = (followed_by_operand, first) {
                pieces[index] = Piece::symbol("/100)");
                pieces.insert(first, Piece::symbol("("));
                index += 1;
            }
        }
        index += 1;
    }
}

/// `120 + 15%` means 120 plus 15% of 120, so 138; the engine would read 120.15.
/// The same for `-`. The percentage applies to everything on its left, back to
/// the start of its bracket, so `100 + 10% + 10%` is 121.
fn apply_added_percentages(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if let Some(added) = added_percentage(pieces, index) {
            let left: String = pieces[added.left.clone()]
                .iter()
                .map(|p| p.text.as_str())
                .collect();
            let percentage: String = pieces[added.percentage.clone()]
                .iter()
                .map(|p| p.text.as_str())
                .collect();
            let replacement = format!(
                "({}) * (1 {} ({})/100)",
                left.trim(),
                added.operator,
                percentage
            );
            let start = added.left.start;
            pieces.splice(
                start..=index,
                [Piece {
                    kind: Kind::Word,
                    text: replacement,
                }],
            );
            index = start;
        }
        index += 1;
    }
}

/// Where the parts of `left ± percentage%` lie, for the `%` at `percent`.
struct AddedPercentage {
    left: std::ops::Range<usize>,
    operator: char,
    percentage: std::ops::Range<usize>,
}

fn added_percentage(pieces: &[Piece], percent: usize) -> Option<AddedPercentage> {
    if !pieces[percent].is("%") {
        return None;
    }
    // The percentage ends its term: nothing but `)`, `+`, `-` or the end follows.
    if let Some(after) = next_solid(pieces, percent + 1) {
        if !(pieces[after].is(")") || pieces[after].is("+") || pieces[after].is("-")) {
            return None;
        }
    }
    let last = previous_solid(pieces, percent)?;
    let first = if pieces[last].kind == Kind::Number {
        last
    } else if pieces[last].is(")") {
        matching_open(pieces, last)?
    } else {
        return None;
    };
    let operator_index = previous_solid(pieces, first)?;
    let operator = match pieces[operator_index].text.as_str() {
        "+" if pieces[operator_index].kind == Kind::Symbol => '+',
        "-" | "−" if pieces[operator_index].kind == Kind::Symbol => '-',
        _ => return None,
    };
    // A binary operator: an operand ends just before it.
    let before = previous_solid(pieces, operator_index)?;
    if pieces[before].is("(") || pieces[before].kind == Kind::Symbol && !pieces[before].is(")") {
        return None;
    }
    Some(AddedPercentage {
        left: group_start(pieces, operator_index)..operator_index,
        operator,
        percentage: first..last + 1,
    })
}

/// The index just after the unclosed `(` that encloses `index`, or 0.
fn group_start(pieces: &[Piece], index: usize) -> usize {
    let mut depth = 0usize;
    for i in (0..index).rev() {
        if pieces[i].is(")") {
            depth += 1;
        } else if pieces[i].is("(") {
            if depth == 0 {
                return i + 1;
            }
            depth -= 1;
        }
    }
    0
}

/// The index of the last piece before `before` that is not white space.
fn previous_solid(pieces: &[Piece], before: usize) -> Option<usize> {
    (0..before).rev().find(|&i| pieces[i].kind != Kind::Space)
}

/// The index of the `(` that the `)` at `close` closes.
fn matching_open(pieces: &[Piece], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in (0..=close).rev() {
        if pieces[i].is(")") {
            depth += 1;
        } else if pieces[i].is("(") {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// Units of angle.
const ANGLES: &[&str] = &["°", "deg", "degree", "degrees", "rad", "radian", "radians"];

/// `sin 30°` means `sin(30°)`; the engine would read `(sin 30)°`.
fn bracket_angle_arguments(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].kind == Kind::Word && is_function(&pieces[index].text) {
            let number = next_solid(pieces, index + 1).filter(|&i| pieces[i].kind == Kind::Number);
            let angle = number
                .and_then(|n| next_solid(pieces, n + 1))
                .filter(|&i| pieces[i].is_word(ANGLES));
            if let (Some(number), Some(angle)) = (number, angle) {
                pieces.insert(angle + 1, Piece::symbol(")"));
                pieces.insert(number, Piece::symbol("("));
                index = angle + 2;
            }
        }
        index += 1;
    }
}

/// `sin(x)^2` means `(sin(x))^2`; the engine would read `sin((x)^2)`.
fn bracket_powered_calls(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].kind == Kind::Word && is_function(&pieces[index].text) {
            if let Some(open) = next_solid(pieces, index + 1).filter(|&i| pieces[i].is("(")) {
                if let Some(close) = matching_close(pieces, open) {
                    if next_solid(pieces, close + 1).is_some_and(|i| starts_power(pieces, i)) {
                        pieces.insert(close + 1, Piece::symbol(")"));
                        pieces.insert(index, Piece::symbol("("));
                        index += 1;
                    }
                }
            }
        }
        index += 1;
    }
}

/// True when a power operator, `^` or `**`, starts at `index`.
fn starts_power(pieces: &[Piece], index: usize) -> bool {
    pieces[index].is("^")
        || (pieces[index].is("*") && pieces.get(index + 1).is_some_and(|p| p.is("*")))
}

/// The index of the first piece at or after `from` that is not white space.
fn next_solid(pieces: &[Piece], from: usize) -> Option<usize> {
    (from..pieces.len()).find(|&i| pieces[i].kind != Kind::Space)
}

/// The index of the `)` that closes the `(` at `open`.
fn matching_close(pieces: &[Piece], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, piece) in pieces.iter().enumerate().skip(open) {
        if piece.is("(") {
            depth += 1;
        } else if piece.is(")") {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}
