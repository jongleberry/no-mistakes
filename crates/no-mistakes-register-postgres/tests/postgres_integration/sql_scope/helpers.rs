use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;

pub(super) fn counts(run: impl FnOnce() -> Vec<CheckFactMap>) -> (Vec<CheckFactMap>, u64) {
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let maps = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), run);
    let count = observer
        .snapshot()
        .work
        .get("postgres.embedded.collections")
        .copied()
        .unwrap_or(0);
    (maps, count)
}

pub(super) fn assert_embedded_collections(actual: u64, expected: u64, context: &str) {
    if no_mistakes_postgres_engine::TEST_INSTRUMENTATION_ENABLED {
        assert_eq!(actual, expected, "{context}");
    } else {
        assert_eq!(actual, 0, "{context}");
    }
}

pub(super) fn assert_embedded_collections_opt(actual: Option<u64>, expected: u64, context: &str) {
    if no_mistakes_postgres_engine::TEST_INSTRUMENTATION_ENABLED {
        assert_eq!(actual, Some(expected), "{context}");
    } else {
        assert_eq!(actual, None, "{context}");
    }
}

pub(super) fn findings(
    root: &std::path::Path,
    files: &[std::path::PathBuf],
    _sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    facts: &CheckFactMap,
) -> Vec<no_mistakes_core::codebase::rules::RuleFinding> {
    let profiles =
        no_mistakes_register_postgres::postgres::configured_embedded_sql_options_for_checks(config)
            .unwrap();
    let mut out = Vec::new();
    for path in files
        .iter()
        .filter(|path| no_mistakes_core::codebase::dependencies::extract::is_indexable(path))
    {
        for profile in &profiles {
            let Ok(statements) = facts.postgres_statements(path, Some(profile)) else {
                continue;
            };
            for statement in statements {
                for (index, offset) in statement.offset_uses.iter().enumerate() {
                    let (file, line) = statement
                        .variant_locations
                        .as_ref()
                        .and_then(|loc| {
                            loc.position(no_mistakes_register_postgres::postgres::statements::SqlFactSite::Offset(index))
                        })
                        .map_or_else(
                            || {
                                (
                                    no_mistakes_core::codebase::ts_source::relative_slash_path(
                                        root, path,
                                    ),
                                    offset.line,
                                )
                            },
                            |pos| {
                                let target = pos.source_path.as_deref().unwrap_or(path);
                                (
                                    no_mistakes_core::codebase::ts_source::relative_slash_path(
                                        root, target,
                                    ),
                                    pos.source_line,
                                )
                            },
                        );
                    out.push(no_mistakes_core::codebase::rules::RuleFinding {
                        rule: "postgres-no-offset".into(),
                        file,
                        line,
                        message: "OFFSET pagination detected".into(),
                        import: None,
                        target: None,
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
