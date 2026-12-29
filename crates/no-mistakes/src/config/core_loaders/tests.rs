use super::{declared_config, load_v2_config, load_v2_config_from_source_store};
use crate::config::v2::{
    load_v2_config_from_visible,
    schema::{
        postgres_executors::{ALL_RULE_IDS, RULE_IDS},
        NoMistakesConfig,
    },
    Unanalyzable,
};
use serde_yaml::Value;
use std::path::{Path, PathBuf};

#[test]
fn source_store_config_loading_uses_the_request_snapshot_and_validates_globs() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.join("../../fixtures/napi/analyze-project-dynamic-import-reachability");
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible_paths = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);

    let config = load_v2_config_from_source_store(&root, None, &visible_paths, &sources)
        .expect("fixture config should load from the canonical source store");
    assert_eq!(config.rules.len(), 1);
    assert_eq!(sources.physical_read_count(), 1);

    let invalid_root =
        manifest_dir.join("../../test-cases/config-v2/invalid-rule-path-filter/fixture");
    let error = load_v2_config(&invalid_root, None)
        .expect_err("an invalid path glob must be rejected during config validation");
    assert!(error
        .to_string()
        .contains("rules[0] (unique-exports).exclude[0]: contains invalid glob `[`"));
}

#[test]
fn registered_validation_hooks_reject_unknown_rule_key_in_full_document() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/config-v2/rule-keys/fixture");
    let path = root.join("unknown-id.yml");
    let error = load_v2_config(&root, Some(&path)).unwrap_err().to_string();
    assert!(error.contains("unknown rule"), "{error}");
}

fn alias_fixture(name: &str) -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/config-fragments-aliases")
            .join(name),
    )
}

fn load_alias(name: &str) -> anyhow::Result<NoMistakesConfig> {
    let root = alias_fixture(name);
    let files = [
        root.join(".no-mistakes.yml"),
        root.join(".no-mistakes/testPlan/extra.yml"),
    ];
    load_v2_config_from_visible(&root, None, &files)
}

#[test]
fn canonical_and_legacy_alias_sections_merge_disjoint_fields() {
    let config = load_alias("disjoint").unwrap();
    let environment = &config.test_plan.vitest.environments["ci"];
    assert_eq!(environment.global_config_fallback, Some(true));
    assert!(environment.groups[0].sample_when_limited);
    let key = crate::config::source_locations::ConfigPath::default()
        .key("testPlan")
        .key("vitest")
        .key("environments")
        .key("ci")
        .key("globalConfigFallback");
    let (path, local) = config.config_provenance.origin(&key).unwrap();
    assert_eq!(path, alias_fixture("disjoint").join(".no-mistakes.yml"));
    let source = std::fs::read_to_string(path).unwrap();
    assert_eq!(
        crate::config::source_locations::ConfigLocations::parse(&source, path)
            .unwrap()
            .line(&local),
        Some(5)
    );
}

#[test]
fn scalar_alias_conflicts_name_both_sources() {
    let error = load_alias("conflict").unwrap_err().to_string();
    assert!(error.contains(".no-mistakes.yml"), "{error}");
    assert!(error.contains("testPlan/extra.yml"), "{error}");
    assert!(error.contains("globalConfigFallback"), "{error}");
}

#[test]
fn deprecated_list_triggers_keep_fragment_paths_and_lines() {
    let root = alias_fixture("deprecated");
    let files = [
        ".no-mistakes.yml",
        ".no-mistakes/checks/extra.yml",
        ".no-mistakes/test_plan/extra.yml",
    ]
    .map(|name| root.join(name));
    let config = load_v2_config_from_visible(&root, None, &files).unwrap();
    assert!(config.test_plan.vitest.deprecated_dependencies_key);
    let findings =
        crate::codebase::rules::no_mistakes_config::check_with_files(&root, &config, &files)
            .unwrap();
    let finding = findings
        .iter()
        .find(|finding| finding.message.contains("missing-old.ts"))
        .unwrap();
    assert_eq!(finding.file, ".no-mistakes/test_plan/extra.yml");
    assert_eq!(finding.line, 5);
}

#[test]
fn all_supported_frameworks_retain_deprecated_aliases() {
    let root = alias_fixture("all-frameworks");
    let config = load_v2_config(&root, None).unwrap();
    let plan = &config.test_plan;
    let frameworks = [
        &plan.dotnet,
        &plan.playwright,
        &plan.vitest,
        &plan.swift,
        &plan.python,
        &plan.go,
        &plan.cargo,
        &plan.rails,
        &plan.php,
        &plan.java,
        &plan.kotlin,
        &plan.elixir,
        &plan.dart,
        &plan.jest,
    ];
    assert!(frameworks
        .iter()
        .all(|framework| framework.deprecated_dependencies_key));
    assert_eq!(
        plan.vitest.full_suite_triggers.ignore_changed_tests.len(),
        1
    );
    let declared = declared_config(&root, None).unwrap();
    assert!(declared["testPlan"]["vitest"]
        .get("fullSuiteTriggers")
        .is_some());
}

#[test]
fn same_file_alias_collisions_remain_invalid_in_declared_and_typed_views() {
    let root = alias_fixture("same-file");
    assert!(load_v2_config(&root, None).is_err());
    let error = declared_config(&root, None).unwrap_err().to_string();
    assert!(error.contains("aliases") && error.contains(".no-mistakes.yml"));
}

#[test]
fn replacement_and_extension_conflict_even_when_empty_for_every_executor_rule() {
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/config/postgres-executor-names/conflict.yml"
    )))
    .unwrap();
    for id in ALL_RULE_IDS {
        let mut rule = config.rules[0].clone();
        rule.rule = (*id).into();
        let error = rule.try_rule_options::<Value>().unwrap_err().to_string();
        assert!(error.contains("cannot both be set"), "{error}");
    }
}

#[test]
fn lock_inventory_requires_scope_but_allows_helper_only_configuration() {
    let bare: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/config/postgres-executor-names/lock-inventory-bare.yml"
    )))
    .unwrap();
    let error = bare.rules[0]
        .try_rule_options::<Value>()
        .unwrap_err()
        .to_string();
    assert!(error.contains("postgres-lock-inventory"), "{error}");
    assert!(error.contains("executorNames: []"), "{error}");

    let helper_only: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/config/postgres-executor-names/lock-inventory-helper-only.yml"
    )))
    .unwrap();
    assert!(helper_only.rules[0].try_rule_options::<Value>().is_ok());
}

#[test]
fn lock_inventory_inherits_executor_scope_and_keeps_reporting_uncertainty() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/postgres-executor-names");
    let config = load_v2_config(&root, Some(&root.join("lock-inventory-inherited.yml"))).unwrap();
    let [app, offset, schema] = config.rules.as_slice() else {
        panic!("expected three rule applications");
    };
    assert_eq!(app.options["importSpecifier"], "@example/db");
    assert_eq!(
        schema.options["executorNames"].as_sequence().unwrap().len(),
        0
    );
    assert_eq!(config.unanalyzable, Some(Unanalyzable::Ignore));
    for rule in [app, schema] {
        assert!(rule.options.get("unanalyzableSql").is_none());
        assert_eq!(
            config.requested_rule_analysis(rule).unwrap().unanalyzable,
            Unanalyzable::Report
        );
    }
    assert_eq!(offset.options["unanalyzableSql"], "advise");
    assert_eq!(
        config.requested_rule_analysis(offset).unwrap().unanalyzable,
        Unanalyzable::Advise
    );
}

#[test]
fn executor_validation_covers_every_prepared_public_rule() {
    let ids = |values: &[&str]| {
        values
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        ids(ALL_RULE_IDS),
        ids(crate::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS)
    );
    assert!(!RULE_IDS.is_empty());
}
