pub(super) struct AnalyzeProjectContext {
    scopes: HashMap<EffectiveScopeKey, PreparedScope>,
    scope_aliases: HashMap<EffectiveScopeKey, EffectiveScopeKey>,
}

impl AnalyzeProjectContext {
    pub(super) fn prepare(options: &AnalyzeProjectOptions) -> Result<Self> {
        super::options::reject_unread_fields(&options.reports)?;
        no_mistakes::ast::with_request_parse_cache(|| Self::prepare_with_cache(options))
    }

    fn prepare_with_cache(options: &AnalyzeProjectOptions) -> Result<Self> {
        if options
            .reports
            .iter()
            .all(|request| super::is_artifact_report(&request.report_type))
        {
            return Ok(Self {
                scopes: HashMap::new(),
                scope_aliases: HashMap::new(),
            });
        }
        let master_root = super::options::resolve_root(options.root.as_deref())?;
        // N-API workers normally have no observer, so this remains a
        // zero-instrumentation session. In-process benchmark/test callers may
        // explicitly scope one without changing the structured response.
        let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(
            no_mistakes::diagnostics::current(),
        );
        let master_snapshot = std::sync::Arc::new(
            no_mistakes::codebase::ts_source::VisiblePathSnapshot::new_observed(
                &master_root,
                session.observer().cloned(),
            ),
        );
        let mut visible_by_root = std::collections::BTreeMap::new();
        let mut scope_aliases = HashMap::new();
        let mut grouped = std::collections::BTreeMap::<
            EffectiveScopeKey,
            (EffectiveScope, Vec<AnalyzeReportRequest>),
        >::new();
        let mut sibling_reports = HashMap::<EffectiveScopeKey, Vec<AnalyzeReportRequest>>::new();
        for request in options
            .reports
            .iter()
            .filter(|request| !super::is_artifact_report(&request.report_type))
        {
            let raw = effective_scope(request, options)?;
            let visible_paths = visible_by_root
                .entry(raw.root.clone())
                .or_insert_with(|| {
                    if shares_batch_ignore_scope(&master_root, &raw.root, &master_snapshot) {
                        master_snapshot.clone()
                    } else {
                        std::sync::Arc::new(
                            no_mistakes::codebase::ts_source::VisiblePathSnapshot::new_observed(
                                &raw.root,
                                session.observer().cloned(),
                            ),
                        )
                    }
                })
                .clone();
            let raw_key = raw.key.clone();
            let effective = raw.normalize_automatic_paths(&visible_paths)?;
            scope_aliases.insert(raw_key, effective.key.clone());
            let mut sibling_key = effective.key.clone();
            sibling_key.projection = GraphProjection::default();
            sibling_reports
                .entry(sibling_key)
                .or_default()
                .push(request.clone());
            grouped
                .entry(effective.key.clone())
                .or_insert_with(|| (effective, Vec::new()))
                .1
                .push(request.clone());
        }
        for (root, snapshot) in &visible_by_root {
            session.insert_visible_paths(root, snapshot.clone());
        }
        let mut scopes = HashMap::new();
        for (policy, group) in source_groups(&session, grouped) {
            let policy_session = match policy {
                Some(root) => session.project_sources(&root)?,
                None => session.clone(),
            };
            scopes.extend(prepare_source_group(
                options,
                &sibling_reports,
                &policy_session,
                group,
            )?);
        }
        // Seed the shared check graph for every scope before any call-site
        // materialization: both share one canonical cache key, and the check
        // seeding must build it from check facts rather than reuse a graph
        // projected from ordinary TS facts.
        for scope in scopes.values_mut() {
            scope.seed_shared_check_canonical_graph()?;
        }
        for scope in scopes.values_mut() {
            scope.materialize_ordinary_call_sites()?;
        }
        for scope in scopes.values_mut() {
            scope.seed_import_only_dependency_graph()?;
            scope.admit_skipped_imports_if_needed()?;
            scope.seed_canonical_graph_if_needed()?;
            scope.seed_symbol_dependent_traversals()?;
            scope.seed_playwright_analyses()?;
        }
        // Every effective scope may seed facts from programs parsed while the
        // scope plans were prepared. Retain those programs until all scopes
        // have materialized, then release them before report execution.
        no_mistakes::ast::clear_request_parse_cache();
        Ok(Self {
            scopes,
            scope_aliases,
        })
    }
}
