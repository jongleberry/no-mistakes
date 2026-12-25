mod common;
mod helpers;

use common::*;
use helpers::*;

#[test]
fn starts_first() {
    assert_eq!(setup() + teardown() + seed(), 6);
}
