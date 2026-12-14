use super::resolve_supplied_relative;
use std::path::{Path, PathBuf};

#[test]
fn supplied_node_next_imports_prefer_source_and_support_commonjs() {
    let files = [
        "src/helper.ts",
        "src/helper.js",
        "src/common.cts",
        "src/index.cjs",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    let from = Path::new("src/consumer.mts");
    assert_eq!(
        resolve_supplied_relative(from, "./helper.js", &files),
        Some(PathBuf::from("src/helper.ts"))
    );
    assert_eq!(
        resolve_supplied_relative(from, "./common.cjs", &files),
        Some(PathBuf::from("src/common.cts"))
    );
    assert_eq!(
        resolve_supplied_relative(from, "./common", &files),
        Some(PathBuf::from("src/common.cts"))
    );
    let extensionless = [
        PathBuf::from("src/virtual-module"),
        PathBuf::from("src/virtual-module.ts"),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        resolve_supplied_relative(from, "./virtual-module", &extensionless),
        Some(PathBuf::from("src/virtual-module"))
    );
    let jsx_only = [PathBuf::from("src/helper.jsx")].into_iter().collect();
    assert_eq!(
        resolve_supplied_relative(from, "./helper.js", &jsx_only),
        Some(PathBuf::from("src/helper.jsx"))
    );
    let literal_and_jsx = [
        PathBuf::from("src/helper.js"),
        PathBuf::from("src/helper.jsx"),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        resolve_supplied_relative(from, "./helper.js", &literal_and_jsx),
        Some(PathBuf::from("src/helper.js"))
    );
    let nested = [
        PathBuf::from("src/dir/index.mts"),
        PathBuf::from("shared/util.ts"),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        resolve_supplied_relative(from, "./dir", &nested),
        Some(PathBuf::from("src/dir/index.mts"))
    );
    assert_eq!(
        resolve_supplied_relative(from, "../shared/util", &nested),
        Some(PathBuf::from("shared/util.ts"))
    );
    let literal_backslash =
        crate::codebase::ts_resolver::normalize_path(Path::new(r"src/sql\query.ts"));
    let nested_slash = crate::codebase::ts_resolver::normalize_path(Path::new("src/sql/query.ts"));
    if literal_backslash != nested_slash {
        let both = [literal_backslash.clone(), nested_slash]
            .into_iter()
            .collect();
        assert_eq!(
            resolve_supplied_relative(from, r"./sql\query.js", &both),
            Some(literal_backslash.clone())
        );
        let only_backslash = [literal_backslash.clone()].into_iter().collect();
        assert_eq!(
            resolve_supplied_relative(from, r"./sql\query.js", &only_backslash),
            Some(literal_backslash)
        );
    }
}

#[test]
fn supplied_literal_backslash_import_extracts_matching_module_sql() {
    let literal_backslash =
        crate::codebase::ts_resolver::normalize_path(Path::new(r"src/sql\query.ts"));
    let nested_slash = crate::codebase::ts_resolver::normalize_path(Path::new("src/sql/query.ts"));
    if literal_backslash == nested_slash {
        return;
    }
    let sources = vec![
        super::super::ExecutedPostgresSource {
            file_name: "src/main.ts".to_string(),
            source: "import { query } from '@example/db';\nimport { SQL } from './sql\\\\query.js';\nquery(SQL);\n"
                .to_string(),
        },
        super::super::ExecutedPostgresSource {
            file_name: r"src/sql\query.ts".to_string(),
            source: "export const SQL = 'SELECT 1 FROM backslash_module';\n".to_string(),
        },
        super::super::ExecutedPostgresSource {
            file_name: "src/sql/query.ts".to_string(),
            source: "export const SQL = 'SELECT 2 FROM nested_module';\n".to_string(),
        },
    ];
    let options = super::super::EmbeddedSqlOptions::configured("@example/db", &["query".into()]);
    let statements =
        super::super::extract_executed_postgres_sql_with_imports(&sources, &options, &[]).unwrap();
    assert_eq!(statements.len(), 1);
    assert_eq!(
        statements[0].sql_text.as_deref(),
        Some("SELECT 1 FROM backslash_module")
    );
}
