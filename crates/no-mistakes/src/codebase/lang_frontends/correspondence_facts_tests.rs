use super::CorrespondenceFacts;
use crate::codebase::lang_frontends::test_support::{all_files, fixture, store_for};
use crate::codebase::lang_frontends::{collect_all_lang_facts, LangFrontendConfig};

#[test]
fn correspondence_facts_are_collected_only_on_demand() {
    let root = fixture("");
    let files = all_files(&root);
    let config = LangFrontendConfig {
        go_modules: vec!["go-http".into()],
        php_apps: vec!["php-laravel".into()],
        java_packages: vec!["java-spring".into()],
        kotlin_packages: vec!["kotlin-spring".into()],
        ..Default::default()
    };
    let store = store_for(&files);
    let facts = collect_all_lang_facts(&root, &files, &config, &store);
    for map in [&facts.go, &facts.php, &facts.java, &facts.kotlin] {
        assert!(!map.files.is_empty());
    }
    let php = facts.php_subjects();
    assert!(facts
        .php
        .files
        .keys()
        .any(|path| php.subject(path).is_some()));
    assert!(facts
        .java
        .files
        .keys()
        .all(|path| php.subject(path).is_none()));
    assert!(facts
        .kotlin
        .files
        .keys()
        .all(|path| php.kotlin(path).is_none()));
    assert!(facts.correspondence.get().is_none());
    let parsed: &CorrespondenceFacts = facts.correspondence(&store);
    assert!(std::ptr::eq(parsed, facts.php_subjects()));
    for map in [&facts.go, &facts.php, &facts.java] {
        assert!(map.files.keys().any(|path| parsed.subject(path).is_some()));
    }
    assert!(facts
        .kotlin
        .files
        .keys()
        .any(|path| parsed.kotlin(path).is_some()));
    assert!(std::ptr::eq(parsed, facts.correspondence(&store)));
}

#[test]
fn each_go_file_is_parsed_once_for_the_graph_and_the_rule() {
    // A fixture no other test parses, so a parallel test cannot add to the count.
    let root = fixture("../../test-cases/codebase-analysis/go-exported-names/fixture");
    let files = all_files(&root);
    let config = LangFrontendConfig {
        go_modules: vec![".".into()],
        ..Default::default()
    };
    let store = store_for(&files);

    crate::ast::begin_parse_count(&root);
    let facts = collect_all_lang_facts(&root, &files, &config, &store);
    let names = facts.correspondence(&store);
    let counts = crate::ast::finish_parse_count(&root);

    assert_eq!(counts.len(), facts.go.files.len());
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
    assert!(facts
        .go
        .files
        .keys()
        .all(|path| names.subject(path).is_some()));
}

#[test]
fn php_java_and_kotlin_reuse_discovery_facts_and_parse_each_file_once() {
    let root = fixture("../../test-cases/codebase-analysis/lang-frontend-single-parse/fixture");
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let config =
        crate::config::v2::load_v2_config_from_source_store(&root, None, &visible, &sources)
            .expect("load fixture config");
    let lang_config = LangFrontendConfig {
        php_apps: config.tests.php.apps.clone(),
        java_packages: config.tests.java.packages.clone(),
        kotlin_packages: config.tests.kotlin.packages.clone(),
        ..Default::default()
    };
    let tsconfig = crate::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
        None, &root, &visible, &sources,
    )
    .expect("resolve tsconfig");
    let catalog = std::sync::Arc::new(crate::codebase::ts_resolver::TsConfigCatalog::forced(
        &root,
        tsconfig.clone(),
        None,
    ));
    let discovery_files = crate::codebase::ts_source::discover_files_from_visible(
        &root,
        &config.filesystem.skip_directories,
        &visible,
    );
    let plan = crate::codebase::test_discovery::FrameworkPreparationPlan::for_runners([
        crate::codebase::test_discovery::TestRunner::Php,
        crate::codebase::test_discovery::TestRunner::Java,
        crate::codebase::test_discovery::TestRunner::Kotlin,
    ]);
    let prepared =
        crate::codebase::test_discovery::prepare_test_projects_from_visible_with_sources_and_plan(
            &root,
            &config,
            &visible,
            catalog,
            crate::codebase::test_discovery::PreparedTestProjectRequest {
                discovery_files: &discovery_files,
                graph: (
                    &[],
                    crate::codebase::ts_source::facts::TsFactPlan::default(),
                    crate::codebase::ts_source::facts::TsFactContext::default(),
                ),
                sources: std::sync::Arc::clone(&sources),
                collect_graph_facts: false,
                playwright: None,
                preparation_plan: &plan,
            },
        );

    crate::ast::begin_parse_count(&root);
    let php_discovered = crate::codebase::test_discovery::discover_tests_from_prepared_projects(
        &root,
        &config,
        crate::codebase::test_discovery::TestRunner::Php,
        &prepared,
        &visible,
        &tsconfig,
        Some(&sources),
    )
    .expect("discover php");
    let _java_discovered = crate::codebase::test_discovery::discover_tests_from_prepared_projects(
        &root,
        &config,
        crate::codebase::test_discovery::TestRunner::Java,
        &prepared,
        &visible,
        &tsconfig,
        Some(&sources),
    )
    .expect("discover java");
    let _kotlin_discovered =
        crate::codebase::test_discovery::discover_tests_from_prepared_projects(
            &root,
            &config,
            crate::codebase::test_discovery::TestRunner::Kotlin,
            &prepared,
            &visible,
            &tsconfig,
            Some(&sources),
        )
        .expect("discover kotlin");

    let expected_parsed: Vec<_> = visible
        .iter()
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("php" | "java" | "kt")
            )
        })
        .cloned()
        .collect();
    assert_eq!(expected_parsed.len(), 9, "{expected_parsed:?}");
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
    let temp = crate::test_support::materialize_saved_fixture(&fixture(
        "../../test-cases/codebase-analysis/lang-frontend-single-parse/fixture",
    ));
    let root = temp
        .path()
        .canonicalize()
        .unwrap_or_else(|_| temp.path().to_path_buf());
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let config =
        crate::config::v2::load_v2_config_from_source_store(&root, None, &visible, &sources)
            .expect("load fixture config");

    let php_discovered = crate::codebase::test_discovery::discover_tests_with_snapshot(
        &root,
        &config,
        crate::codebase::test_discovery::TestRunner::Php,
        &snapshot,
    )
    .expect("discover php");
    let _java_discovered = crate::codebase::test_discovery::discover_tests_with_snapshot(
        &root,
        &config,
        crate::codebase::test_discovery::TestRunner::Java,
        &snapshot,
    )
    .expect("discover java");
    let _kotlin_discovered = crate::codebase::test_discovery::discover_tests_with_snapshot(
        &root,
        &config,
        crate::codebase::test_discovery::TestRunner::Kotlin,
        &snapshot,
    )
    .expect("discover kotlin");

    let php_base = root.join("php/tests/LedgerBase.php");
    let php_test = root.join("php/tests/LedgerTest.php");
    assert!(php_discovered.support.contains(&php_base));
    assert!(php_discovered.tests.contains(&php_test));

    let checked: Vec<_> = visible
        .iter()
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("php" | "java" | "kt")
            )
        })
        .collect();
    assert_eq!(checked.len(), 9, "{checked:?}");
    for path in checked {
        assert!(
            sources.existing_queue_tree(path).is_none(),
            "discovery must not retain syntax tree for {path:?}"
        );
        assert!(
            !sources.has_php_discovery_facts(path),
            "discovery-only call must not extract PHP facts for {path:?}"
        );
        assert!(
            !sources.has_jvm_discovery_symbols(path),
            "discovery-only call must not extract JVM symbols for {path:?}"
        );
    }
}
