use super::{decode, RuleValidator};
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::NEXTJS_NO_INTERRUPT_BELOW_LOADING, |rule, _| {
        (rules::rule_set::web().nextjs_interrupt_validate_options)(rule)
    }),
    (rules::agents_md_max_size::RULE_ID, |rule, _| {
        (rules::rule_set::quality().validate_agents_md_max_size)(rule)
    }),
    (
        rules::ast_grep_ignore_freshness::RULE_ID,
        decode::<rules::ast_grep_ignore_freshness::Options>,
    ),
    (
        rules::declared_payload_compatibility::RULE_ID,
        decode::<rules::declared_payload_compatibility::DeclaredPayloadCompatibilityOptions>,
    ),
    (rules::dynamodb_access_budgets::RULE_ID, |rule, _| {
        (rules::rule_set::dynamodb().validate_budgets_options)(rule)
    }),
    (rules::dynamodb_access_safety::RULE_ID, |rule, _| {
        (rules::rule_set::dynamodb().validate_safety_options)(rule)
    }),
    (rules::file_extension_policy::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .path_layout
            .validate_file_extension_policy)(rule)
    }),
    (rules::forbidden_dependencies::RULE_ID, |rule, context| {
        rules::forbidden_dependencies::validate::dependencies(rule, context.root)
    }),
    (rules::forbidden_workspace_closure::RULE_ID, |rule, _| {
        rules::forbidden_dependencies::validate::workspace_closure(rule)
    }),
    (
        rules::lockfile_allowlist::RULE_ID,
        decode::<rules::lockfile_allowlist::Options>,
    ),
    (rules::markdown_eval_tests::RULE_ID, |rule, _| {
        (rules::rule_set::quality().validate_markdown_eval_tests)(rule)
    }),
    (rules::markdown_link_display_text::RULE_ID, |rule, _| {
        (rules::rule_set::quality().validate_markdown_link_display_text)(rule)
    }),
    (rules::markdown_structure_budget::RULE_ID, |rule, _| {
        (rules::rule_set::quality().validate_markdown_structure_budget)(rule)
    }),
    (rules::nextjs_redirect_destinations::RULE_ID, |rule, _| {
        (rules::rule_set::web().nextjs_redirect_validate_options)(rule)
    }),
    (
        rules::no_empty_or_comments_only_files::RULE_ID,
        decode::<rules::no_empty_or_comments_only_files::Options>,
    ),
    (rules::NO_MISTAKES_CONFIG, |rule, _| {
        rule.strict_rule_options::<rules::no_mistakes_config::options::Options>()?
            .validate()
    }),
    (
        rules::package_json_export_target_prefix::RULE_ID,
        |rule, _| {
            (rules::rule_set::quality()
                .rust_manifest
                .validate_package_json_export_target_prefix)(rule)
        },
    ),
    (
        rules::package_json_nested_workspace_coverage::RULE_ID,
        |rule, _| {
            (rules::rule_set::quality()
                .package_config
                .validate_nested_workspace_coverage)(rule)
        },
    ),
    (rules::package_json_no_exact_versions::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .package_config
            .validate_no_exact_versions)(rule)
    }),
    (rules::package_json_registry_only::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .package_config
            .validate_registry_only)(rule)
    }),
    (rules::package_json_required_fields::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .rust_manifest
            .validate_package_json_required_fields)(rule)
    }),
    (
        rules::package_json_workspace_coverage::RULE_ID,
        |rule, _| {
            (rules::rule_set::quality()
                .package_config
                .validate_workspace_coverage)(rule)
        },
    ),
    (rules::pnpm_release_age_policy::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .package_config
            .validate_pnpm_release_age_policy)(rule)
    }),
    (rules::require_files_in_subdirs::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .path_layout
            .validate_require_files_in_subdirs)(rule)
    }),
    (rules::require_test_per_subdir::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .path_layout
            .validate_require_test_per_subdir)(rule)
    }),
    (rules::RUST_MAX_LINES_PER_FILE, |rule, _| {
        (rules::rule_set::quality()
            .rust_manifest
            .validate_rust_source)(rule)
    }),
    (rules::RUST_NO_INLINE_ALLOWS, |rule, _| {
        (rules::rule_set::quality()
            .rust_manifest
            .validate_rust_source)(rule)
    }),
    (rules::RUST_NO_INLINE_TESTS, |rule, _| {
        (rules::rule_set::quality()
            .rust_manifest
            .validate_rust_source)(rule)
    }),
    (rules::shellcheck_runner::RULE_ID, |rule, context| {
        rule.strict_rule_options::<rules::shellcheck_runner::Options>()?
            .validate_paths(rule, context.root)
    }),
    (rules::structured_config_policy::RULE_ID, |rule, _| {
        (rules::rule_set::quality()
            .rust_manifest
            .validate_structured_config_policy)(rule)
    }),
    (
        rules::tsconfig_alias_folder_mapping::RULE_ID,
        decode::<rules::tsconfig_alias_folder_mapping::Options>,
    ),
    (
        rules::tsconfig_file_coverage::RULE_ID,
        decode::<rules::tsconfig_file_coverage::Options>,
    ),
    (rules::tsconfig_gate_coverage::RULE_ID, |rule, _| {
        rules::tsconfig_gate_coverage::validate_options(rule)
    }),
    (
        rules::vite_optimize_deps_nested_imports::RULE_ID,
        |rule, _| (rules::rule_set::web().vite_validate_options)(rule),
    ),
    (rules::workspace_package_cycles::RULE_ID, |rule, _| {
        rule.strict_rule_options::<rules::workspace_package_cycles::Options>()?
            .validate()
    }),
    (
        "unique-exports",
        decode::<crate::codebase::unique_exports::UniqueExportsOptions>,
    ),
    (
        "route-consistency",
        decode::<crate::codebase::config::RouteOptions>,
    ),
    (
        "queue-dashboard-reachability",
        decode::<crate::codebase::config::QueueOptions>,
    ),
    (
        "http-route-static-paths",
        decode::<crate::codebase::config::HttpRouteOptions>,
    ),
    (
        "http-call-static-paths",
        decode::<crate::codebase::config::HttpCallOptions>,
    ),
];
