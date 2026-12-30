use super::*;
use crate::test_support::rule_fixture_root;

fn saved_config(name: &str) -> NoMistakesConfig {
    let file = rule_fixture_root("options-audit")
        .join("issue-4110")
        .join(name);
    serde_yaml::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn in_memory_rule_options_still_validate_shared_policies() {
    let config = saved_config("legacy-policies.yml");
    let exports = config.rules[0]
        .strict_rule_options::<NoOptions>()
        .err()
        .unwrap();
    let inventory = config.rules[1]
        .try_rule_options::<NoOptions>()
        .err()
        .unwrap();
    assert!(exports.to_string().contains("options.unanalyzableSql"));
    assert!(inventory
        .to_string()
        .contains("does not support options.unanalyzable"));
}

fn source_rule_errors(name: &str) -> String {
    let root = rule_fixture_root("options-audit").join("issue-4110");
    let config = saved_config(name);
    let docs =
        crate::codebase::rules::required_local_docs::check_required_doc_section(&root, &config)
            .unwrap_err();
    format!("{docs:#}")
}

#[test]
fn in_memory_source_rule_calls_report_invalid_options() {
    let docs = source_rule_errors("semantic-errors.yml");
    assert!(docs.contains("options.glob"), "{docs}");
}

#[test]
fn in_memory_source_rules_report_invalid_application_scope() {
    let docs = source_rule_errors("legacy-policies.yml");
    assert!(docs.contains("include contains invalid glob"), "{docs}");
}

#[test]
fn in_memory_source_rules_reject_malformed_option_types() {
    let docs = source_rule_errors("malformed-source-options.yml");
    assert!(docs.contains("at options.glob: invalid type"), "{docs}");
}

#[test]
fn every_registered_configurable_rule_id_has_a_unique_option_validator() {
    let mut validated = std::collections::BTreeSet::new();
    for id in [
        crate::codebase::rules::GITHUB_ACTIONS_ACTION_INPUT_POLICY,
        crate::codebase::rules::GITHUB_ACTIONS_CACHE_KEY_POLICY,
        crate::codebase::rules::GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS,
        crate::codebase::rules::QUEUE_RATE_LIMIT_ERROR_DELAY,
        crate::codebase::rules::VITEST_DEFAULT_EXCLUDES,
        crate::codebase::rules::POSTGRES_LOCK_REASON,
        crate::codebase::rules::POSTGRES_ARRAY_COLUMNS,
        crate::codebase::rules::POSTGRES_BOUNDED_STATEMENTS,
        crate::codebase::rules::POSTGRES_CATALOG_COUNTS,
        crate::codebase::rules::POSTGRES_COLUMN_CHECK_CONSTRAINTS,
        crate::codebase::rules::POSTGRES_COLUMN_NAMING,
        crate::codebase::rules::POSTGRES_COLUMN_REQUIRES_TRIGGER,
        crate::codebase::rules::POSTGRES_CONFLICT_ORDERING,
        crate::codebase::rules::POSTGRES_CONSTRAINT_VALIDATE,
        crate::codebase::rules::POSTGRES_DUPLICATE_FUNCTION_BODY,
        crate::codebase::rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK,
        crate::codebase::rules::POSTGRES_EXPLICIT_COLUMNS,
        crate::codebase::rules::POSTGRES_FINITE_TEXT_COLUMNS,
        crate::codebase::rules::POSTGRES_FK_INDEX,
        crate::codebase::rules::POSTGRES_GENERATED_COLUMN_PREDICATES,
        crate::codebase::rules::POSTGRES_GROUPING_NOT_AGGREGATION,
        crate::codebase::rules::postgres_held_client::RULE_ID,
        crate::codebase::rules::POSTGRES_IDEMPOTENT_INSERT,
        crate::codebase::rules::POSTGRES_IDENTIFIER_LENGTH,
        crate::codebase::rules::POSTGRES_INDEXED_PREDICATES,
        crate::codebase::rules::POSTGRES_JSON_RELATION_IDS,
        crate::codebase::rules::POSTGRES_KEY_COLUMN_TYPES,
        crate::codebase::rules::POSTGRES_LOCK_INVENTORY,
        crate::codebase::rules::POSTGRES_LOCK_ORDERING,
        crate::codebase::rules::POSTGRES_LOCK_WRITTEN_ROWS_ONLY,
        crate::codebase::rules::POSTGRES_MATERIALIZED_VIEW_SHAPE,
        crate::codebase::rules::POSTGRES_NO_ADD_COLUMN,
        crate::codebase::rules::POSTGRES_NO_DUPLICATE_KEYED_LOOKUPS,
        crate::codebase::rules::POSTGRES_NO_GENERATED_COLUMN_WRITES,
        crate::codebase::rules::POSTGRES_NO_MUTABLE_SQL_REGISTRY,
        crate::codebase::rules::POSTGRES_NO_OFFSET,
        crate::codebase::rules::POSTGRES_NO_TEST_STATE_MUTATION,
        crate::codebase::rules::POSTGRES_NO_TRANSFORMED_UUID_PREDICATES,
        crate::codebase::rules::POSTGRES_NO_UNBOUNDED_SQL_IDENTIFIER,
        crate::codebase::rules::POSTGRES_OBJECT_NAMING,
        crate::codebase::rules::POSTGRES_POLYMORPHIC_TARGET,
        crate::codebase::rules::POSTGRES_REDUNDANT_INDEX,
        crate::codebase::rules::POSTGRES_RELATIONAL_STORAGE,
        crate::codebase::rules::POSTGRES_REQUIRE_FK_ON_DELETE,
        crate::codebase::rules::POSTGRES_REQUIRE_NAMED_CONSTRAINTS,
        crate::codebase::rules::POSTGRES_REQUIRE_QUERY_ANNOTATION,
        crate::codebase::rules::POSTGRES_REQUIRED_COMMENTS,
        crate::codebase::rules::POSTGRES_REQUIRED_PREDICATES,
        crate::codebase::rules::POSTGRES_SQL_FRAGMENT_ESCAPE,
        crate::codebase::rules::POSTGRES_SQL_SHAPE_POLICY,
        crate::codebase::rules::POSTGRES_SQL_STATEMENT_POLICY,
        crate::codebase::rules::POSTGRES_STATUS_WITH_LIFECYCLE_TIMESTAMPS,
        crate::codebase::rules::POSTGRES_TABLE_SHAPE,
    ]
    .into_iter()
    .chain(
        VALIDATORS
            .iter()
            .flat_map(|group| group.iter().map(|(id, _)| *id)),
    ) {
        assert!(
            validated.insert(id),
            "duplicate option validator registered for `{id}`"
        );
    }
    let missing: Vec<_> = crate::codebase::rules::rule_ids::configurable_rule_ids()
        .filter(|id| !validated.contains(id))
        .collect();
    assert!(
        missing.is_empty(),
        "registered rules missing from VALIDATORS: {missing:?}"
    );
}

#[test]
fn missing_validator_returns_an_internal_error_instead_of_no_options_fallback() {
    let rule: RuleDef = serde_yaml::from_str("rule: missing-validator-rule").unwrap();
    let error = application_errors(Path::new("."), &NoMistakesConfig::default(), &rule)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(
            "internal error: rule `missing-validator-rule` has no registered option validator"
        ),
        "{error}"
    );
}

#[test]
fn strict_rule_options_handles_non_struct_targets_and_enum_error_paths() {
    #[derive(serde::Deserialize)]
    enum Mode {
        Variant { count: usize },
    }
    #[derive(Default, serde::Deserialize)]
    struct EnumOptions {
        mode: Option<Mode>,
    }

    let raw_rule: RuleDef = serde_yaml::from_str("rule: example\noptions:\n  flag: true").unwrap();
    let value: serde_yaml::Value = raw_rule.strict_rule_options().unwrap();
    assert_eq!(value["flag"].as_bool(), Some(true));

    let ok_rule: RuleDef =
        serde_yaml::from_str("rule: example\noptions:\n  mode: !Variant\n    count: 1").unwrap();
    let ok: EnumOptions = ok_rule.strict_rule_options().unwrap();
    assert!(matches!(ok.mode, Some(Mode::Variant { count: 1 })));

    let bad_enum_rule: RuleDef = serde_yaml::from_str(
        "rule: example\nname: enum-case\noptions:\n  mode: !Variant\n    count: bad",
    )
    .unwrap();
    let error = bad_enum_rule
        .strict_rule_options::<EnumOptions>()
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("application `enum-case`"), "{error}");
    assert!(error.contains("options.mode.Variant.count"), "{error}");
}

#[test]
fn push_application_errors_without_origin_or_fallback_keeps_raw_message() {
    let mut out = Vec::new();
    push_application_errors(
        Path::new("."),
        &NoMistakesConfig::default(),
        0,
        None,
        BTreeSet::from(["raw application error".to_string()]),
        &mut out,
    );
    assert_eq!(out, vec!["raw application error"]);
}

#[test]
fn display_config_path_formats_outside_root_path_relative_to_cwd() {
    let cwd = std::env::current_dir().unwrap();
    let rendered = display_config_path(
        &crate::config::resolve(&cwd, Path::new("project")),
        &crate::config::resolve(&cwd, Path::new("configs/fallback.yml")),
    );
    assert_eq!(rendered, "configs/fallback.yml");
}

fn shrink_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
}

fn shrink_config(name: &str) -> NoMistakesConfig {
    serde_yaml::from_str(&std::fs::read_to_string(shrink_dir().join(name)).unwrap()).unwrap()
}

fn shrink_repo() -> tempfile::TempDir {
    use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let repo = materialize_saved_fixture(&shrink_dir());
    git_init(repo.path());
    git_commit_all(repo.path(), "base");
    repo
}

#[test]
fn allow_only_shrinks_is_valid_in_any_config_file_given_a_base() {
    let mut config = shrink_config("head-shrink.yml");
    config.allow_shrink_check = true;
    config.allow_shrink_base = Some("HEAD".to_string());
    let repo = shrink_repo();
    let rule = config.rules[0].clone();
    let context = ValidationContext {
        root: repo.path(),
        config: &config,
    };
    allow_shrink::validate(&rule, &context).unwrap();
}
