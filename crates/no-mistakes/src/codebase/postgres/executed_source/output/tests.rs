use crate::codebase::postgres::{
    extract_executed_postgres_sql, extract_executed_postgres_sql_with_imports, EmbeddedSqlOptions,
    ExecutedPostgresSource,
};

mod parameterized;

fn extract(name: &str) -> Vec<super::ExecutedPostgresSql> {
    extract_with_imports(name, false)
}

fn extract_with_imports(name: &str, resolve_imports: bool) -> Vec<super::ExecutedPostgresSql> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name);
    let sources = [ExecutedPostgresSource {
        file_name: name.into(),
        source: std::fs::read_to_string(path).unwrap(),
    }];
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    if resolve_imports {
        extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap()
    } else {
        extract_executed_postgres_sql(&sources, &options).unwrap()
    }
}

#[test]
fn import_projection_preserves_every_retained_variant_and_its_incompleteness() {
    let direct = extract("variants-append-breadth.ts");
    let resolved = extract_with_imports("variants-append-breadth.ts", true);
    assert_eq!(resolved[..37], direct[..37]);
}
