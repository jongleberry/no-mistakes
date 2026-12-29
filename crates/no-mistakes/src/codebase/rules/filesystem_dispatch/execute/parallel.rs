use super::rules::{
    agents_md_max_size, ast_grep_ignore_freshness, banned_paths, banned_renamed_files, complexity,
    config_path_references, container_image_policy, coverage_patch, crap,
    csharp_max_lines_per_file, csharp_no_async_void_delegate, csp_allowed_origins,
    declared_payload_compatibility, dependabot_cooldown_policy, dependency_license_policy,
    doc_consistency, docker_build_secrets, duplication, file_extension_policy,
    finite_set_consistency, forbidden_lint_suppressions, forbidden_workspace_closure,
    gh_api_argument_safety, github_actions_action_input_policy, github_actions_action_timeout_pair,
    github_actions_cache_key_policy, github_actions_cache_setup_policy,
    github_actions_checkout_credentials, github_actions_composite_step_schema,
    github_actions_docker_host_ports, github_actions_download_integrity,
    github_actions_job_permissions, github_actions_job_timeouts,
    github_actions_local_action_checkout, github_actions_max_inline_script_lines,
    github_actions_no_insta_snapshot_updates, github_actions_no_required_pr_path_filters,
    github_actions_pinned_hash, github_actions_reusable_workflow_permissions,
    github_actions_run_command_policy, github_actions_script_expressions,
    github_actions_secret_allowlist, github_actions_step_timeouts,
    github_actions_test_timeout_literals, github_actions_vitest_project_selection,
    github_actions_workflow_files, github_actions_workflow_script_paths, integration_test_no_mocks,
    lint_rule_enforcement, lockfile_allowlist, markdown_eval_tests, nested_controls,
    nextjs_redirect_destinations, no_empty_or_comments_only_files, no_git_identity_mutation,
    no_mistakes_config, no_poll_wait_job, no_raw_ephemeral_port, no_sparse_checkout,
    no_test_git_sha, package_json_export_target_prefix, package_json_nested_workspace_coverage,
    package_json_no_exact_versions, package_json_registry_only, package_json_required_fields,
    package_json_workspace_coverage, pnpm_overrides_ban, pnpm_release_age_policy,
    postgres_bounded_statements, postgres_conflict_ordering, postgres_explain_write_rollback,
    postgres_explicit_columns, postgres_generated_column_predicates,
    postgres_grouping_not_aggregation, postgres_idempotent_insert, postgres_indexed_predicates,
    postgres_json_relation_ids, postgres_lock_inventory, postgres_lock_ordering,
    postgres_lock_reason, postgres_lock_written_rows_only, postgres_no_duplicate_keyed_lookups,
    postgres_no_generated_column_writes, postgres_no_offset, postgres_no_test_state_mutation,
    postgres_no_transformed_uuid_predicates, postgres_require_query_annotation,
    postgres_required_predicates, postgres_sql_shape_policy, postgres_sql_statement_policy,
    pr_diff_range, production_dependency_declarations, require_files_in_subdirs,
    require_test_per_subdir, required_companion_imports, required_local_docs, shellcheck_runner,
    strict_package_layout, structured_config_policy, swift_max_lines_per_file, swift_no_raw_print,
    swift_no_unguarded_darwin_import, swift_viewmodel_main_actor,
    terraform_iam_no_undocumented_wildcards, test_email_domain_policy, test_fixture_size_cap,
    test_no_dependency_pins, tsconfig_alias_folder_mapping, tsconfig_file_coverage,
    version_pin_consistency, vite_optimize_deps_nested_imports, vitest_default_excludes,
    vitest_project_policy, vitest_test_correspondence, workspace_package_cycles,
    AGENTS_MD_MAX_SIZE, AST_GREP_IGNORE_FRESHNESS, BANNED_PATHS, BANNED_RENAMED_FILES, COMPLEXITY,
    CONFIG_PATH_REFERENCES, CONTAINER_IMAGE_POLICY, COVERAGE_PATCH, CRAP,
    CSHARP_MAX_LINES_PER_FILE, CSHARP_NO_ASYNC_VOID_DELEGATE, CSP_ALLOWED_ORIGINS,
    DECLARED_PAYLOAD_COMPATIBILITY, DEPENDABOT_COOLDOWN_POLICY, DEPENDENCY_LICENSE_POLICY,
    DOCKER_BUILD_SECRETS, DOC_CONSISTENCY, DUPLICATION, FILE_EXTENSION_POLICY,
    FINITE_SET_CONSISTENCY, FORBIDDEN_LINT_SUPPRESSIONS, FORBIDDEN_WORKSPACE_CLOSURE,
    GH_API_ARGUMENT_SAFETY, GITHUB_ACTIONS_ACTION_INPUT_POLICY, GITHUB_ACTIONS_ACTION_TIMEOUT_PAIR,
    GITHUB_ACTIONS_CACHE_KEY_POLICY, GITHUB_ACTIONS_CACHE_SETUP_POLICY,
    GITHUB_ACTIONS_CHECKOUT_CREDENTIALS, GITHUB_ACTIONS_COMPOSITE_STEP_SCHEMA,
    GITHUB_ACTIONS_DOCKER_HOST_PORTS, GITHUB_ACTIONS_DOWNLOAD_INTEGRITY, GITHUB_ACTIONS_ENV_POLICY,
    GITHUB_ACTIONS_JOB_PERMISSIONS, GITHUB_ACTIONS_JOB_TIMEOUTS,
    GITHUB_ACTIONS_LOCAL_ACTION_CHECKOUT, GITHUB_ACTIONS_MAX_INLINE_SCRIPT_LINES,
    GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES, GITHUB_ACTIONS_NO_POLL_WAIT_JOB,
    GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS, GITHUB_ACTIONS_PINNED_HASH,
    GITHUB_ACTIONS_PR_DIFF_RANGE, GITHUB_ACTIONS_REUSABLE_WORKFLOW_PERMISSIONS,
    GITHUB_ACTIONS_RUN_COMMAND_POLICY, GITHUB_ACTIONS_SCRIPT_EXPRESSIONS,
    GITHUB_ACTIONS_SECRET_ALLOWLIST, GITHUB_ACTIONS_STEP_TIMEOUTS,
    GITHUB_ACTIONS_TEST_TIMEOUT_LITERALS, GITHUB_ACTIONS_VITEST_PROJECT_SELECTION,
    GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS, INTEGRATION_TEST_NO_MOCKS, LINT_RULE_ENFORCEMENT,
    LOCKFILE_ALLOWLIST, MARKDOWN_EVAL_TESTS, NEXTJS_REDIRECT_DESTINATIONS,
    NO_EMPTY_OR_COMMENTS_ONLY_FILES, NO_GIT_IDENTITY_MUTATION, NO_MISTAKES_CONFIG,
    NO_RAW_EPHEMERAL_PORT, NO_SPARSE_CHECKOUT, NO_TEST_GIT_SHA, PACKAGE_JSON_EXPORT_TARGET_PREFIX,
    PACKAGE_JSON_NESTED_WORKSPACE_COVERAGE, PACKAGE_JSON_NO_EXACT_VERSIONS,
    PACKAGE_JSON_REGISTRY_ONLY, PACKAGE_JSON_REQUIRED_FIELDS, PACKAGE_JSON_WORKSPACE_COVERAGE,
    PNPM_OVERRIDES_BAN, PNPM_RELEASE_AGE_POLICY, POSTGRES_ARRAY_COLUMNS,
    POSTGRES_BOUNDED_STATEMENTS, POSTGRES_CATALOG_COUNTS, POSTGRES_COLUMN_CHECK_CONSTRAINTS,
    POSTGRES_COLUMN_NAMING, POSTGRES_COLUMN_REQUIRES_TRIGGER, POSTGRES_CONFLICT_ORDERING,
    POSTGRES_CONSTRAINT_VALIDATE, POSTGRES_DUPLICATE_FUNCTION_BODY,
    POSTGRES_EXPLAIN_WRITE_ROLLBACK, POSTGRES_EXPLICIT_COLUMNS, POSTGRES_FINITE_TEXT_COLUMNS,
    POSTGRES_FK_INDEX, POSTGRES_GENERATED_COLUMN_PREDICATES, POSTGRES_GROUPING_NOT_AGGREGATION,
    POSTGRES_IDEMPOTENT_INSERT, POSTGRES_IDENTIFIER_LENGTH, POSTGRES_INDEXED_PREDICATES,
    POSTGRES_JSON_RELATION_IDS, POSTGRES_KEY_COLUMN_TYPES, POSTGRES_LOCK_INVENTORY,
    POSTGRES_LOCK_ORDERING, POSTGRES_LOCK_REASON, POSTGRES_LOCK_WRITTEN_ROWS_ONLY,
    POSTGRES_MATERIALIZED_VIEW_SHAPE, POSTGRES_NO_ADD_COLUMN, POSTGRES_NO_DUPLICATE_KEYED_LOOKUPS,
    POSTGRES_NO_GENERATED_COLUMN_WRITES, POSTGRES_NO_OFFSET, POSTGRES_NO_TEST_STATE_MUTATION,
    POSTGRES_NO_TRANSFORMED_UUID_PREDICATES, POSTGRES_OBJECT_NAMING, POSTGRES_POLYMORPHIC_TARGET,
    POSTGRES_REDUNDANT_INDEX, POSTGRES_RELATIONAL_STORAGE, POSTGRES_REQUIRED_COMMENTS,
    POSTGRES_REQUIRED_PREDICATES, POSTGRES_REQUIRE_FK_ON_DELETE,
    POSTGRES_REQUIRE_NAMED_CONSTRAINTS, POSTGRES_REQUIRE_QUERY_ANNOTATION,
    POSTGRES_SQL_SHAPE_POLICY, POSTGRES_SQL_STATEMENT_POLICY,
    POSTGRES_STATUS_WITH_LIFECYCLE_TIMESTAMPS, POSTGRES_TABLE_SHAPE,
    PRODUCTION_DEPENDENCY_DECLARATIONS, REACT_NO_NESTED_BUTTONS_AND_LINKS,
    REQUIRED_COMPANION_IMPORTS, REQUIRED_DOC_SECTION, REQUIRED_LOCAL_DOCS,
    REQUIRE_FILES_IN_SUBDIRS, REQUIRE_TEST_PER_SUBDIR, SHELLCHECK_RUNNER, STRICT_PACKAGE_LAYOUT,
    STRUCTURED_CONFIG_POLICY, SWIFT_MAX_LINES_PER_FILE, SWIFT_NO_RAW_PRINT,
    SWIFT_NO_UNGUARDED_DARWIN_IMPORT, SWIFT_VIEWMODEL_MAIN_ACTOR,
    TERRAFORM_IAM_NO_UNDOCUMENTED_WILDCARDS, TEST_EMAIL_DOMAIN_POLICY, TEST_FIXTURE_SIZE_CAP,
    TEST_NO_DEPENDENCY_PINS, TSCONFIG_ALIAS_FOLDER_MAPPING, TSCONFIG_FILE_COVERAGE,
    VERSION_PIN_CONSISTENCY, VITEST_DEFAULT_EXCLUDES, VITEST_PROJECT_POLICY,
    VITEST_TEST_CORRESPONDENCE, VITE_OPTIMIZE_DEPS_NESTED_IMPORTS, WORKSPACE_PACKAGE_CYCLES,
};
use super::{rule_enabled, run_rule, special, timing, RuleRunInputs};
use crate::codebase::rules::{
    dynamodb_access_budgets, dynamodb_access_safety, DYNAMODB_ACCESS_BUDGETS,
    DYNAMODB_ACCESS_SAFETY,
};

macro_rules! declare_rules {
    ($($id:expr => $call:path => $fixture_options:expr),* $(,)?) => {
        const RULES: &[(&str, run_rule::RuleFallback)] = &[$(($id, $call)),*];
    };
}
crate::filesystem_rules!(declare_rules);

pub(super) fn run_enabled_rules(
    inputs: &RuleRunInputs<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) {
    let dup_bodies_id = crate::codebase::rules::test_no_duplicate_bodies::RULE_ID;
    let coord =
        rule_enabled(inputs.config, DUPLICATION) && rule_enabled(inputs.config, dup_bodies_id);
    let owned = (coord && session.is_none()).then(|| {
        crate::codebase::analysis_session::AnalysisSession::new(inputs.sources.observer().cloned())
    });
    let coord_session = session.or(owned.as_deref());
    let run_one = |id, fallback, rule_session| {
        trace_rule(inputs.sources, id, || {
            run_rule::run_rule_with_sources(run_rule::RunRuleRequest {
                rule_id: id,
                fallback,
                root: inputs.root,
                config: inputs.config,
                files: inputs.candidates.candidates(id),
                snapshot: inputs.snapshot,
                next_config_resolver: inputs.next_config_resolver,
                sources: inputs.sources,
                facts: inputs.facts,
                defer_suppression: inputs.defer_suppression,
                session: rule_session,
            })
        })
    };
    rayon::scope(|scope| {
        let mut pair: [Option<(&'static str, run_rule::RuleFallback)>; 2] = [None, None];
        for &(id, fallback) in RULES {
            if !rule_enabled(inputs.config, id) {
                continue;
            }
            if coord && id == dup_bodies_id {
                pair[0] = Some((id, fallback));
            } else if coord && id == DUPLICATION {
                pair[1] = Some((id, fallback));
            } else {
                scope.spawn(move |_| {
                    let result = run_one(id, fallback, session);
                    inputs
                        .acc
                        .lock()
                        .expect("mutex poisoned")
                        .push((id, result));
                });
            }
        }
        if coord {
            scope.spawn(move |_| {
                for (id, fallback) in pair.into_iter().flatten() {
                    let result = run_one(id, fallback, coord_session);
                    inputs
                        .acc
                        .lock()
                        .expect("mutex poisoned")
                        .push((id, result));
                }
            });
        }
        special::spawn(scope, inputs, session);
    });
}

pub(in crate::codebase::rules::filesystem_dispatch) fn trace_rule<T>(
    sources: &crate::codebase::ts_source::SourceStore,
    rule_id: &str,
    run: impl FnOnce() -> T,
) -> T {
    // Rayon rule tasks must install the source owner's observer before nested
    // application workers capture it for their own work counters and spans.
    crate::diagnostics::with_observer(sources.observer().cloned(), || {
        timing::trace_rule(
            sources.observer().map(|observer| observer.as_ref()),
            || format!("analysis.filesystem_rules.{rule_id}"),
            run,
        )
    })
}
