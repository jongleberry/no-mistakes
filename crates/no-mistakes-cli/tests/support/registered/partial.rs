#[cfg(unix)]
#[test]
fn partial_dispatch_retains_runner_policy_containment_for_reusable_workflow_permissions() {
    use no_mistakes::check_tasks::run_filesystem_rules_check_with_facts;
    use no_mistakes::check_tasks::run_partial;
    use no_mistakes::codebase::analysis_session::AnalysisSession;
    use no_mistakes::codebase::check_facts::CheckFactMap;
    use no_mistakes::codebase::rules::{self, filesystem_dispatch::PreparedFilesystemRuleInputs};
    use no_mistakes::codebase::ts_source::{FileInventory, SourceStore, VisiblePathSnapshot};
    use no_mistakes::config::v2::NoMistakesConfig;
    use no_mistakes::diagnostics::InvocationObserver;
    use std::path::PathBuf;
    use std::sync::Arc;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-runner-policy/fixture/partial-dispatch-containment/repo")
        .canonicalize()
        .unwrap();
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("config-normal.yml")).unwrap())
            .unwrap();
    let workflows = root.join(".github/workflows");
    let files = [
        workflows.join("caller-local.yml"),
        workflows.join("caller-outside.yml"),
        workflows.join("callee-outside.yml"),
        workflows.join("local-callee.yml"),
    ];
    let run = |partial_mode: bool| {
        let observer = InvocationObserver::new(true);
        let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
        let sources = Arc::new(SourceStore::new_observed(
            Arc::new(FileInventory::from_paths(&files)),
            Some(Arc::clone(&observer)),
        ));
        let session = AnalysisSession::new(Some(Arc::clone(&observer)));
        session.enable_partial_checks();
        let mut facts = CheckFactMap::default();
        facts.stats.parse_errors = usize::from(partial_mode);
        let inputs = PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: Some(&session),
            snapshot: &snapshot,
            next_config_resolver: None,
            vitest_catalog: None,
            sources: Arc::clone(&sources),
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: None,
        };
        let findings = if partial_mode {
            run_partial(&root, &config, &files, inputs, Some(&facts), false)
                .unwrap()
                .findings
        } else {
            run_filesystem_rules_check_with_facts(
                &root,
                &config,
                true,
                &files,
                inputs,
                Some(&facts),
                false,
            )
            .unwrap()
            .findings
        };
        let perms: Vec<_> = findings
            .into_iter()
            .filter(|finding| {
                finding.rule == rules::github_actions_reusable_workflow_permissions::RULE_ID
            })
            .collect();
        let work = observer.verbose_snapshot().unwrap().work;
        (
            perms,
            sources.physical_read_count(),
            work.get("yaml.positional_parses").copied().unwrap_or(0),
            work.get("yaml.cache_hits").copied().unwrap_or(0),
        )
    };

    let (normal, normal_reads, normal_pos, normal_hits) = run(false);
    let (partial, partial_reads, partial_pos, partial_hits) = run(true);
    assert_eq!(partial, normal);
    assert_eq!(normal_reads, 2);
    assert_eq!(partial_reads, 2);
    assert_eq!(partial_pos, normal_pos);
    assert!(normal_hits >= 1, "expected positional YAML cache reuse");
    assert_eq!(partial_hits, normal_hits);
    assert_eq!(partial.len(), 3, "{partial:?}");
    assert!(partial.iter().any(
        |finding| finding.file == ".github/workflows/caller-outside.yml"
            && finding
                .message
                .contains("workflow resolves outside the checkout")
    ));
    assert!(partial.iter().any(
        |finding| finding.file == ".github/workflows/callee-outside.yml"
            && finding
                .message
                .contains("workflow resolves outside the checkout")
    ));
    assert!(partial.iter().any(
        |finding| finding.file == ".github/workflows/caller-local.yml"
            && finding
                .message
                .contains("local workflow resolves outside the checkout")
    ));
    assert!(partial
        .iter()
        .all(|finding| !finding.message.contains("without granting")));
}
