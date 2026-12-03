use super::*;

#[test]
fn generated_dialect_forwards_postgres_hooks() {
    let generated = PostgresGeneratedDialect;
    let postgres = PostgreSqlDialect {};
    assert_eq!(
        generated.ordered_bind_placeholder_style(),
        postgres.ordered_bind_placeholder_style()
    );
    for explicit in [false, true] {
        assert_eq!(
            generated.supports_string_literal_column_alias(explicit),
            postgres.supports_string_literal_column_alias(explicit)
        );
        assert_eq!(
            generated.supports_string_literal_table_alias(explicit),
            postgres.supports_string_literal_table_alias(explicit)
        );
        assert_eq!(
            generated.is_custom_type_typed_string(Keyword::DATE, explicit),
            postgres.is_custom_type_typed_string(Keyword::DATE, explicit)
        );
    }
    assert_eq!(
        generated.is_interval_qualifier(Keyword::DAY),
        postgres.is_interval_qualifier(Keyword::DAY)
    );
}
