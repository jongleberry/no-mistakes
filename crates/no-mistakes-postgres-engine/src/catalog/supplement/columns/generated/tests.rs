use super::equivalent_generated_expression;

#[test]
fn generated_expression_tolerates_implicit_catalog_casts_and_rejects_mismatches() {
    assert!(equivalent_generated_expression(
        &Some("cents / 100.0".into()),
        &Some("((cents)::numeric / 100.0)".into()),
    ));
    assert!(equivalent_generated_expression(
        &Some("a + b".into()),
        &Some("((a)::bigint + b)".into()),
    ));
    assert!(equivalent_generated_expression(
        &Some("' '".into()),
        &Some("' '::text".into()),
    ));
    assert!(equivalent_generated_expression(
        &Some("varchar_col || 'x'".into()),
        &Some("(varchar_col)::text || 'x'::text".into()),
    ));

    // Rejects missing explicit SQL cast, mismatched explicit cast, modifiers, and non-implicit casts.
    assert!(!equivalent_generated_expression(
        &Some("(cents)::numeric / 100.0".into()),
        &Some("cents / 100.0".into()),
    ));
    assert!(!equivalent_generated_expression(
        &Some("(cents)::numeric / 100.0".into()),
        &Some("(cents)::double precision / 100.0".into()),
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents / 100.0".into()),
        &Some("((cents)::numeric(10,2) / 100.0)".into()),
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents".into()),
        &Some("cents::smallint".into()),
    ));
    assert!(!equivalent_generated_expression(
        &Some("flag".into()),
        &Some("flag::boolean".into()),
    ));
}
