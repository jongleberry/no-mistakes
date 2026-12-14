pub(crate) fn normalize(pattern: &str) -> String {
    no_mistakes_impacted_checks::normalize_glob(pattern)
}
