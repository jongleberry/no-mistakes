// no-mistakes-disable-file test-correspondence: pattern helpers are imported by the parent from the dependency trigger module
use super::{apply_named_triggers, compile_ordered_patterns, matches_ordered, DependencyTriggers};
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::schema::NamedFullSuiteTrigger;
use std::collections::HashSet;
use std::sync::Arc;

#[test]
fn trigger_import_warning_names_paths_instead_of_entrypoints() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/nx-import-dependencies");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let trigger: NamedFullSuiteTrigger = serde_json::from_value(serde_json::json!({
        "name": "web-nx",
        "taskInputs": [{ "nx": { "project": "apps/web/project.json", "target": "build" } }],
    }))
    .unwrap();
    let mut result = DependencyTriggers::default();
    apply_named_triggers(
        &root,
        &sources,
        std::iter::once(&trigger),
        &[root.join("libs/core/src/index.ts")],
        &HashSet::new(),
        &[],
        &mut result,
    )
    .unwrap();
    let messages: Vec<&str> = result.warnings.iter().map(|w| w.message.as_str()).collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(
        messages[0].contains("the trigger's `paths`"),
        "{messages:?}"
    );
    assert!(!messages[0].contains("entrypoints"), "{messages:?}");
}

#[test]
fn ordered_patterns_trim_before_detecting_negation() {
    let patterns =
        compile_ordered_patterns(&["src/**".to_string(), " !./src/generated/**".to_string()])
            .unwrap();
    assert!(matches_ordered(&patterns, "src/keep.ts"));
    assert!(!matches_ordered(&patterns, "src/generated/a.ts"));
}
