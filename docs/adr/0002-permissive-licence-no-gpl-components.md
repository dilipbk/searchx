# Permissive open-source licence, so no GPL components

Ferrolight is open source from the start, dual-licensed under MIT or Apache-2.0 at the user's choice, because a tool that reads the clipboard and indexes the disk needs to be inspectable and freely reusable to be trusted. That rules out linking GPL-licensed components, even where they are the most capable option.

## Consequences

- The calculator cannot use libqalculate (GPL-2.0), the most complete engine available, nor the unit database of rink (GPL-3.0), nor `evalexpr` from version 12 (AGPL-3.0). It is built on a permissively licensed engine plus our own handling of natural-language phrases.
- Code from the Windows QuickLook project (GPL-3.0) cannot be reused for file preview.
- Every new dependency's licence is checked before it is added.
