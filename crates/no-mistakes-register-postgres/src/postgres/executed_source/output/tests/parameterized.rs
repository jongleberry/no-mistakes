#[test]
fn import_projection_preserves_parameterizing_tag_bind_ordinals() {
    let statements = super::extract_with_imports("parameterized-bind-heads.ts", true);
    for (statement, expected) in statements.iter().take(2).zip([
        "SELECT $1, $2 FROM generate_series(1, $3) LIMIT $4",
        "SELECT $1 WHERE $2 = $3",
    ]) {
        assert_eq!(statement.sql_text.as_deref(), Some(expected));
        assert!(!statement.complete);
        assert!(statement.only_value_placeholders);
        assert_eq!(statement.incomplete_reason, None);
    }
}

#[test]
fn explicit_positional_parameters_do_not_advance_generated_bind_ordinals() {
    for resolve_imports in [false, true] {
        let statements =
            super::extract_with_imports("parameterized-bind-positional.ts", resolve_imports);
        assert_eq!(statements.len(), 1);
        assert_eq!(
            statements[0].sql_text.as_deref(),
            Some("SELECT $10, $1, $20, $2")
        );
        assert!(statements[0].only_value_placeholders);
    }
}
