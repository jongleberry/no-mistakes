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

#[path = "correspondence_facts_tests/discovery_tests.rs"]
mod discovery;
