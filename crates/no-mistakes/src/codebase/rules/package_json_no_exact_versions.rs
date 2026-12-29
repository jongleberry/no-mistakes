pub const RULE_ID: &str = "package-json-no-exact-versions";

super::registered_borrowed_source_rule_entrypoints!(
    package_config,
    no_exact_versions_diagnostics,
    no_exact_versions_check
);
