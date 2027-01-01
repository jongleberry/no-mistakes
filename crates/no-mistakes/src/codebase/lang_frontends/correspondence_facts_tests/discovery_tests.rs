// no-mistakes-disable-file test-correspondence: child module of correspondence_facts_tests.rs
use super::{collect_all_lang_facts, fixture, LangFrontendConfig};
use crate::codebase::test_discovery::{
    discover_tests_from_prepared_projects, discover_tests_with_snapshot,
    prepare_test_projects_from_visible_with_sources_and_plan, FrameworkPreparationPlan,
    PreparedTestProjectRequest, TestRunner,
};
use crate::codebase::ts_resolver::{resolve_tsconfig_from_visible_and_sources, TsConfigCatalog};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::load_v2_config_from_source_store;
use std::path::PathBuf;
use std::sync::Arc;

const SINGLE_PARSE_FIXTURE: &str =
    "../../test-cases/codebase-analysis/lang-frontend-single-parse/fixture";

fn parsed_fixture_paths(visible: &[PathBuf]) -> Vec<PathBuf> {
    let paths: Vec<_> = visible
        .iter()
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("php" | "java" | "kt")
            )
        })
        .cloned()
        .collect();
    assert_eq!(paths.len(), 9, "{paths:?}");
    paths
}

#[test]
fn php_java_and_kotlin_reuse_discovery_facts_and_parse_each_file_once() {
    let root = fixture(SINGLE_PARSE_FIXTURE);
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let config = load_v2_config_from_source_store(&root, None, &visible, &sources)
        .expect("load fixture config");
    let lang_config = LangFrontendConfig {
        php_apps: config.tests.php.apps.clone(),
        java_packages: config.tests.java.packages.clone(),
        kotlin_packages: config.tests.kotlin.packages.clone(),
        ..Default::default()
    };
    let tsconfig = resolve_tsconfig_from_visible_and_sources(None, &root, &visible, &sources)
        .expect("resolve tsconfig");
    let catalog = Arc::new(TsConfigCatalog::forced(&root, tsconfig.clone(), None));
    let discovery_files =
        discover_files_from_visible(&root, &config.filesystem.skip_directories, &visible);
    let plan = FrameworkPreparationPlan::for_runners([
        TestRunner::Php,
        TestRunner::Java,
        TestRunner::Kotlin,
    ]);
    let prepared = prepare_test_projects_from_visible_with_sources_and_plan(
        &root,
        &config,
        &visible,
        catalog,
        PreparedTestProjectRequest {
            discovery_files: &discovery_files,
            graph: (&[], TsFactPlan::default(), TsFactContext::default()),
            sources: Arc::clone(&sources),
            collect_graph_facts: false,
            playwright: None,
            preparation_plan: &plan,
        },
    );

    crate::ast::begin_parse_count(&root);
    let discover = |runner| {
        discover_tests_from_prepared_projects(
            &root,
            &config,
            runner,
            &prepared,
            &visible,
            &tsconfig,
            Some(&sources),
        )
    };
    let php_discovered = discover(TestRunner::Php).expect("discover php");
    let _java_discovered = discover(TestRunner::Java).expect("discover java");
    let _kotlin_discovered = discover(TestRunner::Kotlin).expect("discover kotlin");

    let expected_parsed = parsed_fixture_paths(&visible);
    for path in &expected_parsed {
        assert!(
            sources.existing_queue_tree(path).is_none(),
            "discovery must not retain syntax tree for {path:?}"
        );
    }
    let php_base = root.join("php/tests/LedgerBase.php");
    let php_test = root.join("php/tests/LedgerTest.php");
    let java_test = root.join("java/src/test/java/demo/LedgerTest.java");
    let kotlin_test = root.join("kotlin/src/test/kotlin/demo/LedgerTest.kt");
    assert!(sources.has_php_discovery_facts(&php_base));
    assert!(sources.has_php_discovery_facts(&php_test));
    assert!(sources.has_jvm_discovery_symbols(&java_test));
    assert!(sources.has_jvm_discovery_symbols(&kotlin_test));
    let reads_after_discovery = sources.physical_read_count();

    let facts = collect_all_lang_facts(&root, &visible, &lang_config, &sources);
    let parsed = facts.correspondence(&sources);
    let counts = crate::ast::finish_parse_count(&root);
    assert_eq!(
        sources.physical_read_count(),
        visible.len(),
        "every fixture file should be read once with no second reads"
    );
    assert_eq!(
        sources.physical_read_count() - reads_after_discovery,
        6,
        "facts collection should only read the 3 production files, composer.json, and 2 JVM base files"
    );

    assert!(!sources.has_php_discovery_facts(&php_base));
    assert!(!sources.has_php_discovery_facts(&php_test));
    assert!(!sources.has_jvm_discovery_symbols(&java_test));
    assert!(!sources.has_jvm_discovery_symbols(&kotlin_test));
    assert!(php_discovered.support.contains(&php_base));
    assert!(php_discovered.tests.contains(&php_test));

    for path in &expected_parsed {
        assert_eq!(counts.get(path).copied(), Some(1), "{path:?}: {counts:?}");
    }
    assert!(!counts.contains_key(&root.join("php/composer.json")));

    let php_symbols = parsed.subject(&php_test).expect("php test symbols");
    assert!(
        php_symbols.references.contains("demo.tests.ledgerbase"),
        "{php_symbols:?}"
    );
    assert!(
        php_symbols.php_imports.contains("demo.ledger"),
        "{php_symbols:?}"
    );
    assert!(
        php_symbols.declarations.contains("demo.tests.ledgertest"),
        "{php_symbols:?}"
    );
    assert!(facts
        .php
        .files
        .get(&root.join("php/src/Ledger.php"))
        .is_some_and(|file| file.declarations.iter().any(|name| name == "Ledger")));

    let java_symbols = parsed.subject(&java_test).expect("java test symbols");
    assert!(
        java_symbols.references.contains("LedgerBase"),
        "{java_symbols:?}"
    );
    assert!(
        java_symbols.references.contains("Ledger"),
        "{java_symbols:?}"
    );

    let kotlin_symbols = parsed.kotlin(&kotlin_test).expect("kotlin test symbols");
    assert!(
        kotlin_symbols.type_references.contains("LedgerBase"),
        "{kotlin_symbols:?}"
    );
    assert!(
        kotlin_symbols.calls.contains("Ledger"),
        "{kotlin_symbols:?}"
    );
}

#[test]
fn discovery_without_lang_facts_skips_fact_extraction_and_drops_trees() {
    // Copy the fixture so concurrent parse-count assertions on the shared path stay isolated.
    let temp = crate::test_support::materialize_saved_fixture(&fixture(SINGLE_PARSE_FIXTURE));
    let root = temp
        .path()
        .canonicalize()
        .unwrap_or_else(|_| temp.path().to_path_buf());
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let config = load_v2_config_from_source_store(&root, None, &visible, &sources)
        .expect("load fixture config");

    let discover = |runner| discover_tests_with_snapshot(&root, &config, runner, &snapshot);
    let php_discovered = discover(TestRunner::Php).expect("discover php");
    let _java_discovered = discover(TestRunner::Java).expect("discover java");
    let _kotlin_discovered = discover(TestRunner::Kotlin).expect("discover kotlin");

    let php_base = root.join("php/tests/LedgerBase.php");
    let php_test = root.join("php/tests/LedgerTest.php");
    assert!(php_discovered.support.contains(&php_base));
    assert!(php_discovered.tests.contains(&php_test));

    for path in parsed_fixture_paths(&visible) {
        assert!(
            sources.existing_queue_tree(&path).is_none(),
            "discovery must not retain syntax tree for {path:?}"
        );
        assert!(
            !sources.has_php_discovery_facts(&path),
            "discovery-only call must not extract PHP facts for {path:?}"
        );
        assert!(
            !sources.has_jvm_discovery_symbols(&path),
            "discovery-only call must not extract JVM symbols for {path:?}"
        );
    }
}
