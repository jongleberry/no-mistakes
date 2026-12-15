use super::*;

#[test]
fn options_allow_no_saved_catalog_and_validate_unanalyzable_sql() {
    assert!(compile_options(&Options::default()).is_ok());
    let opts = Options {
        unanalyzable_sql: "invalid".into(),
        ..Default::default()
    };
    assert!(compile_options(&opts)
        .err()
        .unwrap()
        .to_string()
        .contains("unanalyzableSql"));
}
