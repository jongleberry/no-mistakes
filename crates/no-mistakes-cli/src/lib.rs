//! The published library links the core engine with all rule implementations.
//!
//! Registration belongs to the engine and is installed by this crate.
//! ```compile_fail
//! use no_mistakes::codebase::rules::rule_set::RuleSet;
//! ```
//!
//! JSONC parser options stay internal to config loading.
//! ```compile_fail
//! use no_mistakes::config::jsonc_parse_options;
//! ```

#[cfg(feature = "test-instrumentation")]
pub mod benchmark_support;
#[cfg(feature = "test-support")]
pub use no_mistakes_core::test_support;
pub use no_mistakes_core::{
    ast, changes, check_discovery, check_parallel, check_ratchet, check_runner, check_tasks, ci,
    cli, cli_entry, config, data_pw_query, diagnostics, effects_query, fetch, fetches, flow_query,
    fx, integration_tests, invocation, perf_trace, playwright, postgres_catalog,
    postgres_lock_inventory, queue, react_traits, registry_extension_query, routes,
    rsc_callers_query, server_routes, skills, swift_api, terraform_api, TestPlan,
};

pub mod codebase {
    pub mod ci_workflows {
        pub use no_mistakes_core::codebase::ci_workflows::{
            ParsedWorkflowSet, PreparedWorkflowDocuments, PreparedWorkflowTopologyInputs,
        };
    }
    pub mod workflow_topology {
        pub use no_mistakes_core::codebase::workflow_topology::{
            load_workflow_topology, load_workflow_topology_from_parsed, render_mermaid,
        };
    }
    pub mod lang_frontends {
        pub use no_mistakes_core::codebase::lang_frontends::kafka_ts_glob_from_v2;
    }
    pub use no_mistakes_core::codebase::{
        analysis_session, check_facts, check_outcome, ci_graph, config, dependencies, fact_panic,
        import_lookup, import_usages, package_analysis, postgres_analysis, queries, symbols,
        syntax_errors, test_discovery, testing_analysis, ts_resolver, ts_source, unique_exports,
        workspace_resolution, workspaces,
    };
    pub use no_mistakes_register_postgres::postgres;

    pub mod lockfile {
        pub use no_mistakes_core::codebase::lockfile::{
            binary_lockfile_warning, detect_lockfiles_at_refs, detect_manager,
            detect_planning_manager, detect_worktree_lockfiles, diff, git_lockfile_path,
            git_ref_exists, git_show_file, is_binary_lockfile, packages_for_optional_diff,
            parse_lockfile, read_worktree_lockfile, validate_diff_inputs, validate_diff_revision,
            LockfileDiff, PackageManager, ResolvedPackage,
        };
    }

    pub mod rules {
        pub use no_mistakes_core::codebase::rules::{
            analysis_policy, canonical_graph_requires_full_file_universe, complexity,
            coverage_patch, disable_directive_audit, filesystem_dispatch, forbidden_calls,
            github_actions_checkout_credentials, github_actions_job_timeouts,
            github_actions_no_required_pr_path_filters,
            github_actions_reusable_workflow_permissions, github_actions_runner_policy,
            github_actions_step_timeouts, github_actions_test_timeout_literals, nested_controls,
            nextjs_no_caching, no_single_enqueue_in_loop, package_json_export_target_prefix,
            partial_graph_plan, pnpm_overrides_ban, postgres_bounded_statements,
            postgres_held_client, postgres_idempotent_insert, postgres_redundant_index,
            postgres_sql_shape_policy, postgres_sql_statement_policy, require_storybook_stories,
            rule_groups, rule_ids, rule_selectors, rule_target_errors, run_filesystem_rules,
            run_filesystem_rules_with_config, run_filesystem_rules_with_files,
            rust_max_lines_per_file, rust_no_inline_tests, source_store_for_files,
            suppress_domain_findings_with_sources, swift_max_lines_per_file,
            swift_no_unguarded_darwin_import, test_no_duplicate_bodies, test_no_skips,
            try_canonical_graph_plan, tsconfig_alias_folder_mapping, tsconfig_gate_coverage,
            validate_rule_options_for_session, vitest_test_correspondence, FindingCause,
            RuleFinding, SuppressedFinding, SuppressionTarget, ADVISORY_RULE_IDS,
            AST_GREP_IGNORE_FRESHNESS, BASH_EMPTY_ARRAY_NOUNSET, CONTAINER_IMAGE_POLICY,
            DEPENDABOT_COOLDOWN_POLICY, DEPENDENCY_LICENSE_POLICY, DOCKER_BUILD_SECRETS,
            DYNAMODB_ACCESS_BUDGETS, DYNAMODB_ACCESS_SAFETY, GITHUB_ACTIONS_ACTION_INPUT_POLICY,
            GITHUB_ACTIONS_CACHE_KEY_POLICY, GITHUB_ACTIONS_CACHE_SETUP_POLICY,
            GITHUB_ACTIONS_CONSISTENT_ACTION_PINS, GITHUB_ACTIONS_ENV_POLICY,
            GITHUB_ACTIONS_JOB_PERMISSIONS, GITHUB_ACTIONS_LOCAL_ACTION_CHECKOUT,
            GITHUB_ACTIONS_MAX_INLINE_SCRIPT_LINES, GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES,
            GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS,
            GITHUB_ACTIONS_REUSABLE_WORKFLOW_PERMISSIONS, GITHUB_ACTIONS_RUNNER_POLICY,
            GITHUB_ACTIONS_RUN_COMMAND_POLICY, GITHUB_ACTIONS_SECRET_ALLOWLIST,
            GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS, INTEGRATION_TEST_NO_MOCKS, LINT_RULE_ENFORCEMENT,
            MARKDOWN_LINK_DISPLAY_TEXT, NO_CROSS_PACKAGE_RELATIVE_IMPORTS,
            NO_FRESH_IDEMPOTENCY_KEY_IN_RETRY, NO_SINGLE_ENQUEUE_IN_LOOP,
            PACKAGE_JSON_EXPORT_TARGET_PREFIX, PACKAGE_JSON_NO_EXACT_VERSIONS,
            PACKAGE_JSON_REQUIRED_FIELDS, PNPM_RELEASE_AGE_POLICY,
            POSTGRES_COLUMN_CHECK_CONSTRAINTS, POSTGRES_GROUPING_NOT_AGGREGATION,
            POSTGRES_INDEXED_PREDICATES, POSTGRES_LOCK_ORDERING, POSTGRES_LOCK_REASON,
            POSTGRES_MATERIALIZED_VIEW_SHAPE, POSTGRES_NO_ADD_COLUMN,
            POSTGRES_NO_DUPLICATE_KEYED_LOOKUPS, POSTGRES_NO_GENERATED_COLUMN_WRITES,
            POSTGRES_NO_OFFSET, POSTGRES_POLYMORPHIC_TARGET, POSTGRES_RELATIONAL_STORAGE,
            POSTGRES_REQUIRE_QUERY_ANNOTATION, POSTGRES_SQL_STATEMENT_POLICY,
            QUERY_REACHED_PER_ITEM, QUEUE_RATE_LIMIT_ERROR_DELAY,
            REACT_NO_NESTED_BUTTONS_AND_LINKS, REACT_NO_SHARED_PENDING_ID, RUST_NO_INLINE_ALLOWS,
            SWIFT_MAX_LINES_PER_FILE, SWIFT_NO_UNGUARDED_DARWIN_IMPORT,
            TERRAFORM_IAM_NO_UNDOCUMENTED_WILDCARDS, TEST_CORRESPONDENCE, TEST_EMAIL_DOMAIN_POLICY,
            TEST_FIXTURE_SIZE_CAP, TEST_NO_DEPENDENCY_PINS, VITE_OPTIMIZE_DEPS_NESTED_IMPORTS,
            ZSH_READONLY_PARAMETER,
        };
    }
}

pub use no_mistakes_register_postgres::{postgres_idempotent_insert, postgres_required_predicates};
pub use no_mistakes_test_plan::audit::{
    audit_test_selection, TestAuditExecutionEvidence, TestAuditObservation,
    TestAuditObservationsArtifact, TestAuditPlanArtifact, TestAuditProvenance, TestAuditReport,
    TestAuditSelectionEvidence, TestAuditSymbol,
};
pub use no_mistakes_test_plan::impacted_checks;
pub use no_mistakes_test_plan::impacted_checks::{run as impacted_checks_run, ImpactedChecksArgs};

#[doc(hidden)]
pub mod tests {
    pub use no_mistakes_core::tests::{
        args, comment_render, hooks, push_edge_warning, push_resource_diagnostics,
        push_unique_warnings, run, targets_commands, targets_directory,
        untraceable_package_dependency_warning, via_details_from_edges, warning_key, AuditArgs,
        AuditFormat, CommentArgs, Confidence, GraphArgs, GraphFormat, GroupTruncation,
        GroupedExecutionTarget, ImpactArgs, ImpactEdgeDetail, ImpactFormat, ImpactReason,
        ImpactedChecksArgs, PlanArgs, PlanCommand, PlanFormat, PlanIncompleteness,
        PlanIncompletenessKind, PlanInventory, PlanInventoryProject, PlanInventoryScope,
        PlanInventorySources, ResourceCallSite, SelectedTest, SelectedTestKind, TargetsArgs,
        TargetsFormat, TestFramework, TestPlan, TestPlanGroupResult, TestsArgs, TestsCommand,
        Warning, WarningKey, WhyArgs, WhyFormat,
    };
    pub use no_mistakes_test_plan::impact_graph::{
        build_test_impact_graph, build_test_impact_graph_for_reverse_query_with_prepared,
        ReverseQueryImpactRequest,
    };
    pub use no_mistakes_test_plan::{
        audit, changed_files, comment, config_invalidation, configured_plan,
        configured_plan_candidates, diff_parser, dotnet_dependency_changes, entrypoint_diagnostics,
        git_diff, graph, impact, impact_graph, json_assets, lockfile_changes,
        package_manifest_changes, plan, plan_output, prepared_plan, setup_candidates,
        stderr_warnings, storage_candidates, storage_dependents, swift_manifest_changes,
        swift_resolved_changes, targets, task_inputs, timing, unread_markdown, unresolved_config,
        why,
    };
}

pub mod dynamodb_api {
    pub use no_mistakes_register_ops::dynamodb::api::{
        budgets, DynamodbAnalyzeOptions, DynamodbAnalyzeReport, DynamodbBudgetsApiOptions,
    };

    pub fn analyze(options: &DynamodbAnalyzeOptions) -> anyhow::Result<DynamodbAnalyzeReport> {
        no_mistakes_register_ops::dynamodb::api::analyze(options)
    }
}

#[cfg(feature = "mermaid-validation")]
pub mod mermaid_validation {
    pub use no_mistakes_rules_quality::mermaid_validation::{
        validate_markdown, MermaidValidationDiagnostic, MermaidValidationDiagnosticCode,
        MermaidValidationResult,
    };
}

mod registration;

ctor::declarative::ctor! {
    // SAFETY: Only publish an immutable static. No allocation, I/O or worker startup.
    #[ctor(unsafe)]
    fn install_rules() {
        no_mistakes_core::codebase::postgres_analysis::register(
            &no_mistakes_register_postgres::ANALYSIS_HOOKS,
        );
        no_mistakes_core::codebase::rules::rule_set::install(registration::rules());
        no_mistakes_core::tests::hooks::install(&no_mistakes_test_plan::CLI_HOOKS);
    }
}
