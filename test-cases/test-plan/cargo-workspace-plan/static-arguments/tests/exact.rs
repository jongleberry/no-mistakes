#[test]
fn nested() {
    assert!(matches!(Some(1), Some(n) if n == subject::value()));
    let _ = vec![subject::value(); 2];
    let _ = vec![subject::value(), 2];
}
