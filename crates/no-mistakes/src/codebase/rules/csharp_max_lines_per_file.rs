pub const RULE_ID: &str = "csharp-max-lines-per-file";

super::registered_borrowed_source_rule_entrypoints!(
    csharp,
    max_lines_diagnostics,
    max_lines_check
);
