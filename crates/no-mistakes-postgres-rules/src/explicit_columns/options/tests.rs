use super::{compile_options, CompiledOptions, RuleOptions};
use anyhow::Result;

fn compiled(yaml: &str) -> Result<CompiledOptions> {
    let opts: RuleOptions = serde_yaml::from_str(yaml)?;
    compile_options(&opts)
}

#[test]
fn defaults_compile_without_a_catalog_path() {
    let opts = compiled("{}").unwrap();
    assert!(opts.schema_catalog_path.is_empty());
    assert_eq!(opts.policy.max_columns, 12);
    assert!(opts.policy.check_returning);
    assert!(opts.policy.relations.is_empty());
    assert!(opts.schema.sql_include.is_empty());
    assert_eq!(opts.policy.whole_row_functions.len(), 5);
    assert!(opts.fail_unanalyzable);
    assert!(!opts.advise_unanalyzable);
}

#[test]
fn zero_max_columns_explicit_returning_and_modes_are_kept() {
    let opts = compiled(
        "schemaCatalogPath: db/schema.json\nmaxColumns: 0\ncheckReturning: false\nallowWholeRowFunctions: []\nunanalyzableSql: advise\n",
    )
    .unwrap();
    assert_eq!(opts.policy.max_columns, 0);
    assert!(!opts.policy.check_returning);
    assert!(opts.policy.whole_row_functions.is_empty());
    assert!(!opts.fail_unanalyzable);
    assert!(opts.advise_unanalyzable);

    let ignored = compiled("unanalyzableSql: ignore\n").unwrap();
    assert!(!ignored.fail_unanalyzable);
    assert!(!ignored.advise_unanalyzable);

    let failed = compiled("unanalyzableSql: fail\n").unwrap();
    assert!(failed.fail_unanalyzable);
    assert!(!failed.advise_unanalyzable);
}

#[test]
fn config_errors_name_the_option() {
    let cases = [
        (
            "schemaCatalogPath: db/schema.json\nmaxColumns: -1\n",
            "postgres-explicit-columns option maxColumns: must be zero or greater",
        ),
        (
            "schemaCatalogPath: db/schema.json\nmaxColumns: 4294967296\n",
            "postgres-explicit-columns option maxColumns: must be at most 4294967295",
        ),
        (
            "schemaCatalogPath: db/schema.json\nrelations: ['']\n",
            "postgres-explicit-columns option relations: empty relation name",
        ),
        (
            "schemaCatalogPath: db/schema.json\nrelations: [accounts, Accounts]\n",
            "postgres-explicit-columns option relations: duplicate entry accounts",
        ),
        (
            "schemaCatalogPath: db/schema.json\nallowWholeRowFunctions: ['']\n",
            "postgres-explicit-columns option allowWholeRowFunctions: empty function name",
        ),
        (
            "schemaCatalogPath: db/schema.json\nallowWholeRowFunctions: [row_to_json, ROW_TO_JSON]\n",
            "postgres-explicit-columns option allowWholeRowFunctions: duplicate entry row_to_json",
        ),
        (
            "schemaCatalogPath: db/schema.json\nunanalyzableSql: sideways\n",
            "unanalyzableSql must be `fail`, `ignore`, or `advise`",
        ),
    ];
    for (yaml, expected) in cases {
        let Err(error) = compiled(yaml) else {
            panic!("expected config error containing {expected}");
        };
        let error = error.to_string();
        assert!(error.contains(expected), "{error}");
    }
}
