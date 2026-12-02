//! Queries that are not calculations get no Instant Answer, even where the engine
//! alone would evaluate them. An Instant Answer needs an operator, a function, a
//! unit or a conversion, and must not merely repeat the Query.

use crate::support::ask;

fn assert_not_answered(queries: &[&str]) {
    for query in queries {
        assert_eq!(ask(query), None, "{query:?} should not be answered");
    }
}

#[test]
fn a_bare_number_is_not_answered() {
    assert_not_answered(&["42", "1,000", "3.5", "-7", "1e5", "0xff"]);
}
