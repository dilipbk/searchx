//! The boundary as a native interface sees it: the C header and the functions behind it.

use ferrolight_ffi::ferrolight_abi_version;

#[test]
fn reports_abi_version_one() {
    assert_eq!(ferrolight_abi_version(), 1);
}

#[test]
fn header_declares_every_exported_function() {
    let header = include_str!("../include/ferrolight.h");
    assert!(
        header.contains("uint32_t ferrolight_abi_version(void);"),
        "include/ferrolight.h must declare ferrolight_abi_version exactly as exported"
    );
}

#[test]
fn module_map_exposes_the_header() {
    let module_map = include_str!("../include/module.modulemap");
    assert!(module_map.contains("module FerrolightCore"));
    assert!(module_map.contains("header \"ferrolight.h\""));
}
