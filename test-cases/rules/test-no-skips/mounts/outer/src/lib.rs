use core::prelude::v1::test as case;
use tracing::instrument as other;
#[path = r"../inner/src/cases.rs"]
mod suite;
#[path = "../inner/src/clean.rs"]
mod clean;

#[test]
#[ignore]
fn outside_selection() {}
