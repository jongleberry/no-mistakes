use super::compile_options;
use crate::json_relation_ids::{RuleOptions, RULE_ID};

fn error(yaml: &str) -> String {
    let opts: RuleOptions = serde_yaml::from_str(yaml).unwrap();
    compile_options(&opts).err().unwrap().to_string()
}

#[test]
fn empty_and_invalid_patterns_have_option_specific_errors() {
    assert_eq!(
        error("idKeyPattern: ''"),
        format!("{RULE_ID} option idKeyPattern: must not be empty")
    );
    for option in ["idKeyPattern", "fingerprintNamePattern"] {
        let actual = error(&format!("schemaCatalogPath: schema.json\n{option}: '['"));
        assert!(actual.starts_with(&format!("{RULE_ID} option {option}: ")));
        assert!(actual.contains("unclosed character class"), "{actual}");
    }
}

#[test]
fn mapped_keys_and_column_names_must_not_be_empty() {
    for (mapping, detail) in [
        ("{'': account_id}", "key must not be empty"),
        ("{' ': account_id}", "key must not be empty"),
        ("{accountId: ''}", "column for accountId must not be empty"),
        ("{accountId: ' '}", "column for accountId must not be empty"),
    ] {
        assert_eq!(
            error(&format!(
                "schemaCatalogPath: schema.json\nkeyColumnMap: {mapping}"
            )),
            format!("{RULE_ID} option keyColumnMap: {detail}")
        );
    }
}

#[test]
fn allows_need_a_reason_and_a_table_or_column_object() {
    for reason in ["''", "' '"] {
        assert_eq!(
            error(&format!(
                "allow: [{{object: 'table:orders', reason: {reason}}}]"
            )),
            format!("{RULE_ID} option allow: entry table:orders needs a reason")
        );
    }
    for object in [
        "orders",
        "table:",
        "column:orders",
        "column:orders.",
        "function:orders",
        "column:.details",
    ] {
        let actual = error(&format!("allow: [{{object: '{object}', reason: history}}]"));
        assert!(
            actual.starts_with(&format!("{RULE_ID} option allow:")),
            "{actual}"
        );
        assert!(actual.contains("invalid object ref"), "{actual}");
    }
}

#[test]
fn file_glob_validation_reports_invalid_patterns() {
    for option in ["include", "exclude", "sqlInclude"] {
        let actual = error(&format!("{option}: ['[']"));
        assert!(actual.contains("invalid glob"), "{actual}");
    }
}

#[test]
fn duplicate_allow_entries_are_configuration_errors() {
    let actual = error(
        "allow: [{object: 'table:orders', reason: history}, {object: 'table:orders', reason: duplicate}]",
    );
    assert_eq!(
        actual,
        format!("{RULE_ID} option allow: duplicate entry table:orders")
    );
}

#[test]
fn compiled_includes_filters_sql_indexable_and_exclude_globs() {
    let opts: RuleOptions = serde_yaml::from_str(
        "include: ['src/**/*.ts']\nexclude: ['src/ignored/**']\nsqlInclude: ['db/**/*.sql']",
    )
    .unwrap();
    let compiled = compile_options(&opts).unwrap();
    assert!(compiled.includes("db/query.sql", true, false));
    assert!(!compiled.includes("db/query.sql", false, false));
    assert!(compiled.includes("src/query.ts", false, true));
    assert!(!compiled.includes("src/query.ts", false, false));
    assert!(!compiled.includes("src/ignored/query.ts", false, true));
    assert!(!compiled.includes("other/query.ts", false, true));
}
