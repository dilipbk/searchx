//! The C-compatible boundary through which each native interface calls the
//! Ferrolight core (ADR 0004).
//!
//! Every function here is declared by hand in `include/ferrolight.h`, which the
//! macOS app imports as the `FerrolightCore` module. For now the boundary has a
//! single function, so the chain from Rust to each native app can be proven
//! before the real boundary is designed.

// Linked so the static library carries the core the boundary will expose.
use ferrolight_core as _;

/// The version of this boundary. A native interface checks it before making any
/// other call; it changes whenever a function is added, removed or changed.
pub const ABI_VERSION: u32 = 1;

/// Returns [`ABI_VERSION`].
// SAFETY: the symbol name is unique to this crate and matches the C header; the
// function takes no arguments and touches no shared state.
#[unsafe(no_mangle)]
pub extern "C" fn ferrolight_abi_version() -> u32 {
    ABI_VERSION
}
