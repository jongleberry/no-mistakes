use super::*;

#[test]
fn option_defaults_use_schema_sql_include() {
    let compiled = compile_options(&Options::default());
    assert_eq!(
        compiled.schema.sql_include,
        PostgresSchemaOptions::default().sql_include
    );
}
