pub(crate) struct PrepareFlags<'a> {
    pub deadlines: bool,
    pub allow_shrink_base: Option<&'a str>,
}

pub(crate) fn prepare_with_session(
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
    root: &Path,
    config_path: Option<&Path>,
    tsconfig_path: Option<&Path>,
    effort: Option<no_mistakes::config::v2::Effort>,
    selection: &no_mistakes::codebase::rules::rule_selectors::RuleSelection,
    flags: PrepareFlags<'_>,
) -> Result<PreparedCheckInputs> {
    let (visible_paths, _) = no_mistakes::diagnostics::measure_if_enabled(
        "discovery",
        no_mistakes::diagnostics::TimingKind::Serial,
        || session.visible_paths(root),
    );
    let (config, effective_config_path) = session.config_with_path(root, config_path)?;
    let mut config = config.as_ref().clone();
    config.effort_override = effort;
    config.allow_shrink_base = flags.allow_shrink_base.map(str::to_string);
    config.allow_shrink_explicit_config =
        config_path.is_some_and(|path| !path.as_os_str().is_empty());
    config.allow_shrink_check = config.rules.iter().any(|rule| {
        rule.enabled
            && rule.rule == no_mistakes::codebase::rules::github_actions_job_timeouts::RULE_ID
            && rule
                .options
                .get("allowOnlyShrinks")
                .and_then(serde_yaml::Value::as_bool)
                == Some(true)
    });
    config.postgres_lock_inventory_configured_once = config
        .rule_applications(no_mistakes::codebase::rules::POSTGRES_LOCK_INVENTORY)
        .len()
        == 1;
    let paths = visible_paths.paths_for(root);
    let queues = selection.is_partial() && crate::check_tasks::queues_configured(&config);
    let integration = selection.is_partial() && super::enabled::integration_configured(&config);
    selection.apply_to_config(root, &mut config, &paths);
    let visible_paths = if config.partial_files.is_empty() {
        visible_paths
    } else {
        use no_mistakes::codebase::rules::rule_selectors::{SkippedRule, SkippedRuleReason};
        for (rule, enabled) in [("queues-check", queues), ("integration", integration)] {
            if enabled {
                config.skipped_rules.push(SkippedRule {
                    rule: rule.into(),
                    reason: SkippedRuleReason::RequiresFullCheck,
                    selector: "requires a full check".into(),
                    application_index: None,
                });
            }
        }
        config.skipped_rules.sort();
        let selected: Vec<_> = paths
            .iter()
            .filter(|p| config.partial_files.binary_search(p).is_ok())
            .cloned()
            .collect();
        Arc::new(visible_paths.for_check_files(root, &selected))
    };
    no_mistakes::codebase::rules::validate_rule_options_for_session(
        session,
        root,
        effective_config_path.as_deref(),
        &config,
    )?;
    let tsconfig = session.tsconfig(root, tsconfig_path)?;
    let workspace = SharedWorkspace {
        map: consumers::needs_workspace(&config, tsconfig_path, flags.deadlines)
            .then(|| session.workspace(root)),
        deadlines: flags.deadlines,
        test_body_selection: None,
    };
    let prepared = prepare_from_shared(
        root,
        effective_config_path.as_deref(),
        tsconfig_path,
        visible_paths,
        config,
        tsconfig.as_ref().clone(),
        workspace,
    )?;
    let token_paths = std::sync::Arc::clone(&prepared.test_body_selection.paths);
    no_mistakes::ast::with_token_paths(token_paths, || {
        session.prepare_vitest_project_policy(
            root,
            &prepared.config,
            &prepared.visible_paths.paths_for(root),
            &prepared.visible_paths.source_store_for(root),
        )
    })?;
    failures::record(session, &prepared);
    Ok(prepared)
}
