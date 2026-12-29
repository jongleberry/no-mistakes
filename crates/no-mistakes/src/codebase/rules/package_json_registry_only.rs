pub const RULE_ID: &str = "package-json-registry-only";

super::registered_borrowed_source_rule_entrypoints!(
    package_config,
    registry_only_diagnostics,
    registry_only_check
);
