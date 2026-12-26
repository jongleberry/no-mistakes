fn missing_facts(
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    fact_paths: &[std::path::PathBuf],
) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
    let recovered_error_paths = fact_paths
        .iter()
        .filter(|path| {
            facts
                .get(path)
                .is_some_and(|facts| facts.parse_error.is_some())
        })
        .cloned()
        .collect::<HashSet<_>>();
    let remaining = fact_paths
        .iter()
        .filter(|path| {
            !facts.contains_key(path)
                // Strict runner parsing can lose imports in recovered TS.
                // Both impact projections need those dependency facts.
                || recovered_error_paths.contains(*path)
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut serial_fact_paths = recovered_error_paths.into_iter().collect::<Vec<_>>();
    serial_fact_paths.sort();
    serial_fact_paths.dedup();
    (remaining, serial_fact_paths)
}
