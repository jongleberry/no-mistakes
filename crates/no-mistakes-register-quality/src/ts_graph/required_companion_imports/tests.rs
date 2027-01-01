use super::helpers::{source_dir_matches, source_extensions, source_info, split_dir_base};
use super::*;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources,
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::rules::filesystem_dispatch::{
    run_filesystem_rules_with_config_snapshot_catalog_sources_facts_suppression_and_session,
    PreparedFilesystemRuleInputs,
};
use no_mistakes_core::codebase::rules::required_companion_imports::configure_fact_plan;
use no_mistakes_core::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/required-companion-imports")
            .join(name),
    )
}

fn file_imports(root: &Path, rel: &str, expected_specifier: &str) -> bool {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&[root.join(rel)]);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        Vec::new(),
        Vec::new(),
        CheckFactPlan {
            production_import_paths: std::sync::Arc::new([root.join(rel)].into_iter().collect()),
            ..Default::default()
        },
        None,
        sources,
    );
    facts
        .get_production_imports(&root.join(rel))
        .unwrap()
        .iter()
        .any(|import| !import.computed && import.specifier == expected_specifier)
}

#[test]
fn strip_source_prefix_requires_path_boundary() {
    let opts = Options {
        strip_source_prefix: "src/".to_string(),
        source_extensions: vec![".tsx".to_string()],
        ..Default::default()
    };
    let extensions = source_extensions(&opts);
    let exclude_basenames = HashSet::new();

    assert_eq!(
        source_info(
            "src-old/Button.tsx",
            &["src-old/Button.tsx".to_string()],
            &opts,
            None,
            &extensions,
            &exclude_basenames,
        )
        .unwrap()
        .import_path,
        "src-old/Button"
    );
    assert_eq!(
        source_info(
            "src/Button.tsx",
            &["src/Button.tsx".to_string()],
            &opts,
            None,
            &extensions,
            &exclude_basenames,
        )
        .unwrap()
        .import_path,
        "Button"
    );
}

#[test]
fn helper_branches_cover_empty_dirs_missing_files_and_extension_normalization() {
    let opts = Options {
        source_extensions: vec!["mts".to_string(), ".mts".to_string()],
        ..Default::default()
    };

    assert!(source_extensions(&Options::default())
        .iter()
        .any(|extension| extension == ".tsx"));
    assert!(source_extensions(&opts)
        .iter()
        .any(|extension| extension == ".mts"));
    assert_eq!(source_extensions(&opts), vec![".mts".to_string()]);
    assert_eq!(
        source_info(
            "src/components/Button.mts",
            &["src/components/Button.mts".to_string()],
            &Options::default(),
            None,
            &source_extensions(&Options::default()),
            &HashSet::new(),
        )
        .unwrap()
        .stem,
        "Button"
    );
    assert!(!source_dir_matches("src/components", "", false));
    assert!(source_dir_matches("src/components", "src/components", true));
    assert!(source_dir_matches(
        "src/components/nested",
        "src/components",
        false
    ));
    assert!(!source_dir_matches(
        "packages/app/src/components",
        "src/components",
        true
    ));
    assert!(!source_dir_matches(
        "packages/app/src/components/nested",
        "src/components",
        false
    ));
    assert!(source_dir_matches(
        "src/components/nested",
        "./src/components",
        false
    ));
    assert!(source_dir_matches(
        "src/components",
        "./ignored/../src/components",
        true
    ));
    assert_eq!(
        split_dir_base("Root.ts"),
        (String::new(), "Root.ts".to_string())
    );
    assert!(!file_imports(
        &fixture_root("fixture"),
        "src/components/DoesNotExist.stories.tsx",
        "@/components/Missing"
    ));
    assert!(!file_imports(
        &fixture_root("fixture"),
        "src/components/Computed.tsx",
        "moduleName"
    ));
}

type CompanionFixtureInputs = (PathBuf, NoMistakesConfig, Vec<PathBuf>, Arc<SourceStore>);

fn companion_fixture() -> CompanionFixtureInputs {
    crate::tests::ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/performance/required-companion-imports"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root).as_ref().clone();
    let sources = snapshot.source_store_for(&root);
    (root, config, files, sources)
}

#[test]
fn companion_demand_does_not_copy_membership_for_a_complete_primary_scope() {
    let (root, config, files, sources) = companion_fixture();
    let mut plan = CheckFactPlan {
        symbols: true,
        ..Default::default()
    };
    let mut demand = no_mistakes_core::check_runner::finite_set_plan::prepare(
        &root, &config, &mut plan, false, false,
    )
    .unwrap();
    configure_fact_plan(&root, &config, &files, &sources, &mut plan).unwrap();
    assert_eq!(plan.production_import_paths.len(), 4);
    demand.include_companion_plan(&plan);
    assert!(demand.has_companion_plan);
    assert!(demand.companion_import_files.is_empty());
    assert_eq!(demand.primary_files(files.clone()), files);
    let demand = no_mistakes_core::check_runner::finite_set_plan::prepare(
        &root, &config, &mut plan, false, false,
    )
    .unwrap();
    assert!(demand.has_companion_plan);
    assert!(demand.companion_import_files.is_empty());
}

#[test]
fn companion_only_demand_retains_its_selected_primary_scope() {
    let (root, config, files, sources) = companion_fixture();
    let mut plan = CheckFactPlan::default();
    let mut demand = no_mistakes_core::check_runner::finite_set_plan::prepare(
        &root, &config, &mut plan, false, false,
    )
    .unwrap();
    assert!(!demand.needs_shared_facts());
    configure_fact_plan(&root, &config, &files, &sources, &mut plan).unwrap();
    demand.include_companion_plan(&plan);
    assert!(demand.needs_shared_facts());
    assert_eq!(demand.companion_import_files.len(), 4);
    let expected = (0..4)
        .map(|index| root.join(format!("stories/group{index}.stories.ts")))
        .collect::<Vec<_>>();
    assert_eq!(demand.primary_files(files), expected);
    assert_eq!(plan.production_import_paths.len(), 4);

    // Invalid companion options fail before reading any source file.
    let mut invalid = NoMistakesConfig::default();
    invalid.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("companionGlobs: 42").unwrap(),
        ..RuleDef::default()
    });
    let empty_sources = no_mistakes_core::codebase::rules::source_store_for_files(&[]);
    let error = configure_fact_plan(
        &root,
        &invalid,
        &[],
        &empty_sources,
        &mut CheckFactPlan::default(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("companionGlobs"), "{error}");
    assert_eq!(empty_sources.physical_read_count(), 0);

    // Unrelated shared parse failures do not poison exact companion demands.
    let prereq_root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check/filesystem-prerequisites"),
    );
    let snapshot = VisiblePathSnapshot::new(&prereq_root);
    let prereq_files = snapshot.paths_for(&prereq_root);
    let prereq_sources = snapshot.source_store_for(&prereq_root);
    for (config_name, failed) in [
        ("companion-excluded.yml", false),
        ("companion-noop.yml", false),
        ("companion-needed.yml", true),
    ] {
        let cfg = no_mistakes_core::config::v2::load_v2_config_from_visible(
            &prereq_root,
            Some(&prereq_root.join(config_name)),
            &prereq_files,
        )
        .unwrap();
        let session = AnalysisSession::disabled();
        session.enable_partial_checks();
        let mut plan = CheckFactPlan {
            graph: no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports(),
            ..Default::default()
        };
        configure_fact_plan(
            &prereq_root,
            &cfg,
            &prereq_files,
            &prereq_sources,
            &mut plan,
        )
        .unwrap();
        plan.require_call_site_paths(&[prereq_root.join("broken.ts")]);
        let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
            &session,
            &prereq_root,
            (prereq_files.as_ref().clone(), Vec::new()),
            plan,
            None,
            Arc::clone(&prereq_sources),
        );
        assert!(facts
            .ts
            .get(&prereq_root.join("broken.ts"))
            .unwrap()
            .parse_error
            .is_some());
        run_filesystem_rules_with_config_snapshot_catalog_sources_facts_suppression_and_session(
            &prereq_root,
            &cfg,
            &prereq_files,
            PreparedFilesystemRuleInputs {
                dependency_graph: None,
                session: Some(&session),
                next_config_resolver: None,
                snapshot: &snapshot,
                vitest_catalog: None,
                sources: Arc::clone(&prereq_sources),
                workflow_documents: None,
                tsconfig_gate_project_inputs: None,
                config_path: None,
            },
            Some(&facts),
            &session,
        )
        .unwrap();
        let incomplete = session.check_failures();
        assert_eq!(
            !incomplete.is_empty(),
            failed,
            "{config_name}: {incomplete:?}"
        );
        if failed {
            assert!(
                incomplete.iter().all(|failure| failure.consumer == RULE_ID
                    && failure.file.as_ref() == Some(&prereq_root.join("broken.ts"))),
                "{config_name}: {incomplete:?}"
            );
        }
    }
}
