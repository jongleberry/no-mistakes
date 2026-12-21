use external_unknown::*;

/// doc comment
#[allow(dead_code)]
#[cfg(any())]
fn helper_builtin_attrs_with_external_glob() {}

#[ignore]
fn helper_only_ignore_with_external_glob() {}

#[test]
#[ignore]
fn real_test_with_external_glob() {}

#[tokio::test]
#[ignore]
async fn real_tokio_test_with_external_glob() {}

#[my_test]
fn non_skipped_with_external_glob() {}
