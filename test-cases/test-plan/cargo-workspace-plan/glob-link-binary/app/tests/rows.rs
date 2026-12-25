#[cfg(not(windows))]
#[test]
fn rows_have_a_count() {
    assert!(tool::unix::rows::count() > 0);
}
