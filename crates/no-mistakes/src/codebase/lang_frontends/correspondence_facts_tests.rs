use super::CorrespondenceFacts;
use crate::codebase::lang_frontends::tests_collect::{all_files, fixture, store_for};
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
    assert!(facts.correspondence.get().is_none());
    let parsed: &CorrespondenceFacts = facts.correspondence(&store);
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
