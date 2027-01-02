use std::path::Path;

#[test]
fn supplied_literal_backslash_import_extracts_matching_module_sql() {
    let literal_backslash =
        no_mistakes_core::codebase::ts_resolver::normalize_path(Path::new(r"src/sql\query.ts"));
    let nested_slash =
        no_mistakes_core::codebase::ts_resolver::normalize_path(Path::new("src/sql/query.ts"));
    if literal_backslash == nested_slash {
        return;
    }
    let sources = vec![
        super::ExecutedPostgresSource {
            file_name: "src/main.ts".to_string(),
            source: "import { query } from '@example/db';\nimport { SQL } from './sql\\\\query.js';\nquery(SQL);\n"
                .to_string(),
        },
        super::ExecutedPostgresSource {
            file_name: r"src/sql\query.ts".to_string(),
            source: "export const SQL = 'SELECT 1 FROM backslash_module';\n".to_string(),
        },
        super::ExecutedPostgresSource {
            file_name: "src/sql/query.ts".to_string(),
            source: "export const SQL = 'SELECT 2 FROM nested_module';\n".to_string(),
        },
    ];
    let options = super::EmbeddedSqlOptions::configured("@example/db", &["query".into()]);
    let statements =
        super::extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap();
    assert_eq!(statements.len(), 1);
    assert_eq!(
        statements[0].sql_text.as_deref(),
        Some("SELECT 1 FROM backslash_module")
    );
}
