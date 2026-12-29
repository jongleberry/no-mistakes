use crate::codebase::check_facts::CheckFactMap;

pub(super) fn counts(run: impl FnOnce() -> Vec<CheckFactMap>) -> (Vec<CheckFactMap>, u64) {
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let maps = crate::diagnostics::with_observer(Some(observer.clone()), run);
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
    _sources: &crate::codebase::ts_source::SourceStore,
    config: &crate::config::v2::NoMistakesConfig,
    facts: &CheckFactMap,
) -> Vec<crate::codebase::rules::RuleFinding> {
    let profiles =
        crate::codebase::postgres::configured_embedded_sql_options_for_checks(config).unwrap();
    let mut out = Vec::new();
    for path in files
        .iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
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
                            loc.position(
                                crate::codebase::postgres::statements::SqlFactSite::Offset(index),
                            )
                        })
                        .map_or_else(
                            || {
                                (
                                    crate::codebase::ts_source::relative_slash_path(root, path),
                                    offset.line,
                                )
                            },
                            |pos| {
                                let target = pos.source_path.as_deref().unwrap_or(path);
                                (
                                    crate::codebase::ts_source::relative_slash_path(root, target),
                                    pos.source_line,
                                )
                            },
                        );
                    out.push(crate::codebase::rules::RuleFinding {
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
