mod harness;
use harness::marker as verify;

#[test]
fn enabled_test() {}

#[inline]
#[ignore]
fn non_test_helper() {}

#[verify]
#[ignore]
fn aliased_helper() {}
