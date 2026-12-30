use super::{HashMap, Path, PathBuf, RequestCache, REQUEST_CACHES};

impl RequestCache {
    pub(super) fn into_helper_facts(
        mut self,
    ) -> HashMap<PathBuf, crate::codebase::check_facts::CheckFileFacts> {
        if let Some(plan) = &self.fact_plan {
            for path in plan.primary_files.iter().chain(&plan.graph_files) {
                if self.helper_facts.contains_key(path) {
                    continue;
                }
                // Mirror the admission check ordinary collection uses
                // (`collect_fact_map_with_sources`/`_sequential_with_sources`).
                // A primary/graph path can be a non-JS/TS file reached only as
                // a setup-dependency trigger candidate (e.g. a JSON import),
                // and it is never handed to `ParsedProgramCache`, so it must
                // never gain a synthetic TS `parse_error` fact here either.
                if !crate::codebase::dependencies::extract::is_indexable(path) {
                    continue;
                }
                let Some(detail) = self.programs.parse_error(path) else {
                    continue;
                };
                let parse_error =
                    no_mistakes_ts_facts::syntax_error::located(path.display(), &detail);
                self.helper_facts.insert(
                    path.clone(),
                    crate::codebase::check_facts::CheckFileFacts {
                        ts: std::sync::Arc::new(crate::codebase::ts_source::facts::TsFileFacts {
                            parse_error: Some(parse_error.clone()),
                            ..Default::default()
                        }),
                        parse_error: Some(parse_error),
                        parsed: true,
                        ..Default::default()
                    },
                );
            }
        }
        self.helper_facts
    }
}

pub(super) fn collect_helper_facts(path: &Path, program: &oxc_ast::ast::Program<'_>, source: &str) {
    let path = crate::codebase::ts_resolver::normalize_path(path);
    let request = REQUEST_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let request = caches.last_mut()?;
        if !request.helper_fact_paths.insert(path.clone()) {
            return None;
        }
        Some((request.fact_plan.clone()?, request.sources.clone()))
    });
    let Some((request, sources)) = request else {
        return;
    };
    let (plan, playwright) = if request.primary_files.contains(&path) {
        (&request.primary_plan, request.playwright.as_ref())
    } else if request.graph_files.contains(&path) {
        (&request.graph_plan, request.playwright.as_ref())
    } else {
        return;
    };
    let graph_only_plan = plan
        .integration_runner_configs
        .as_ref()
        .is_some_and(|configs| configs.contains(&path))
        .then(|| {
            // Project discovery already consumes the runner-config syntax from
            // this exact Program. Collect the ordinary graph facts now while
            // suppressing only the duplicate runner-config projection.
            let mut graph_only = plan.clone();
            graph_only.integration_runner_configs = None;
            graph_only
        });
    let plan = graph_only_plan.as_ref().unwrap_or(plan);
    let facts = crate::codebase::fact_panic::isolate_untracked(&path, || {
        crate::codebase::check_facts::file_program_with_discovery(
            sources.as_deref(),
            &crate::codebase::check_facts::CheckFactVariant {
                root: &request.root,
                plan,
                playwright,
                collect_tests: !plan.integration
                    || crate::codebase::check_facts::discovery_applies(
                        &request.integration_discovery,
                        &path,
                    ),
            },
            &path,
            source,
            program,
            None,
        )
    })
    .unwrap_or_else(|error| {
        crate::codebase::check_facts::panicked_file_facts(
            &request.root,
            &path,
            plan,
            error,
            Some(std::sync::Arc::from(source)),
        )
    });
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.helper_facts.insert(path, facts);
        }
    });
}
