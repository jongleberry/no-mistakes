mod common;
use example_app::inline::VALUE;
#[test]
fn integration() { common::setup(); assert_eq!(VALUE, 1); }
