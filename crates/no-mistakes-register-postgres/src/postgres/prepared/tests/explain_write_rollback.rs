use super::*;

fn fixture_root() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explain-write-rollback/fixture/projection"),
    )
}

fn prepare_scripts(root: &Path, files: &[PathBuf], sources: &SourceStore) -> PreparedPostgresFacts {
    prepare(
        root,
        files,
        sources,
        &CheckFactPlan {
            postgres_explain_write_rollback_paths: Arc::new(files.iter().cloned().collect()),
            ..Default::default()
        },
        &CheckFactMap::default(),
    )
}

#[test]
fn incomplete_programs_report_unanalyzable_instead_of_passing() {
    let root = fixture_root();
    let partial = root.join("partial-program.sql");
    let invalid = root.join("missing-delimiter.sql");
    let files = [partial.clone(), invalid.clone()];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts = prepare_scripts(&root, &files, &sources);

    let source = sources.read_source_path(&partial).unwrap();
    let statements = crate::postgres::parse::PreparedSql::new(&source)
        .parse_policy()
        .unwrap();
    assert!(matches!(
        statements.as_slice(),
        [sqlparser::ast::Statement::Explain { .. }]
    ));
    let partial_facts = facts.explain_write_rollback(&partial).unwrap();
    assert!(partial_facts.writes.is_empty());
    assert_eq!(partial_facts.unanalyzable.len(), 1);
    let invalid_facts = facts.explain_write_rollback(&invalid).unwrap();
    assert!(invalid_facts.writes.is_empty());
    assert_eq!(invalid_facts.unanalyzable.len(), 1);
}
