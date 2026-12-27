use super::{configured, required_files, SourceDemand, PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::check_outcome::CheckInputFailure;
use crate::codebase::rules::filesystem_dispatch::{
    run_filesystem_rules, run_filesystem_rules_with_files,
};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

fn library_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-reliability/library")
}

#[test]
fn filesystem_library_entrypoints_keep_rule_findings_messages_and_suppressions() {
    let root = library_fixture().canonicalize().unwrap();
    let tracked = [
        ".no-mistakes.yml",
        "playwright.config.ts",
        "reliability.spec.ts",
    ]
    .map(|relative| root.join(relative));

    let discovered = run_filesystem_rules(&root, None).unwrap();
    let explicit = run_filesystem_rules_with_files(&root, None, &tracked).unwrap();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    assert!(configured(&config));
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &tracked);
    let sources = snapshot.source_store_for(&root);
    let demanded = required_files(&root, &config, &tracked, &sources).unwrap();
    assert_eq!(demanded.len(), 2);

    assert_eq!(discovered, explicit);
    let findings: Vec<_> = discovered
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line, finding.rule.as_str()))
        .collect();
    assert_eq!(
        findings,
        [
            ("playwright.config.ts", 3, PLAYWRIGHT_NO_SERIAL),
            ("reliability.spec.ts", 5, PLAYWRIGHT_NO_SERIAL),
            ("reliability.spec.ts", 4, TEST_NO_RETRIES),
        ]
    );
    let retries = discovered
        .iter()
        .find(|finding| finding.rule == TEST_NO_RETRIES)
        .unwrap();
    let text = retries
        .message
        .strip_prefix("Preserve the first test failure. ");
    assert!(text.is_some_and(|text| !text.is_empty()));
}

#[test]
fn filesystem_library_returns_the_unanalyzable_input() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let root = fixture.join("fixture/malformed");
    let config = fixture.join("configs/malformed.yml");
    let error =
        run_filesystem_rules_with_files(&root, Some(&config), &[root.join("broken.spec.ts")])
            .unwrap_err();
    let input = error.downcast_ref::<CheckInputFailure>().unwrap();
    assert_eq!(input.file, Some(PathBuf::from("broken.spec.ts")));
}

#[test]
fn filesystem_library_finds_local_playwright_bindings() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let wrapped_root = fixture.join("fixture/wrapped-fixtures");
    let wrapped_config = fixture.join("configs/wrapped-fixtures.yml");
    let findings = run_filesystem_rules_with_files(
        &wrapped_root,
        Some(&wrapped_config),
        &[
            wrapped_root.join("helpers/wrappers.mts"),
            wrapped_root.join("helpers/test.mts"),
            wrapped_root.join("tests/admin.spec.mts"),
        ],
    )
    .unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");

    let local_root = fixture.join("fixture/local-playwright");
    let local_config = fixture.join("configs/local-playwright.yml");
    let error = run_filesystem_rules(&local_root, Some(&local_config)).unwrap_err();
    let input = error.downcast_ref::<CheckInputFailure>().unwrap();
    assert_eq!(input.file, Some(PathBuf::from("tests/local.spec.ts")));
}

#[test]
fn merging_fact_plans_keeps_both_runner_demands_for_a_shared_test() {
    let fixture = library_fixture();
    let shared_test = fixture.join("reliability.spec.ts");
    let config = fixture.join("playwright.config.ts");
    let mut retries = CheckFactPlan {
        test_reliability_paths: Arc::new(BTreeMap::from([(
            shared_test.clone(),
            SourceDemand {
                standard_tests: true,
                ..Default::default()
            },
        )])),
        ..Default::default()
    };
    let serial = CheckFactPlan {
        test_reliability_paths: Arc::new(BTreeMap::from([
            (
                shared_test.clone(),
                SourceDemand {
                    playwright_tests: true,
                    ..Default::default()
                },
            ),
            (
                config.clone(),
                SourceDemand {
                    playwright_config: true,
                    ..Default::default()
                },
            ),
        ])),
        ..Default::default()
    };

    retries.include(serial);

    let paths = &retries.test_reliability_paths;
    assert_eq!(paths.len(), 2);
    assert!(paths[&shared_test].standard_tests);
    assert!(paths[&shared_test].playwright_tests);
    assert!(paths[&config].playwright_config);
}

#[test]
fn imported_project_lists_parse_each_module_once() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let root = crate::codebase::ts_resolver::normalize_path(&fixture.join("fixture/imported-projects"));
    let config_path = fixture.join("configs/imported-projects.yml");
    let config = crate::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let tracked = [
        "vitest/named.config.ts",
        "vitest/reexport-chain.config.ts",
        "vitest/nested-spread.config.ts",
        "src/billing-projects.ts",
        "src/barrel.ts",
        "src/relay.ts",
        "src/shipping.ts",
        "src/nested-parent.ts",
        "src/nested-child.ts",
    ]
    .map(|rel| crate::codebase::ts_resolver::normalize_path(&root.join(rel)));

    // 1. test-no-retries alone: src/*.ts are resolved via wave without initial demand.
    crate::ast::begin_parse_count(&root);
    let findings = run_filesystem_rules_with_files(&root, Some(&config_path), &tracked).unwrap();
    let counts = crate::ast::finish_parse_count(&root);
    let summary: Vec<_> = findings
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        summary,
        [
            ("src/billing-projects.ts", 1, Some("Vitest test.retry")),
            ("src/nested-child.ts", 1, Some("Vitest test.retry")),
            ("src/shipping.ts", 1, Some("Vitest test.retry")),
        ]
    );
    for path in &tracked {
        assert_eq!(counts.get(path), Some(&1), "{path:?}: {counts:#?}");
    }
    assert!(counts.values().all(|&n| n <= 1), "{counts:#?}");

    // 2. Shared check pass with graph.imports = true: src/*.ts are already parsed once.
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &tracked);
    let sources = snapshot.source_store_for(&root);
    let demanded = required_files(&root, &config, &tracked, &sources).unwrap();
    let plan = CheckFactPlan {
        imports: true,
        test_reliability_project_lists: demanded.values().any(|d| d.retry_config),
        test_reliability_paths: demanded,
        graph: crate::codebase::ts_source::facts::TsFactPlan::imports(),
        ..CheckFactPlan::default()
    };
    crate::ast::begin_parse_count(&root);
    let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        tracked.to_vec(),
        tracked.to_vec(),
        plan,
        None,
        sources,
    );
    let counts = crate::ast::finish_parse_count(&root);
    for path in &tracked {
        assert!(facts.ts.contains_key(path), "missing facts for {path:?}");
        assert_eq!(counts.get(path), Some(&1), "{path:?}: {counts:#?}");
    }
    assert!(counts.values().all(|&n| n <= 1), "{counts:#?}");

    // 3. Unrelated exporting modules must not trigger semantic builds.
    assert_unrelated_exports_skip_semantic_builds(&root, &config);
    // 4. Barrel mutation shapes and CommonJS project-list exports stay covered.
    assert_barrel_mutation_and_commonjs_facts(&root);
}

fn assert_barrel_mutation_and_commonjs_facts(root: &std::path::Path) {
    let barrels = [
        "mutations/barrel-assign.ts",
        "mutations/barrel-object-assign.ts",
        "mutations/barrel-delete.ts",
        "mutations/barrel-update.ts",
    ]
    .map(|rel| crate::codebase::ts_resolver::normalize_path(&root.join(rel)));
    let cjs = crate::codebase::ts_resolver::normalize_path(&root.join("mutations/commonjs-export.cjs"));
    let mut tracked = barrels.to_vec();
    tracked.push(cjs.clone());
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, &tracked);
    let sources = snapshot.source_store_for(root);
    let plan = CheckFactPlan {
        test_reliability_project_lists: true,
        ..CheckFactPlan::default()
    };
    let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        tracked.clone(),
        tracked,
        plan,
        None,
        sources,
    );
    for path in &barrels {
        let lists = facts
            .ts
            .get(path)
            .and_then(|f| f.exported_project_lists.as_ref())
            .unwrap_or_else(|| panic!("expected exported_project_lists for {path:?}"));
        assert!(
            lists
                .changed_imports
                .iter()
                .any(|c| c.name.as_ref() == "unmodifiedProjects"),
            "{path:?}: {:?}",
            lists.changed_imports.iter().map(|c| &c.name).collect::<Vec<_>>()
        );
    }
    let cjs_lists = facts
        .ts
        .get(&cjs)
        .and_then(|f| f.exported_project_lists.as_ref())
        .expect("expected exported_project_lists for commonjs-export.cjs");
    let alias = cjs_lists
        .aliases
        .get("default")
        .expect("expected default alias for commonjs-export.cjs");
    assert_eq!(alias.name.as_ref(), "billingProjects");
}

fn assert_unrelated_exports_skip_semantic_builds(
    root: &std::path::Path,
    config: &crate::config::v2::NoMistakesConfig,
) {
    use crate::diagnostics::{with_observer, InvocationObserver};

    crate::diagnostics::ts_facts_hooks::ensure_registered();
    let base = ["vitest/named.config.ts", "src/billing-projects.ts"]
        .map(|rel| crate::codebase::ts_resolver::normalize_path(&root.join(rel)));
    let mut expanded = base.to_vec();
    for rel in [
        "unrelated/component.tsx",
        "unrelated/arrow-component.tsx",
        "unrelated/object-default.ts",
        "unrelated/named-helpers.ts",
        "unrelated/commonjs-object.cjs",
        "unrelated/barrel-with-helper.ts",
    ] {
        expanded.push(crate::codebase::ts_resolver::normalize_path(&root.join(rel)));
    }
    let count_builds = |tracked: &[PathBuf]| {
        let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, tracked);
        let sources = snapshot.source_store_for(root);
        let demanded = required_files(root, config, tracked, &sources).unwrap();
        let plan = CheckFactPlan {
            imports: true,
            test_reliability_project_lists: demanded.values().any(|d| d.retry_config),
            test_reliability_paths: demanded,
            graph: crate::codebase::ts_source::facts::TsFactPlan::imports(),
            ..CheckFactPlan::default()
        };
        let observer = InvocationObserver::new(true);
        let facts = with_observer(Some(observer.clone()), || {
            crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                root,
                tracked.to_vec(),
                tracked.to_vec(),
                plan,
                None,
                sources,
            )
        });
        for path in tracked {
            assert!(facts.ts.contains_key(path), "missing facts for {path:?}");
        }
        observer
            .snapshot()
            .work
            .get("ts_facts.prepared_semantic_builds")
            .copied()
            .unwrap_or(0)
    };
    let baseline = count_builds(&base);
    let with_unrelated = count_builds(&expanded);
    assert_eq!(baseline, 2);
    assert_eq!(with_unrelated, baseline);
}

#[test]
fn advisories_prefix_configured_message_before_unread_text() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let root = fixture.join("fixture/unread");
    let config_path = fixture.join("configs/unread-advise.yml");
    let mut config = crate::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let custom = "Custom retry guidance.";
    config.rules[0].message = Some(custom.to_owned());
    let file = root.join("playwright/function.config.ts");
    let files = vec![file.clone()];
    let sources = super::super::source_store_for_files(&files);
    let plan = CheckFactPlan {
        test_reliability_paths: Arc::new(BTreeMap::from([(
            file,
            SourceDemand {
                playwright_config: true,
                ..Default::default()
            },
        )])),
        ..Default::default()
    };
    let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.clone(),
        Vec::new(),
        plan,
        None,
        sources.clone(),
    );
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let advisories = super::diagnostics_prepared(
        super::TEST_NO_RETRIES,
        &config,
        super::Inputs {
            root: &root,
            snapshot: &snapshot,
            files: &files,
            sources: &sources,
            facts: Some(&facts),
            session: None,
        },
        true,
    )
    .unwrap()
    .advisories;
    assert!(!advisories.is_empty(), "expected unread advisory");
    assert!(
        advisories.iter().all(|advice| {
            advice.message.starts_with(custom) && advice.message.len() > custom.len()
        }),
        "{advisories:?}"
    );
}

#[test]
fn destructured_vitest_registrations_use_the_namespace_binding() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let root = fixture.join("fixture/layers");
    let config = fixture.join("configs/layers.yml");
    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();
    let lines: Vec<_> = findings
        .iter()
        .filter(|finding| finding.file == "tests/calls.test.ts" && finding.line >= 33)
        .map(|finding| finding.line)
        .collect();
    assert_eq!(lines, [34, 35]);
}

#[test]
fn nested_conditional_configure_options_carry_branch_choices_and_route_uncomparable() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let root = fixture.join("fixture/configure-and-exports");
    let files = [
        "playwright/serial-const-literal-clean.config.ts",
        "tests/configure-nested-choice-clean.spec.ts",
        "tests/configure-nested-choice.spec.ts",
        "tests/configure-nested-uncomparable.spec.ts",
    ]
    .map(|rel| root.join(rel));
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let demand = SourceDemand { playwright_tests: true, ..Default::default() };
    let plan = CheckFactPlan {
        test_reliability_paths: Arc::new(files.iter().map(|p| (p.clone(), demand)).collect()),
        ..Default::default()
    };
    let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
        &root, files.to_vec(), Vec::new(), plan, None, sources.clone(),
    );
    let run = |cfg: &str| {
        let config = crate::config::v2::load_v2_config(&root, Some(&fixture.join(cfg))).unwrap();
        let (mut findings, mut advisories) = (Vec::new(), Vec::new());
        let inputs = |rule| super::diagnostics_prepared(
            rule, &config,
            super::Inputs { root: &root, snapshot: &snapshot, files: &files, sources: &sources, facts: Some(&facts), session: None },
            true,
        ).unwrap();
        for rule in [PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES] {
            let batch = inputs(rule);
            findings.extend(batch.findings);
            advisories.extend(batch.advisories);
        }
        let map = |items: Vec<no_mistakes_rule_kernel::finding::RuleFinding>| {
            let mut out = items
                .into_iter()
                .map(|f| (f.file, f.line, f.rule, f.target))
                .collect::<Vec<_>>();
            out.sort();
            out
        };
        (map(findings), map(advisories))
    };
    let choice = "tests/configure-nested-choice.spec.ts";
    let uncomp = "tests/configure-nested-uncomparable.spec.ts";
    let ordinary = vec![
        (choice.to_string(), 9, PLAYWRIGHT_NO_SERIAL.to_string(), Some("Playwright describe serial mode".to_string())),
        (choice.to_string(), 10, PLAYWRIGHT_NO_SERIAL.to_string(), Some("Playwright describe serial mode".to_string())),
        (choice.to_string(), 11, TEST_NO_RETRIES.to_string(), Some("Playwright retries".to_string())),
        (choice.to_string(), 15, PLAYWRIGHT_NO_SERIAL.to_string(), Some("Playwright describe serial mode".to_string())),
    ];
    let unanalyzable = vec![
        (uncomp.to_string(), 12, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 13, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 15, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 19, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 25, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 29, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 33, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 36, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 36, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 40, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 46, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 49, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 52, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 54, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 59, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 64, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 67, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 78, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 86, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 96, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 100, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 112, TEST_NO_RETRIES.to_string(), Some("unanalyzable".to_string())),
        (uncomp.to_string(), 115, PLAYWRIGHT_NO_SERIAL.to_string(), Some("unanalyzable".to_string())),
    ];
    let (rep_f, rep_a) = run("configs/configure-and-exports.yml");
    let mut rep_exp = ordinary.clone();
    rep_exp.extend(unanalyzable.clone());
    assert_eq!(rep_f, rep_exp);
    assert!(rep_a.is_empty(), "{rep_a:?}");
    let (adv_f, adv_a) = run("configs/configure-and-exports-advise.yml");
    assert_eq!(adv_f, ordinary);
    assert_eq!(adv_a, unanalyzable);
    let (ign_f, ign_a) = run("configs/configure-and-exports-ignore.yml");
    assert_eq!(ign_f, ordinary);
    assert!(ign_a.is_empty(), "{ign_a:?}");
}
