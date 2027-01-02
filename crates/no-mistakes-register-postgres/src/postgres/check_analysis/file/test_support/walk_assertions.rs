use super::{prepared_embedded_sql, EmbeddedSqlOptions};
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/profile-walk-reuse"),
    )
}

pub(super) fn run_and_verify(
    file: &str,
    profiles: Vec<EmbeddedSqlOptions>,
    postgres_grouping: bool,
    (walks, summaries): (u64, u64),
) -> Vec<(EmbeddedSqlOptions, crate::postgres::EmbeddedSqlFileFacts)> {
    let root = fixture_dir();
    let path = root.join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = oxc_allocator::Allocator::default();
    let program = oxc_parser::Parser::new(&allocator, &source, oxc_span::SourceType::ts())
        .parse()
        .program;
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: profiles,
        postgres_grouping,
        ..Default::default()
    };
    let run = |p: &CheckFactPlan| prepared_embedded_sql(&root, &path, &source, &program, p);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let together =
        no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || run(&plan));
    assert_eq!(together.len(), plan.embedded_sql_options.len());
    if no_mistakes_postgres_engine::TEST_INSTRUMENTATION_ENABLED {
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("postgres.embedded.collections").copied(),
            Some(walks),
            "{file}"
        );
        assert_eq!(
            work.get("postgres.embedded.function_summaries").copied(),
            Some(summaries),
            "{file}"
        );
    }
    for (options, facts) in &together {
        let single = CheckFactPlan {
            embedded_sql_options: vec![options.clone()],
            ..plan.clone()
        };
        assert!(facts == &run(&single)[0].1, "{file}: mismatch {options:?}");
    }
    together
}
