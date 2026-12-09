use super::Canonical;
use no_mistakes_postgres_sql::SchemaState;

#[test]
fn unparseable_view_definitions_compare_as_trimmed_text() {
    let state = SchemaState::default();
    let canonical = Canonical::parse("  SELECT 1; SELECT 2  ", "public", &state, None);
    assert_eq!(canonical.exact, "SELECT 1; SELECT 2");
    assert_eq!(canonical.without_enum_literal_casts, "SELECT 1; SELECT 2");
    assert!(canonical.enum_literal_casts.is_empty());
}
