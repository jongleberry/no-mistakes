use super::super::RuleOptions as Options;
use super::*;

#[test]
fn option_defaults_use_schema_sql_include() {
    let compiled = compile_options(&Options::default());
    assert_eq!(
        compiled.schema.sql_include,
        PostgresSchemaOptions::default().sql_include
    );
    assert!(compiled.eval.allowed_indexes.is_empty());
    assert_eq!(compiled.eval.allow_directive, "redundant-index-allow");
}
