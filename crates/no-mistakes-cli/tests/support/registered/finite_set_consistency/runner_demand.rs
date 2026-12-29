use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_supplemental_call_sites, CheckFactPlan,
};
use crate::codebase::rules::filesystem_dispatch::{
    run_filesystem_rules_with_config_snapshot_catalog_and_sources, PreparedFilesystemRuleInputs,
};
use crate::codebase::rules::FINITE_SET_CONSISTENCY;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::facts::TsFactPlan;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_core::diagnostics::{with_observer, InvocationObserver};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn runner_prepare_limits_call_fact_work_to_configured_sources() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/finite-set-consistency/call-literals/scoped-demand");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let config_path = root.join("runner-demand.yml");
    let config = crate::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let selected = root.join("schedules.ts");
    let snapshot = VisiblePathSnapshot::new(&root);
    let discovered = snapshot
        .paths_for(&root)
        .iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
        .cloned()
        .collect::<Vec<_>>();
    let sources = snapshot.source_store_for(&root);
    assert_eq!(discovered.len(), 5, "fixture must expose all TS sources");

    let collect = |broad: bool| {
        let observer = InvocationObserver::new(true);
        let session = AnalysisSession::new(Some(Arc::clone(&observer)));
        let mut plan = CheckFactPlan {
            imports: true,
            symbols: true,
            graph: TsFactPlan {
                imports: true,
                call_sites: broad,
                ..Default::default()
            },
            ..Default::default()
        };
        let demand = no_mistakes_core::check_runner::finite_set_plan::prepare(
            &root, &config, &mut plan, broad, false,
        )
        .unwrap();
        assert_eq!(plan.graph.call_sites, broad);
        assert!(plan.call_site_paths.contains(&selected));
        assert_eq!(plan.call_site_paths.len(), 2);
        let primary = demand.primary_files(discovered.clone());
        assert_eq!(primary.len(), discovered.len());
        let supplemental = demand.supplemental_call_site_files(&primary, &[]);
        assert!(supplemental.is_empty());
        let facts = with_observer(Some(Arc::clone(&observer)), || {
            no_mistakes_core::ast::with_request_parse_cache(|| {
                collect_check_facts_with_supplemental_call_sites(
                    &session,
                    &root,
                    (primary, Vec::new()),
                    supplemental,
                    plan,
                    None,
                    Arc::clone(&sources),
                )
            })
        });
        assert_eq!(facts.files().len(), discovered.len());
        observer.snapshot().work
    };

    let scoped_work = collect(false);
    let broad_work = collect(true);
    assert_eq!(scoped_work.get("parse.files"), Some(&5), "{scoped_work:#?}");
    assert_eq!(broad_work.get("parse.files"), Some(&5), "{broad_work:#?}");
    assert_eq!(scoped_work.get("ast.walks"), Some(&2), "{scoped_work:#?}");
    assert_eq!(broad_work.get("ast.walks"), Some(&5), "{broad_work:#?}");

    let results = no_mistakes_core::check_runner::run_all_with_evidence(
        root,
        Some(config_path),
        None,
        false,
        false,
    )
    .unwrap();
    let findings = results
        .rules
        .iter()
        .filter(|finding| finding.rule == FINITE_SET_CONSISTENCY)
        .collect::<Vec<_>>();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].target.as_deref(), Some("missing"));
}

#[test]
fn legacy_prepared_dispatcher_prepares_finite_set_call_facts_once() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/finite-set-consistency/prepared-dispatcher-count"),
    );
    let files = vec![root.join("schedules.mts"), root.join("registry.mts")];
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: FINITE_SET_CONSISTENCY.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(
            r#"
sets:
  - name: schedulerIds
    file: schedules.mts
    kind: ts-call-first-string-argument
    target: ai_agents.upsertJobScheduler
  - name: registryIds
    file: registry.mts
    kind: ts-const-array-property
    target: AI_AGENTS_SCHEDULED_JOBS
    property: id
comparisons:
  - left: schedulerIds
    right: registryIds
"#,
        )
        .unwrap(),
        ..Default::default()
    });

    no_mistakes_core::ast::begin_parse_count(&root);
    let findings = run_filesystem_rules_with_config_snapshot_catalog_and_sources(
        &root,
        &config,
        &files,
        PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: None,
            vitest_catalog: None,
            sources,
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: None,
        },
    )
    .unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
    assert_eq!(counts.get(&root.join("schedules.mts")), Some(&1));
    assert_eq!(counts.get(&root.join("registry.mts")), Some(&1));
    assert_eq!(counts.len(), 2, "{counts:?}");
}
