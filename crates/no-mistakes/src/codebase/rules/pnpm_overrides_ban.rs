pub const RULE_ID: &str = "pnpm-overrides-ban";

super::registered_borrowed_source_rule_entrypoints!(
    package_config,
    pnpm_overrides_ban_diagnostics,
    pnpm_overrides_ban_check
);
