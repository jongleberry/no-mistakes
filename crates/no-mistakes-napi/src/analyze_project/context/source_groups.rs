use no_mistakes::codebase::analysis_session::AnalysisSession as BatchSession;

type ScopeGroup =
    std::collections::BTreeMap<EffectiveScopeKey, (EffectiveScope, Vec<AnalyzeReportRequest>)>;

fn source_groups(
    session: &BatchSession,
    grouped: ScopeGroup,
) -> Vec<(Option<PathBuf>, ScopeGroup)> {
    let mut selections = grouped
        .keys()
        .map(|key| (&key.root, &key.config, key.automatic_config));
    let first = selections.next();
    if selections.all(|selection| Some(selection) == first) {
        return vec![(None, grouped)];
    }
    // Equal read policies can still union fact demand across roots. A relative
    // skip list also depends on its base directory.
    let mut groups = std::collections::BTreeMap::<_, ScopeGroup>::new();
    for (key, entry) in grouped {
        let selected = (!key.automatic_config)
            .then_some(key.config.as_deref())
            .flatten();
        let settings = session.source_settings(&key.root, selected);
        let base = (!settings.skip_files.is_empty()).then(|| key.root.clone());
        let policy = (
            base,
            settings.skip_files,
            settings.max_file_size,
            settings.skip_minified,
        );
        groups.entry(policy).or_default().insert(key, entry);
    }
    if groups.len() == 1 {
        return vec![(None, groups.into_values().next().unwrap())];
    }
    let mut by_root = std::collections::BTreeMap::<_, ScopeGroup>::new();
    for (policy, group) in groups {
        for (key, entry) in group {
            by_root
                .entry((key.root.clone(), policy.clone()))
                .or_default()
                .insert(key, entry);
        }
    }
    by_root
        .into_iter()
        .map(|((root, _), group)| (Some(root), group))
        .collect()
}

fn prepare_source_group(
    options: &AnalyzeProjectOptions,
    sibling_reports: &HashMap<EffectiveScopeKey, Vec<AnalyzeReportRequest>>,
    session: &std::sync::Arc<BatchSession>,
    grouped: ScopeGroup,
) -> Result<HashMap<EffectiveScopeKey, PreparedScope>> {
    let mut scope_plans = Vec::new();
    for (key, (effective, reports)) in grouped {
        let visible_paths = session.prepared_snapshot(&effective.root);
        let scoped_options = AnalyzeProjectOptions {
            root: Some(effective.root.display().to_string()),
            tsconfig: (!effective.automatic_tsconfig)
                .then(|| {
                    effective
                        .tsconfig
                        .as_ref()
                        .map(|path| path.display().to_string())
                })
                .flatten(),
            config: (!effective.automatic_config)
                .then(|| {
                    effective
                        .config
                        .as_ref()
                        .map(|path| path.display().to_string())
                })
                .flatten(),
            filters: options.filters.clone(),
            reports,
        };
        let mut sibling_key = key.clone();
        sibling_key.projection = GraphProjection::default();
        let demand_options = AnalyzeProjectOptions {
            root: scoped_options.root.clone(),
            tsconfig: scoped_options.tsconfig.clone(),
            config: scoped_options.config.clone(),
            filters: options.filters.clone(),
            reports: sibling_reports
                .get(&sibling_key)
                .cloned()
                .expect("sibling scope demand is grouped"),
        };
        scope_plans.push((
            key,
            PreparedScopePlan::prepare(
                &scoped_options,
                &demand_options,
                visible_paths,
                session.clone(),
            )?,
        ));
    }
    let mut sibling_scope_indexes = HashMap::<EffectiveScopeKey, usize>::new();
    for index in 0..scope_plans.len() {
        let mut sibling_key = scope_plans[index].0.clone();
        sibling_key.projection = GraphProjection::default();
        let Some(&sibling_index) = sibling_scope_indexes.get(&sibling_key) else {
            sibling_scope_indexes.insert(sibling_key, index);
            continue;
        };
        let (previous_entries, current_entries) = scope_plans.split_at_mut(index);
        let sibling = &previous_entries[sibling_index];
        let current = &mut current_entries[0];
        current
            .1
            .traversal
            .share_graph_cache_if_equivalent(&sibling.1.traversal);
    }
    let fact_requests = scope_plans
        .iter()
        .flat_map(|(_, scope)| scope.fact_requests())
        .collect();
    let mut collected = no_mistakes::codebase::check_facts::collect_check_fact_batch_with_session(
        session,
        fact_requests,
    )
    .into_iter();
    let mut scopes = HashMap::new();
    for (key, plan) in scope_plans {
        let facts = collected.next().expect("primary scope facts are collected");
        let supplemental = collected
            .next()
            .expect("supplemental scope facts are collected");
        let call_site_facts = collected
            .next()
            .expect("supplemental call-site facts are collected");
        let domain_facts = collected
            .next()
            .expect("missing domain facts are collected");
        scopes.insert(
            key,
            plan.materialize(facts, supplemental, call_site_facts, domain_facts)?,
        );
    }
    Ok(scopes)
}
