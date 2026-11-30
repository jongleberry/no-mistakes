/// Kept out of the complexity report.
#[inline]
// no-mistakes-disable-next-line complexity
fn suppressed(a: bool, b: bool) {
    assert!(a && b);
}

/// Anchored on the declaration.
#[inline]
fn reported(a: bool, b: bool) {
    assert!(a && b);
}
