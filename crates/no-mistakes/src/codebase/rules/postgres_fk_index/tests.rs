use super::*;

#[test]
fn option_defaults_use_empty_includes() {
    let compiled = compile_options(&Options::default());
    assert!(compiled.eval.allowed_columns.is_empty());
    assert!(compiled.eval.allowed_tables.is_empty());
    assert_eq!(compiled.eval.allow_directive, "fk-index-allow");
}
