#[cfg(all(test, feature = "unused"))]
mod tests {
    #[test]
    fn enabled() {}
}

#[cfg(all(test, not(feature = "unused")))]
mod tests {
    #[test]
    fn fallback() {}
}
