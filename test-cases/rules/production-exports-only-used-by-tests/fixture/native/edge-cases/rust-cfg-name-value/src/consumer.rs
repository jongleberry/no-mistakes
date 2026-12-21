#[cfg(all(feature = "x", test))]
pub fn test_user() {
    crate::gated();
}

#[cfg(all(feature = "x", not(test)))]
pub fn prod_user() {
    crate::kept();
}

#[cfg(any(test, feature = "x"))]
pub fn any_user() {
    crate::any_kept();
}
