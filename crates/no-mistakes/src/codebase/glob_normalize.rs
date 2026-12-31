#[doc(hidden)]
pub fn normalize(pattern: &str) -> String {
    no_mistakes_rule_kernel::paths::normalize_glob(pattern)
}
