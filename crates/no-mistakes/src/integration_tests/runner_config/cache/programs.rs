use super::{helper_facts, Path, Result, ANALYSIS_COLLECTORS, REQUEST_CACHES};

pub(in crate::integration_tests::runner_config) fn with_request_program<T>(
    path: &Path,
    source: &str,
    analyze: impl for<'a> FnOnce(&'a oxc_ast::ast::Program<'a>, &'a str) -> T,
) -> Result<T> {
    let request = REQUEST_CACHES.with(|caches| {
        let caches = caches.borrow();
        let request = caches.last()?;
        let wants_tokens = request.fact_plan.as_ref().is_some_and(|plan| {
            let path = crate::codebase::ts_resolver::normalize_path(path);
            plan.primary_plan.test_body_paths.contains(&path)
                || plan.graph_plan.test_body_paths.contains(&path)
        });
        Some((
            request.programs.clone(),
            wants_tokens,
            request.sources.clone(),
        ))
    });
    match request {
        Some((cache, wants_tokens, sources)) => {
            let run = || {
                crate::ast::with_token_demand(path, wants_tokens, || {
                    cache.with_program(path, std::sync::Arc::from(source), analyze)
                })
            };
            match sources {
                Some(sources) => {
                    crate::codebase::analysis_session::package_mode::with_commonjs_package_mode(
                        &sources, path, source, run,
                    )
                }
                None => run(),
            }
            .map_err(|detail| {
                anyhow::anyhow!(no_mistakes_ts_facts::syntax_error::located(
                    path.display(),
                    &detail
                ))
            })
        }
        None => crate::ast::with_program(path, source, analyze),
    }
}

pub(in crate::integration_tests) fn with_program<T>(
    path: &Path,
    source: &str,
    analyze: impl for<'a> FnOnce(&'a oxc_ast::ast::Program<'a>, &'a str) -> T,
) -> Result<T> {
    let analyze_program = |program: &oxc_ast::ast::Program<'_>, source: &str| {
        ANALYSIS_COLLECTORS.with(|collectors| {
            if let Some(collector) = collectors.borrow_mut().last_mut() {
                collector.analyses.insert(
                    crate::codebase::ts_resolver::normalize_path(path),
                    crate::integration_tests::analysis::analyze_program(path, program, source),
                );
            }
        });
        helper_facts::collect_helper_facts(path, program, source);
        analyze(program, source)
    };
    with_request_program(path, source, analyze_program)
}
