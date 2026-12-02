/*
 * The C-compatible boundary of the Ferrolight core (ADR 0004).
 *
 * Written by hand to match crates/ferrolight-ffi/src/lib.rs; a test in that
 * crate checks that each exported function is declared here.
 */

#ifndef FERROLIGHT_H
#define FERROLIGHT_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The version of this boundary. Check it before making any other call. */
uint32_t ferrolight_abi_version(void);

#ifdef __cplusplus
}
#endif

#endif /* FERROLIGHT_H */
