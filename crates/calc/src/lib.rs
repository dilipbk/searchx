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
//! The rules come from `research_notes/Cross platform Rust launcher
//! research/calculator_and_ai_answers_addendum.md`, sections C3, C5 and C8.

pub mod gate;
pub mod rewrite;

/// Lets the caller cancel an evaluation, for example when the user types the
/// next character. Checked by fend-core while it evaluates.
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
    pub fn new() -> Self {
        Self {
            context: fend_core::Context::new(),
        }
    }

    /// Returns a row for `query`, or `None` when no calculator row should be
    /// shown.
    pub fn evaluate(&self, query: &str) -> Option<CalcRow> {
        self.evaluate_with_interrupt(query, &NeverInterrupt)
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
        })
    }
}

fn same_ignoring_space(a: &str, b: &str) -> bool {
    a.chars()
        .filter(|c| !c.is_whitespace())
        .eq(b.chars().filter(|c| !c.is_whitespace()))
}
