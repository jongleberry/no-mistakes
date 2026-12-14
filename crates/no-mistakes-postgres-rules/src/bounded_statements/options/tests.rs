use super::{compile_options, BodyPolicy, CompiledOptions, RuleOptions};
use no_mistakes_postgres_engine::SqlBoundKind;

fn compile(yaml: &str) -> anyhow::Result<CompiledOptions> {
    let options: RuleOptions = serde_yaml::from_str(yaml).unwrap();
    compile_options(&options)
}

fn error(yaml: &str) -> String {
    compile(yaml).err().unwrap().to_string()
}

#[test]
fn every_statement_kind_is_judged_by_default_without_a_catalog_path() {
    let compiled = compile("{}").unwrap();
    assert!(compiled.schema_catalog_path.is_empty());
    assert_eq!(
        compiled.statements,
        [
            SqlBoundKind::Select,
            SqlBoundKind::Update,
            SqlBoundKind::Delete
        ]
    );
    assert!(compiled.fail_unanalyzable);
    assert!(!compiled.advise_unanalyzable);
}

#[test]
fn statements_are_validated_and_case_insensitive() {
    let compiled = compile("schemaCatalogPath: s.json\nstatements: [DELETE, ' select ']").unwrap();
    assert_eq!(
        compiled.statements,
        [SqlBoundKind::Delete, SqlBoundKind::Select]
    );
    let updated = compile("schemaCatalogPath: s.json\nstatements: [UPDATE]").unwrap();
    assert_eq!(updated.statements, [SqlBoundKind::Update]);
    let empty = error("schemaCatalogPath: s.json\nstatements: []");
    assert!(
        empty.contains("statements: must name at least one"),
        "{empty}"
    );
    let unknown = error("schemaCatalogPath: s.json\nstatements: [insert]");
    assert!(unknown.contains("unknown statement insert"), "{unknown}");
    let duplicate = error("schemaCatalogPath: s.json\nstatements: [select, SELECT]");
    assert!(duplicate.contains("duplicate entry SELECT"), "{duplicate}");
}

#[test]
fn allow_entries_need_a_reason_a_valid_object_and_no_duplicates() {
    let reasonless = error("schemaCatalogPath: s.json\nallow: [{object: 'table:a', reason: ' '}]");
    assert!(reasonless.contains("needs a reason"), "{reasonless}");
    let invalid = error("schemaCatalogPath: s.json\nallow: [{object: 'a', reason: r}]");
    assert!(invalid.contains("invalid object ref a"), "{invalid}");
    let duplicate = error(
        "schemaCatalogPath: s.json\nallow: [{object: 'table:a', reason: r}, {object: 'table:a', reason: r}]",
    );
    assert!(duplicate.contains("duplicate entry table:a"), "{duplicate}");
}

#[test]
fn unanalyzable_sql_is_validated() {
    let ignored = compile("schemaCatalogPath: s.json\nunanalyzableSql: ignore").unwrap();
    assert!(!ignored.fail_unanalyzable);
    assert!(!ignored.advise_unanalyzable);
    let advised = compile("schemaCatalogPath: s.json\nunanalyzableSql: advise").unwrap();
    assert!(!advised.fail_unanalyzable);
    assert!(advised.advise_unanalyzable);
    let failed = compile("schemaCatalogPath: s.json\nunanalyzableSql: fail").unwrap();
    assert!(failed.fail_unanalyzable);
    assert!(!failed.advise_unanalyzable);
    assert!(error("schemaCatalogPath: s.json\nunanalyzableSql: maybe").contains("unanalyzableSql"));
}

#[test]
fn independent_body_policy_is_opt_in_and_require_bound_advises() {
    assert_eq!(
        compile("schemaCatalogPath: schema.json")
            .unwrap()
            .materialized_bodies,
        BodyPolicy::Ignore
    );
    for (name, expected) in [
        ("ignore", BodyPolicy::Ignore),
        ("advise", BodyPolicy::Advise),
        ("require-bound", BodyPolicy::Advise),
        ("report", BodyPolicy::Report),
        ("!ignore null", BodyPolicy::Ignore),
        ("!advise null", BodyPolicy::Advise),
        ("!report null", BodyPolicy::Report),
    ] {
        assert_eq!(
            compile(&format!(
                "schemaCatalogPath: schema.json\nmaterializedBodies: {name}"
            ))
            .unwrap()
            .materialized_bodies,
            expected
        );
    }
    assert!(serde_yaml::from_str::<RuleOptions>("materializedBodies: unexpected").is_err());
}
