use super::super::CatalogSupplement;
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::{Path, PathBuf};

fn workspace_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

fn fixture_root() -> PathBuf {
    RepoPath::parse("fixtures/postgres/schema-supplement")
        .unwrap()
        .to_os_path(workspace_dir())
}

fn catalog_fixture_root() -> PathBuf {
    RepoPath::parse("test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
        .unwrap()
        .to_os_path(workspace_dir())
}

fn load(sql: &str, catalog: &str) -> CatalogSupplement {
    let dir = fixture_root();
    let facts = extract_migration_facts(&std::fs::read_to_string(dir.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    super::super::supplement_from_file(&state, Some("public"), &dir, catalog, &FsSources).unwrap()
}

#[path = "regressions_views/basic.rs"]
mod basic;
#[path = "regressions_views/column_type_tests.rs"]
mod column_type_tests;
#[path = "regressions_views/cte_view_qualifiers.rs"]
mod cte_view_qualifiers;
#[path = "regressions_views/definitions.rs"]
mod definitions;
#[path = "regressions_views/filter_literals_tests.rs"]
mod filter_literals_tests;
#[path = "regressions_views/system_relations.rs"]
mod system_relations;
