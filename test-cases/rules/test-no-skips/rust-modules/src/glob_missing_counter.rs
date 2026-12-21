mod missing_glob_target;
use missing_glob_target::*;

#[ignore]
fn helper_only_ignore_with_missing_glob() {}

#[cfg(any())]
fn helper_only_cfg_with_missing_glob() {}

#[test]
#[ignore]
fn real_test_with_missing_glob() {}
