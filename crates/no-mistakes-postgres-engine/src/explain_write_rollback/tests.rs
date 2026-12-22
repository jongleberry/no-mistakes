use super::*;
use no_mistakes_postgres_sql::parse::PreparedSql;

fn project(name: &str) -> ExplainWriteRollbackFile {
    let path = crate::test_support::rule_fixture_root("postgres-explain-write-rollback")
        .join("projection")
        .join(name);
    let sql = std::fs::read_to_string(path).unwrap();
    let prepared = PreparedSql::new(&sql);
    let mut locations = Vec::new();
    let statements = prepared
        .parse_policy_with_locations(Some(&mut locations))
        .unwrap();
    collect(&statements, &locations)
}

#[test]
fn cte_wrapped_direct_writes_retain_outer_locations_and_transaction_outcomes() {
    let file = project("with-writes.sql");
    let plans: Vec<_> = file
        .writes
        .iter()
        .map(|plan| (plan.kind, plan.location.line, plan.autocommit))
        .collect();
    assert_eq!(
        plans,
        [
            ("INSERT", 4, true),
            ("UPDATE", 9, false),
            ("DELETE", 13, false),
            ("MERGE", 17, false),
            ("DELETE", 22, false),
        ],
    );
    assert!(file.unanalyzable.is_empty());
}

#[test]
fn unknown_savepoints_and_dynamic_read_only_settings_report_unanalyzable() {
    let file = project("unanalyzable-controls.sql");
    assert!(file.writes.is_empty());
    let lines: Vec<_> = file
        .unanalyzable
        .iter()
        .map(|item| item.location.line)
        .collect();
    assert_eq!(lines, [2, 3, 6, 7, 8, 9, 10, 11, 12, 13, 16, 17, 18]);
    assert!(format!("{file:?}").contains("UnanalyzablePlan"));
}

#[test]
fn quoted_savepoints_local_set_and_filtered_queries_keep_write_tracking_sound() {
    let file = project("coverage-cases.sql");
    let writes: Vec<_> = file
        .writes
        .iter()
        .map(|plan| (plan.kind, plan.location.line, plan.autocommit))
        .collect();
    assert_eq!(writes, [("UPDATE", 9, false), ("DELETE", 22, true)]);
    assert!(file.unanalyzable.is_empty());
    assert!(format!("{file:?}").contains("WritePlan"));
}

#[test]
fn every_embedded_fixture_executor_call_has_one_recorded_rollback_status() {
    use oxc_ast_visit::{walk, Visit};
    use std::path::{Path, PathBuf};

    fn collect_source_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                collect_source_files(&path, out);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("ts" | "tsx" | "js" | "jsx")
            ) {
                out.push(path);
            }
        }
    }

    struct CallSpanCollector(Vec<(u32, u32)>);
    impl<'a> Visit<'a> for CallSpanCollector {
        fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
            self.0.push((call.span.start, call.span.end));
            walk::walk_call_expression(self, call);
        }
    }

    let root = crate::test_support::rule_fixture_root("postgres-explain-write-rollback")
        .join("embedded")
        .join("src");
    let mut files = Vec::new();
    collect_source_files(&root, &mut files);
    assert!(!files.is_empty());

    let options = crate::EmbeddedSqlOptions {
        import_specifier: "@acme/db".to_owned(),
        executor_names: vec!["write".to_owned()],
        executor_factory_names: vec!["getClient".to_owned()],
        executor_type_names: vec!["PoolClient".to_owned()],
        track_explain_write_rollback: true,
        ..crate::EmbeddedSqlOptions::default()
    };

    let mut total_calls = 0usize;
    for path in files {
        let source = std::fs::read_to_string(&path).unwrap();
        let allocator = oxc_allocator::Allocator::default();
        let source_type = oxc_span::SourceType::from_path(&path).unwrap();
        let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, source_type);
        let facts =
            crate::extract_embedded_sql_from_program(&path, &parsed.program, &source, &options);

        let mut visitor = CallSpanCollector(Vec::new());
        visitor.visit_program(&parsed.program);
        let mut expected: Vec<_> = visitor
            .0
            .into_iter()
            .filter(|span| facts.call_spans.contains(span))
            .collect();
        expected.sort_unstable();
        expected.dedup();

        let recorded: Vec<_> = facts
            .explain_write_rollback
            .iter()
            .map(|r| r.call_span)
            .collect();
        assert_eq!(
            recorded,
            expected,
            "every executor call in {} must have exactly one recorded rollback status",
            path.display()
        );
        total_calls += recorded.len();
    }
    assert!(total_calls > 50);
}
