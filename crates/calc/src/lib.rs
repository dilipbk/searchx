//! Calculator row for the searchx launcher.
//!
//! A launcher evaluates the query on every keystroke, so the hard part is not
//! the arithmetic but deciding *when* to show a calculator row. "The engine
//! returned Ok" is not enough: `42`, `3d` and `2026-12-02` all evaluate. This
//! crate runs each query through three steps:
//!
//! 1. **Gate** ([`gate::looks_like_math`]): only queries that contain an
//!    operator, function or conversion, and whose words are all known maths
//!    words, are evaluated. Date- and phone-like inputs (`2024-05`,
//!    `555-1234`) are excluded. A leading `=` skips the gate.
//! 2. **Rewrite** ([`rewrite::rewrite`]): fixes two fend-core behaviours that
//!    users do not expect. `120 + 15%` becomes 138 instead of 120.15, and
//!    `sin(x)^2` is read as `(sin(x))^2` instead of `sin(x^2)`.
//! 3. **Evaluate** with fend-core, then hide the row if the result just
//!    repeats the query.
//!
//! Currency conversion needs rates: build the calculator with
//! [`Calculator::with_rates`] and keep the [`SharedRates`] up to date from a
//! background thread (see the `searchx-rates` crate). Evaluation only reads
//! the rates already in memory, so typing never waits for the network. A row
//! that used rates carries [`RatesUsed`], whose attribution line the UI must
//! show: the ECB's terms require citing it as the source.
//!
//! The rules come from `research_notes/Cross platform Rust launcher
//! research/calculator_and_ai_answers_addendum.md`, sections C3, C5 and C8.

pub mod gate;
pub mod rewrite;

pub use searchx_rates::{RateTable, SharedRates};

use std::cell::RefCell;
use std::sync::Arc;

/// How long [`Calculator::evaluate`] lets one query run. Everyday queries take
/// well under a millisecond; this only stops inputs like `2^2^22`, which pass
/// the gate but take seconds to compute (12.7 s measured) before the preview
/// filter discards the over-long result.
pub const DEFAULT_TIME_LIMIT: std::time::Duration = std::time::Duration::from_millis(100);

/// Lets the caller cancel an evaluation, for example when the user types the
/// next character. Checked by fend-core while it evaluates: measured on
/// 2026-12-04 with fend-core 1.5.9, a 50 ms [`Deadline`] stopped `50000!`,
/// `2^1000000`, `(2^1000000) * (3^600000)` and `2^2^22` (12.7 s in full)
/// within 0.05 ms of the deadline.
pub trait Interrupt: Sync {
    fn should_interrupt(&self) -> bool;
}

/// Never interrupts.
#[derive(Debug, Default, Clone, Copy)]
pub struct NeverInterrupt;

impl Interrupt for NeverInterrupt {
    fn should_interrupt(&self) -> bool {
        false
    }
}

/// Interrupts once a point in time has passed.
#[derive(Debug, Clone, Copy)]
pub struct Deadline(pub std::time::Instant);

impl Deadline {
    pub fn after(duration: std::time::Duration) -> Self {
        Self(std::time::Instant::now() + duration)
    }
}

impl Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        std::time::Instant::now() >= self.0
    }
}

struct FendInterrupt<'a, I: Interrupt>(&'a I);

impl<I: Interrupt> fend_core::Interrupt for FendInterrupt<'_, I> {
    fn should_interrupt(&self) -> bool {
        self.0.should_interrupt()
    }
}

/// A calculator result to show as a launcher row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcRow {
    /// The query as typed, trimmed.
    pub query: String,
    /// The expression that was evaluated, after the leading `=` was removed
    /// and the rewrite step ran. Useful for debugging and for a "showing
    /// result for …" hint.
    pub expression: String,
    /// The result without fend's `approx. ` prefix, ready to copy.
    pub value: String,
    /// True when fend marked the result as approximate.
    pub approximate: bool,
    /// True when the query started with `=`, which skips the gate.
    pub forced: bool,
    /// Set when the result used exchange rates.
    pub rates: Option<RatesUsed>,
}

/// Which exchange rates a result used, for the attribution line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatesUsed {
    /// The publisher, e.g. "European Central Bank".
    pub source: &'static str,
    /// The publication date, `YYYY-MM-DD`.
    pub date: String,
    /// The line to show under the result, e.g. "Calculated from European
    /// Central Bank reference rates of 2026-12-03".
    pub attribution: String,
}

impl RatesUsed {
    fn from_table(table: &RateTable) -> Self {
        Self {
            source: table.source().name(),
            date: table.date().to_owned(),
            attribution: table.attribution(),
        }
    }
}

thread_local! {
    // The rate table the current evaluation on this thread read, if any.
    // fend calls the handler synchronously on the evaluating thread.
    static RATES_USED: RefCell<Option<Arc<RateTable>>> = const { RefCell::new(None) };
}

/// Answers fend's exchange-rate lookups from the shared table. Never touches
/// the network, so preview evaluation (`is_preview`) is always served from
/// memory, as fend asks.
struct RateHandler(SharedRates);

impl fend_core::ExchangeRateFnV2 for RateHandler {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &fend_core::ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        let table = self
            .0
            .get()
            .ok_or("exchange rates have not been loaded yet")?;
        let rate = table
            .per_base(currency)
            .ok_or_else(|| format!("no {currency} rate from {}", table.source().name()))?;
        RATES_USED.with(|used| *used.borrow_mut() = Some(table));
        Ok(rate)
    }
}

impl CalcRow {
    /// The result as it should be displayed: `≈ value` when approximate.
    pub fn display(&self) -> String {
        if self.approximate {
            format!("≈ {}", self.value)
        } else {
            self.value.clone()
        }
    }
}

/// Evaluates launcher queries. Cheap to create; holds one fend-core context
/// that is never mutated by evaluation, so it can be shared across threads.
#[derive(Clone)]
pub struct Calculator {
    context: fend_core::Context,
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Calculator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calculator").finish_non_exhaustive()
    }
}

impl Calculator {
    /// A calculator without exchange rates: currency queries show no row.
    pub fn new() -> Self {
        Self {
            context: fend_core::Context::new(),
        }
    }

    /// A calculator that converts currencies with whatever table `rates`
    /// holds at the time of each evaluation. Rates can be loaded or replaced
    /// later without rebuilding the calculator.
    pub fn with_rates(rates: SharedRates) -> Self {
        let mut context = fend_core::Context::new();
        context.set_exchange_rate_handler_v2(RateHandler(rates));
        Self { context }
    }

    /// Returns a row for `query`, or `None` when no calculator row should be
    /// shown. Gives up after [`DEFAULT_TIME_LIMIT`].
    pub fn evaluate(&self, query: &str) -> Option<CalcRow> {
        self.evaluate_with_interrupt(query, &Deadline::after(DEFAULT_TIME_LIMIT))
    }

    /// Like [`Calculator::evaluate`], but stops early (returning `None`) when
    /// `interrupt` says so.
    pub fn evaluate_with_interrupt(
        &self,
        query: &str,
        interrupt: &impl Interrupt,
    ) -> Option<CalcRow> {
        let query = query.trim();
        let (forced, body) = match query.strip_prefix('=') {
            Some(rest) => (true, rest.trim()),
            None => (false, query),
        };
        if body.is_empty() || (!forced && !gate::looks_like_math(body)) {
            return None;
        }

        let expression = rewrite::rewrite(body);
        let int = FendInterrupt(interrupt);
        RATES_USED.with(|used| used.borrow_mut().take());
        let raw = if forced {
            // A forced query may produce long or multi-line output that the
            // preview filter would hide, so evaluate it in full on a copy of
            // the context (the copy keeps the shared context unchanged).
            let mut context = self.context.clone();
            let result =
                fend_core::evaluate_with_interrupt(&expression, &mut context, &int).ok()?;
            if result.output_is_empty() {
                return None;
            }
            result.get_main_result().to_owned()
        } else {
            let result =
                fend_core::evaluate_preview_with_interrupt(&expression, &self.context, &int);
            if result.output_is_empty() {
                return None;
            }
            result.get_main_result().to_owned()
        };
        let rates = RATES_USED.with(|used| used.borrow_mut().take());

        let raw = raw.trim();
        let (approximate, value) = match raw.strip_prefix("approx. ") {
            Some(v) => (true, v.to_owned()),
            None => (false, raw.to_owned()),
        };
        if value.is_empty() {
            return None;
        }
        // Hide a row that only repeats the query (`5 km` → `5 km`), unless
        // the user asked for it with `=`.
        if !forced && same_ignoring_space(&value, body) {
            return None;
        }

        Some(CalcRow {
            query: query.to_owned(),
            expression,
            value,
            approximate,
            forced,
            rates: rates.as_deref().map(RatesUsed::from_table),
        })
    }
}

fn same_ignoring_space(a: &str, b: &str) -> bool {
    a.chars()
        .filter(|c| !c.is_whitespace())
        .eq(b.chars().filter(|c| !c.is_whitespace()))
}
