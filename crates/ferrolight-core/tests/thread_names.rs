//! The threads the core shares out its work on carry a name, so a reading of
//! the app's threads says what ran on them (#219).

use ferrolight_core::Core;

#[test]
fn the_pool_threads_are_named_once_a_core_is_made() {
    let _core = Core::new();
    let names = rayon::broadcast(|_| std::thread::current().name().map(str::to_owned));
    assert!(!names.is_empty());
    for name in names {
        assert!(
            name.as_deref()
                .is_some_and(|n| n.starts_with("ferrolight-pool-")),
            "a pool thread is named {name:?}"
        );
    }
}
