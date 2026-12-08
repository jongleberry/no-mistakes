use super::equivalent_generated_expression;

fn col_type(name: &str) -> Option<&'static str> {
    match name {
        "cents" | "a" | "id" => Some("integer"),
        "b" => Some("bigint"),
        "varchar_col" | "status" | "label" => Some("character varying"),
        "code" => Some("character(4)"),
        "codes" => Some("text[]"),
        "char_codes" => Some("character(4)[]"),
        _ => None,
    }
}

#[test]
fn generated_expression_tolerates_type_justified_casts_and_rejects_drift() {
    assert!(equivalent_generated_expression(
        &Some("cents / 100.0".into()),
        &Some("((cents)::numeric / 100.0)".into()),
        Some("numeric"),
        col_type,
    ));
    // Rejects integer division changed to numeric division.
    assert!(!equivalent_generated_expression(
        &Some("cents / 100".into()),
        &Some("((cents)::numeric / 100)".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("a + b".into()),
        &Some("((a)::bigint + b)".into()),
        Some("bigint"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("a + b".into()),
        &Some("((a)::numeric + b)".into()),
        Some("bigint"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("' '".into()),
        &Some("' '::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("varchar_col || 'x'".into()),
        &Some("(varchar_col)::text || 'x'::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents || 'x'".into()),
        &Some("(cents)::text || 'x'::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("(cents)::numeric / 100.0".into()),
        &Some("cents / 100.0".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("(cents)::numeric / 100.0".into()),
        &Some("(cents)::double precision / 100.0".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents / 100.0".into()),
        &Some("((cents)::numeric(10,2) / 100.0)".into()),
        Some("numeric"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("cents".into()),
        &Some("cents::smallint".into()),
        Some("smallint"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("status = 'open'".into()),
        &Some("((status)::text = 'open'::text)".into()),
        Some("boolean"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("length(label)".into()),
        &Some("length((label)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("length(code)".into()),
        &Some("length((code)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("length(id)".into()),
        &Some("length((id)::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("code || 'x'".into()),
        &Some("(code)::text || 'x'::text".into()),
        Some("text"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("code = 'ab'".into()),
        &Some("((code)::text = 'ab'::text)".into()),
        Some("boolean"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("array_position(code || codes, 'a ')".into()),
        &Some("array_position((code)::text || codes, 'a '::text)".into()),
        Some("integer"),
        col_type,
    ));
    assert!(!equivalent_generated_expression(
        &Some("code || char_codes".into()),
        &Some("(code)::text || char_codes".into()),
        Some("character[]"),
        col_type,
    ));
    assert!(equivalent_generated_expression(
        &Some("varchar_col || ' ' || code".into()),
        &Some("((varchar_col)::text || ' '::text) || (code)::text".into()),
        Some("text"),
        col_type,
    ));
}
