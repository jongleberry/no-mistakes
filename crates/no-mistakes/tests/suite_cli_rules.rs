//! Cli rules integration tests, linked in one harness.
#[path = "cli_check_baseline_ratchet.rs"]
mod cli_check_baseline_ratchet;
#[path = "cli_check_cross_package_relative_imports.rs"]
mod cli_check_cross_package_relative_imports;
#[path = "cli_check_finding_advice.rs"]
mod cli_check_finding_advice;
#[path = "cli_check_human_output.rs"]
mod cli_check_human_output;
#[path = "cli_check_integration_discovery.rs"]
mod cli_check_integration_discovery;
#[path = "cli_check_partial.rs"]
mod cli_check_partial;
#[path = "cli_check_partial_input_scope.rs"]
mod cli_check_partial_input_scope;
#[path = "cli_check_playwright_setup_failure.rs"]
mod cli_check_playwright_setup_failure;
#[path = "cli_check_production_exports_class_extends.rs"]
mod cli_check_production_exports_class_extends;
#[path = "cli_check_production_exports_dynamic_selectors.rs"]
mod cli_check_production_exports_dynamic_selectors;
#[path = "cli_check_production_exports_import_meta_glob.rs"]
mod cli_check_production_exports_import_meta_glob;
#[path = "cli_check_production_exports_importer_gaps.rs"]
mod cli_check_production_exports_importer_gaps;
#[path = "cli_check_production_exports_issue_3175_3176.rs"]
mod cli_check_production_exports_issue_3175_3176;
#[path = "cli_check_production_exports_issue_3221.rs"]
mod cli_check_production_exports_issue_3221;
#[path = "cli_check_production_exports_native.rs"]
mod cli_check_production_exports_native;
#[path = "cli_check_production_exports_script_entry.rs"]
mod cli_check_production_exports_script_entry;
#[path = "cli_check_production_exports_test_only.rs"]
mod cli_check_production_exports_test_only;
#[path = "cli_check_rule_severity.rs"]
mod cli_check_rule_severity;
#[path = "cli_check_terraform_iam_wildcards.rs"]
mod cli_check_terraform_iam_wildcards;
#[path = "cli_check_unused_allow_entries.rs"]
mod cli_check_unused_allow_entries;
#[path = "cli_diagnostics_fallback.rs"]
mod cli_diagnostics_fallback;
#[path = "cli_disable_directive_comments_snapshot.rs"]
mod cli_disable_directive_comments_snapshot;
#[path = "cli_rule_recall_audit.rs"]
mod cli_rule_recall_audit;
#[path = "cli_shell_compatibility.rs"]
mod cli_shell_compatibility;
#[path = "cli_shellcheck_options.rs"]
mod cli_shellcheck_options;
#[path = "cli_shellcheck_policy.rs"]
mod cli_shellcheck_policy;

// Share stateless fixture helpers across the modules in this harness.
#[path = "common/check_json_case.rs"]
mod check_json_case;
#[path = "common/check_json_snapshot.rs"]
mod check_json_snapshot;
#[path = "cli_check_banned_paths.rs"]
mod cli_check_banned_paths;
#[path = "cli_check_constructor_resolution.rs"]
mod cli_check_constructor_resolution;
#[path = "cli_check_deadline_evidence.rs"]
mod cli_check_deadline_evidence;
#[path = "cli_check_declared_payload.rs"]
mod cli_check_declared_payload;
#[path = "cli_check_file_input_analysis.rs"]
mod cli_check_file_input_analysis;
#[path = "cli_check_finite_set.rs"]
mod cli_check_finite_set;
#[path = "cli_check_git_identity_prefixes.rs"]
mod cli_check_git_identity_prefixes;
#[cfg(feature = "mermaid-validation")]
#[path = "cli_check_mermaid.rs"]
mod cli_check_mermaid;
#[path = "cli_check_native_test_rules.rs"]
mod cli_check_native_test_rules;
#[path = "cli_check_playwright_patterns.rs"]
mod cli_check_playwright_patterns;
#[path = "cli_check_playwright_runner_warnings.rs"]
mod cli_check_playwright_runner_warnings;
#[path = "cli_check_react_empty_components.rs"]
mod cli_check_react_empty_components;
#[path = "cli_check_redirect_delegation.rs"]
mod cli_check_redirect_delegation;
#[path = "cli_check_repository_inventory.rs"]
mod cli_check_repository_inventory;
#[path = "cli_check_rule_scope_test_files.rs"]
mod cli_check_rule_scope_test_files;
#[path = "cli_check_rules.rs"]
mod cli_check_rules;
#[path = "cli_check_rules2.rs"]
mod cli_check_rules2;
#[path = "cli_check_rules_agents.rs"]
mod cli_check_rules_agents;
#[path = "cli_check_rules_config_path_references.rs"]
mod cli_check_rules_config_path_references;
#[path = "cli_check_rules_content.rs"]
mod cli_check_rules_content;
#[path = "cli_check_rules_csharp.rs"]
mod cli_check_rules_csharp;
#[path = "cli_check_rules_ephemeral.rs"]
mod cli_check_rules_ephemeral;
#[path = "cli_check_rules_forbidden_calls.rs"]
mod cli_check_rules_forbidden_calls;
#[path = "cli_check_rules_forbidden_calls_arguments.rs"]
mod cli_check_rules_forbidden_calls_arguments;
#[path = "cli_check_rules_forbidden_calls_contract.rs"]
mod cli_check_rules_forbidden_calls_contract;
#[path = "cli_check_rules_forbidden_calls_extends.rs"]
mod cli_check_rules_forbidden_calls_extends;
#[path = "cli_check_rules_forbidden_calls_matrix.rs"]
mod cli_check_rules_forbidden_calls_matrix;
#[path = "cli_check_rules_forbidden_calls_workspace_package.rs"]
mod cli_check_rules_forbidden_calls_workspace_package;
#[path = "cli_check_rules_gh_api_argument_safety.rs"]
mod cli_check_rules_gh_api_argument_safety;
#[path = "cli_check_rules_github.rs"]
mod cli_check_rules_github;
#[path = "cli_check_rules_gitignored.rs"]
mod cli_check_rules_gitignored;
#[path = "cli_check_rules_lexical_masking.rs"]
mod cli_check_rules_lexical_masking;
#[path = "cli_check_rules_markdown_policy.rs"]
mod cli_check_rules_markdown_policy;
#[path = "cli_check_rules_nextjs.rs"]
mod cli_check_rules_nextjs;
#[path = "cli_check_rules_nextjs_tracked.rs"]
mod cli_check_rules_nextjs_tracked;
#[path = "cli_check_rules_package_json_nested_workspace_coverage.rs"]
mod cli_check_rules_package_json_nested_workspace_coverage;
#[path = "cli_check_rules_package_json_required_fields.rs"]
mod cli_check_rules_package_json_required_fields;
#[path = "cli_check_rules_pnpm_overrides_ban.rs"]
mod cli_check_rules_pnpm_overrides_ban;
#[path = "cli_check_rules_pnpm_release_age_policy.rs"]
mod cli_check_rules_pnpm_release_age_policy;
#[path = "cli_check_rules_repository_guards.rs"]
mod cli_check_rules_repository_guards;
#[path = "cli_check_rules_swift.rs"]
mod cli_check_rules_swift;
#[path = "cli_check_rules_test_no_live_repository_scan.rs"]
mod cli_check_rules_test_no_live_repository_scan;
#[path = "cli_check_rules_test_no_live_repository_scan_bounded.rs"]
mod cli_check_rules_test_no_live_repository_scan_bounded;
#[path = "cli_check_rules_test_no_live_repository_scan_caller_roots.rs"]
mod cli_check_rules_test_no_live_repository_scan_caller_roots;
#[path = "cli_check_rules_test_no_live_repository_scan_node_loaders.rs"]
mod cli_check_rules_test_no_live_repository_scan_node_loaders;
#[path = "cli_check_rules_test_no_live_repository_scan_parameter_cause.rs"]
mod cli_check_rules_test_no_live_repository_scan_parameter_cause;
#[path = "cli_check_rules_test_no_live_repository_scan_parameter_roots.rs"]
mod cli_check_rules_test_no_live_repository_scan_parameter_roots;
#[path = "cli_check_rules_test_no_live_repository_scan_provenance.rs"]
mod cli_check_rules_test_no_live_repository_scan_provenance;
#[path = "cli_check_rules_test_no_live_repository_scan_shapes.rs"]
mod cli_check_rules_test_no_live_repository_scan_shapes;
#[path = "cli_check_rules_test_no_live_repository_scan_temporary.rs"]
mod cli_check_rules_test_no_live_repository_scan_temporary;
#[path = "cli_check_rules_tsconfig.rs"]
mod cli_check_rules_tsconfig;
#[path = "cli_check_rules_unconstructed_error_class.rs"]
mod cli_check_rules_unconstructed_error_class;
#[path = "cli_check_rules_version_pin.rs"]
mod cli_check_rules_version_pin;
#[path = "cli_check_rules_workflow_topology.rs"]
mod cli_check_rules_workflow_topology;
#[path = "cli_check_storybook_effort.rs"]
mod cli_check_storybook_effort;
#[path = "cli_check_swift_unit_value.rs"]
mod cli_check_swift_unit_value;
#[path = "cli_check_test_reliability.rs"]
mod cli_check_test_reliability;
#[path = "cli_check_unused_disable_directives.rs"]
mod cli_check_unused_disable_directives;
#[path = "cli_check_version_pin_policy.rs"]
mod cli_check_version_pin_policy;
#[path = "cli_check_workflow_unreadable_policy.rs"]
mod cli_check_workflow_unreadable_policy;
#[path = "cli_checkout_credentials.rs"]
mod cli_checkout_credentials;
#[path = "cli_config_fragments.rs"]
mod cli_config_fragments;
#[path = "cli_config_strict_load.rs"]
mod cli_config_strict_load;
#[path = "cli_container_image_policy_snapshot.rs"]
mod cli_container_image_policy_snapshot;
#[path = "cli_coverage_assertion_owners.rs"]
mod cli_coverage_assertion_owners;
#[path = "cli_dependency_license_policy_snapshot.rs"]
mod cli_dependency_license_policy_snapshot;
#[path = "cli_entrypoint_effect_barrier.rs"]
mod cli_entrypoint_effect_barrier;
#[path = "cli_gha_snapshot_action_input_policy.rs"]
mod cli_gha_snapshot_action_input_policy;
#[path = "cli_gha_snapshot_action_timeout_pair.rs"]
mod cli_gha_snapshot_action_timeout_pair;
#[path = "cli_gha_snapshot_cache_fd_redirects.rs"]
mod cli_gha_snapshot_cache_fd_redirects;
#[path = "cli_gha_snapshot_cache_key_policy.rs"]
mod cli_gha_snapshot_cache_key_policy;
#[path = "cli_gha_snapshot_cache_setup_policy.rs"]
mod cli_gha_snapshot_cache_setup_policy;
#[path = "cli_gha_snapshot_case_patterns.rs"]
mod cli_gha_snapshot_case_patterns;
#[path = "cli_gha_snapshot_checkout_credentials.rs"]
mod cli_gha_snapshot_checkout_credentials;
#[path = "cli_gha_snapshot_command_forms.rs"]
mod cli_gha_snapshot_command_forms;
#[path = "cli_gha_snapshot_composite_step_schema.rs"]
mod cli_gha_snapshot_composite_step_schema;
#[path = "cli_gha_snapshot_consistent_action_pins.rs"]
mod cli_gha_snapshot_consistent_action_pins;
#[path = "cli_gha_snapshot_docker_build_secrets.rs"]
mod cli_gha_snapshot_docker_build_secrets;
#[path = "cli_gha_snapshot_docker_host_ports.rs"]
mod cli_gha_snapshot_docker_host_ports;
#[path = "cli_gha_snapshot_download_integrity.rs"]
mod cli_gha_snapshot_download_integrity;
#[path = "cli_gha_snapshot_env_policy.rs"]
mod cli_gha_snapshot_env_policy;
#[path = "cli_gha_snapshot_escaped_quotes.rs"]
mod cli_gha_snapshot_escaped_quotes;
#[path = "cli_gha_snapshot_inline_script_alignment.rs"]
mod cli_gha_snapshot_inline_script_alignment;
#[path = "cli_gha_snapshot_inline_script_lines.rs"]
mod cli_gha_snapshot_inline_script_lines;
#[path = "cli_gha_snapshot_invalid_yaml.rs"]
mod cli_gha_snapshot_invalid_yaml;
#[path = "cli_gha_snapshot_job_permissions.rs"]
mod cli_gha_snapshot_job_permissions;
#[path = "cli_gha_snapshot_job_timeouts.rs"]
mod cli_gha_snapshot_job_timeouts;
#[path = "cli_gha_snapshot_job_timeouts_shrink.rs"]
mod cli_gha_snapshot_job_timeouts_shrink;
#[path = "cli_gha_snapshot_job_timeouts_shrink_fragments.rs"]
mod cli_gha_snapshot_job_timeouts_shrink_fragments;
#[path = "cli_gha_snapshot_no_insta_snapshot_updates.rs"]
mod cli_gha_snapshot_no_insta_snapshot_updates;
#[path = "cli_gha_snapshot_no_poll_wait_job.rs"]
mod cli_gha_snapshot_no_poll_wait_job;
#[path = "cli_gha_snapshot_pinned_hash.rs"]
mod cli_gha_snapshot_pinned_hash;
#[path = "cli_gha_snapshot_pr_diff_range.rs"]
mod cli_gha_snapshot_pr_diff_range;
#[path = "cli_gha_snapshot_reusable_workflow_permissions.rs"]
mod cli_gha_snapshot_reusable_workflow_permissions;
#[path = "cli_gha_snapshot_run_command_policy.rs"]
mod cli_gha_snapshot_run_command_policy;
#[path = "cli_gha_snapshot_runner_policy.rs"]
mod cli_gha_snapshot_runner_policy;
#[path = "cli_gha_snapshot_script_expressions.rs"]
mod cli_gha_snapshot_script_expressions;
#[path = "cli_gha_snapshot_secret_allowlist.rs"]
mod cli_gha_snapshot_secret_allowlist;
#[path = "cli_gha_snapshot_step_timeouts.rs"]
mod cli_gha_snapshot_step_timeouts;
#[path = "cli_gha_snapshot_test_timeout_literals.rs"]
mod cli_gha_snapshot_test_timeout_literals;
#[path = "cli_gha_snapshot_vitest_project_selection.rs"]
mod cli_gha_snapshot_vitest_project_selection;
#[path = "cli_gha_snapshot_workflow_script_paths.rs"]
mod cli_gha_snapshot_workflow_script_paths;
#[path = "cli_gha_snapshot_workflow_topology.rs"]
mod cli_gha_snapshot_workflow_topology;
#[path = "cli_manifest_unanalyzable.rs"]
mod cli_manifest_unanalyzable;
#[path = "cli_postgres_snapshot_column_check_constraints.rs"]
mod cli_postgres_snapshot_column_check_constraints;
#[path = "cli_postgres_snapshot_polymorphic_target.rs"]
mod cli_postgres_snapshot_polymorphic_target;
#[path = "cli_postgres_snapshot_relational_storage.rs"]
mod cli_postgres_snapshot_relational_storage;
#[path = "cli_rra_snapshot_ast_grep_ignore_freshness.rs"]
mod cli_rra_snapshot_ast_grep_ignore_freshness;
#[path = "cli_rra_snapshot_banned_paths.rs"]
mod cli_rra_snapshot_banned_paths;
#[path = "cli_rra_snapshot_banned_renamed_files.rs"]
mod cli_rra_snapshot_banned_renamed_files;
#[path = "cli_rra_snapshot_no_empty_or_comments_only_files.rs"]
mod cli_rra_snapshot_no_empty_or_comments_only_files;
#[path = "cli_rra_snapshot_no_git_identity_mutation.rs"]
mod cli_rra_snapshot_no_git_identity_mutation;
#[path = "cli_rra_snapshot_no_mistakes_config.rs"]
mod cli_rra_snapshot_no_mistakes_config;
#[path = "cli_rra_snapshot_no_raw_ephemeral_port.rs"]
mod cli_rra_snapshot_no_raw_ephemeral_port;
#[path = "cli_rra_snapshot_no_sparse_checkout.rs"]
mod cli_rra_snapshot_no_sparse_checkout;
#[path = "cli_rra_snapshot_no_test_git_sha.rs"]
mod cli_rra_snapshot_no_test_git_sha;
#[path = "cli_rra_snapshot_require_files_in_subdirs.rs"]
mod cli_rra_snapshot_require_files_in_subdirs;
#[path = "cli_rra_snapshot_require_storybook_stories.rs"]
mod cli_rra_snapshot_require_storybook_stories;
#[path = "cli_rra_snapshot_require_test_per_subdir.rs"]
mod cli_rra_snapshot_require_test_per_subdir;
#[path = "cli_rra_snapshot_strict_package_layout.rs"]
mod cli_rra_snapshot_strict_package_layout;
#[path = "cli_rra_snapshot_structured_config_policy.rs"]
mod cli_rra_snapshot_structured_config_policy;
#[path = "cli_rra_snapshot_unconstructed_error_class.rs"]
mod cli_rra_snapshot_unconstructed_error_class;
#[path = "cli_rrb_snapshot_invalid_utf8.rs"]
mod cli_rrb_snapshot_invalid_utf8;
#[path = "cli_rrb_snapshot_nextjs.rs"]
mod cli_rrb_snapshot_nextjs;
#[path = "cli_rrb_snapshot_policy.rs"]
mod cli_rrb_snapshot_policy;
#[path = "cli_rrb_snapshot_scope.rs"]
mod cli_rrb_snapshot_scope;
#[path = "cli_rrb_snapshot_tests.rs"]
mod cli_rrb_snapshot_tests;
#[path = "cli_rrb_unresolved_policy.rs"]
mod cli_rrb_unresolved_policy;
#[path = "cli_snapshot_coverage_producer_computed_key.rs"]
mod cli_snapshot_coverage_producer_computed_key;
#[path = "cli_test_fixture_size_cap.rs"]
mod cli_test_fixture_size_cap;
#[path = "common/git_tracked_rule.rs"]
mod git_tracked_rule;
#[path = "common/gitignore_fixture.rs"]
mod gitignore_fixture;
#[path = "common/policy_advisories.rs"]
mod policy_advisories;
#[path = "common/saved_fixture.rs"]
mod saved_fixture;

#[path = "cli_rule_options_audit.rs"]
mod cli_rule_options_audit;
#[path = "cli_workflow_option_validation.rs"]
mod cli_workflow_option_validation;

#[path = "cli_gha_snapshot_activity_types.rs"]
mod cli_gha_snapshot_activity_types;

#[path = "cli_gha_snapshot_workflow_policy_bans.rs"]
mod cli_gha_snapshot_workflow_policy_bans;

#[path = "cli_gha_snapshot_local_action_checkout.rs"]
mod cli_gha_snapshot_local_action_checkout;
#[path = "cli_gha_snapshot_required_pr_path_filters.rs"]
mod cli_gha_snapshot_required_pr_path_filters;

#[path = "cli_snapshot_dependabot_cooldown_policy.rs"]
mod cli_snapshot_dependabot_cooldown_policy;

#[path = "cli_snapshot_complexity.rs"]
mod cli_snapshot_complexity;
#[path = "cli_snapshot_coverage_patch.rs"]
mod cli_snapshot_coverage_patch;
#[path = "cli_snapshot_coverage_patch_invalid_utf8.rs"]
mod cli_snapshot_coverage_patch_invalid_utf8;
#[path = "cli_snapshot_coverage_patch_lcov_globs.rs"]
mod cli_snapshot_coverage_patch_lcov_globs;
#[path = "cli_snapshot_coverage_patch_native.rs"]
mod cli_snapshot_coverage_patch_native;
#[path = "cli_snapshot_coverage_patch_range_and_eol.rs"]
mod cli_snapshot_coverage_patch_range_and_eol;
#[path = "cli_snapshot_coverage_patch_strip_prefixes.rs"]
mod cli_snapshot_coverage_patch_strip_prefixes;
#[path = "cli_snapshot_coverage_patch_swift_initializers.rs"]
mod cli_snapshot_coverage_patch_swift_initializers;
#[path = "cli_snapshot_coverage_patch_v8_reconcile.rs"]
mod cli_snapshot_coverage_patch_v8_reconcile;
#[path = "cli_snapshot_crap.rs"]
mod cli_snapshot_crap;
#[path = "cli_snapshot_duplication.rs"]
mod cli_snapshot_duplication;

#[path = "cli_snapshot_csp_allowed_origins.rs"]
mod cli_snapshot_csp_allowed_origins;

#[path = "cli_snapshot_vitest_default_excludes.rs"]
mod cli_snapshot_vitest_default_excludes;
#[path = "cli_snapshot_vitest_project_policy.rs"]
mod cli_snapshot_vitest_project_policy;

#[path = "cli_postgres_snapshot_literal_tables.rs"]
mod cli_postgres_snapshot_literal_tables;

#[path = "cli_postgres_snapshot_literal_comment_names.rs"]
mod cli_postgres_snapshot_literal_comment_names;

#[path = "cli_postgres_snapshot_declared_bounds.rs"]
mod cli_postgres_snapshot_declared_bounds;

#[path = "cli_postgres_option_validation.rs"]
mod cli_postgres_option_validation;
#[path = "cli_postgres_rule_timings.rs"]
mod cli_postgres_rule_timings;
#[path = "cli_postgres_snapshot_materialized_view_shape.rs"]
mod cli_postgres_snapshot_materialized_view_shape;
#[path = "cli_postgres_snapshot_no_duplicate_keyed_lookups.rs"]
mod cli_postgres_snapshot_no_duplicate_keyed_lookups;
#[path = "cli_postgres_unused_disables.rs"]
mod cli_postgres_unused_disables;

#[path = "cli_check_rules_test_no_live_repository_scan_conditional_import.rs"]
mod cli_check_rules_test_no_live_repository_scan_conditional_import;
#[path = "cli_check_rules_test_no_live_repository_scan_env.rs"]
mod cli_check_rules_test_no_live_repository_scan_env;
#[path = "cli_check_rules_test_no_live_repository_scan_env_cause.rs"]
mod cli_check_rules_test_no_live_repository_scan_env_cause;

#[path = "cli_check_production_exports_namespaces.rs"]
mod cli_check_production_exports_namespaces;
#[path = "cli_check_production_exports_precision.rs"]
mod cli_check_production_exports_precision;

#[path = "cli_call_site_assembly.rs"]
mod cli_call_site_assembly;
#[path = "cli_check_production_exports_platform.rs"]
mod cli_check_production_exports_platform;

#[path = "cli_check_rules_test_no_live_repository_scan_forwarded.rs"]
mod cli_check_rules_test_no_live_repository_scan_forwarded;

#[path = "cli_check_rules_test_no_live_repository_scan_analyzers.rs"]
mod cli_check_rules_test_no_live_repository_scan_analyzers;
#[path = "cli_check_rules_test_no_live_repository_scan_context.rs"]
mod cli_check_rules_test_no_live_repository_scan_context;
#[path = "cli_check_rules_test_no_live_repository_scan_issue_3286.rs"]
mod cli_check_rules_test_no_live_repository_scan_issue_3286;
#[path = "cli_check_rules_test_no_live_repository_scan_issue_3355.rs"]
mod cli_check_rules_test_no_live_repository_scan_issue_3355;
#[path = "cli_check_rules_test_no_live_repository_scan_test_origins.rs"]
mod cli_check_rules_test_no_live_repository_scan_test_origins;

#[path = "cli_check_queue_globs.rs"]
mod cli_check_queue_globs;
#[path = "cli_check_queue_waits.rs"]
mod cli_check_queue_waits;
#[path = "cli_check_rules_test_no_live_repository_scan_issue_3354.rs"]
mod cli_check_rules_test_no_live_repository_scan_issue_3354;
#[path = "cli_check_rules_test_no_live_repository_scan_rust.rs"]
mod cli_check_rules_test_no_live_repository_scan_rust;

#[path = "cli_check_queue_wait_wrappers.rs"]
mod cli_check_queue_wait_wrappers;

#[path = "cli_check_queue_required_options.rs"]
mod cli_check_queue_required_options;

#[path = "cli_check_queue_class_fields.rs"]
mod cli_check_queue_class_fields;

#[path = "cli_check_queue_worker_declarations.rs"]
mod cli_check_queue_worker_declarations;

#[path = "cli_check_queue_standalone_policies.rs"]
mod cli_check_queue_standalone_policies;

#[path = "cli_check_queue_unread_files.rs"]
mod cli_check_queue_unread_files;

#[path = "cli_check_queue_followups.rs"]
mod cli_check_queue_followups;

#[path = "cli_check_queue_priority.rs"]
mod cli_check_queue_priority;

#[path = "cli_check_queue_diagnostics.rs"]
mod cli_check_queue_diagnostics;

#[path = "cli_check_queue_rate_limit.rs"]
mod cli_check_queue_rate_limit;

#[path = "cli_check_queue_debounce_ttl.rs"]
mod cli_check_queue_debounce_ttl;

#[path = "cli_check_queue_shared_rate_limit.rs"]
mod cli_check_queue_shared_rate_limit;

#[path = "cli_check_rules_no_single_enqueue_in_loop.rs"]
mod cli_check_rules_no_single_enqueue_in_loop;

#[path = "cli_check_rules_queue_no_enqueue_in_transaction.rs"]
mod cli_check_rules_queue_no_enqueue_in_transaction;
#[path = "cli_check_rules_queue_rate_limit_error_delay.rs"]
mod cli_check_rules_queue_rate_limit_error_delay;

#[path = "cli_suppression_index.rs"]
mod cli_suppression_index;

#[path = "cli_queue_factory_wrappers.rs"]
mod cli_queue_factory_wrappers;

#[path = "cli_config_rule_validation.rs"]
mod cli_config_rule_validation;

#[path = "cli_react_nested_controls_snapshot.rs"]
mod cli_react_nested_controls_snapshot;

#[cfg(unix)]
#[path = "cli_unreadable_rule_inputs.rs"]
mod cli_unreadable_rule_inputs;

#[path = "cli_unreadable_selected_files.rs"]
mod cli_unreadable_selected_files;

#[path = "cli_conditional_require_consumers.rs"]
mod cli_conditional_require_consumers;

#[path = "cli_test_correspondence.rs"]
mod cli_test_correspondence;

#[path = "cli_snapshot_cross_module.rs"]
mod cli_snapshot_cross_module;

#[path = "cli_runner_policy_control_text.rs"]
mod cli_runner_policy_control_text;

#[path = "cli_check_postgres_supplement.rs"]
mod cli_check_postgres_supplement;
#[path = "cli_check_postgres_supplement_drops.rs"]
mod cli_check_postgres_supplement_drops;
#[path = "cli_check_postgres_supplement_exprs.rs"]
mod cli_check_postgres_supplement_exprs;
#[path = "cli_check_postgres_supplement_fallbacks.rs"]
mod cli_check_postgres_supplement_fallbacks;
#[path = "cli_check_postgres_supplement_indexes.rs"]
mod cli_check_postgres_supplement_indexes;
#[path = "cli_check_postgres_supplement_objects.rs"]
mod cli_check_postgres_supplement_objects;
#[path = "cli_check_postgres_supplement_scoping.rs"]
mod cli_check_postgres_supplement_scoping;
#[path = "cli_check_postgres_supplement_skip_pk.rs"]
mod cli_check_postgres_supplement_skip_pk;
#[path = "cli_check_postgres_supplement_static_pk.rs"]
mod cli_check_postgres_supplement_static_pk;
#[path = "cli_check_postgres_supplement_trigger_fn.rs"]
mod cli_check_postgres_supplement_trigger_fn;
#[path = "cli_check_selectors.rs"]
mod cli_check_selectors;
#[path = "cli_dynamodb_access_safety_snapshot.rs"]
mod cli_dynamodb_access_safety_snapshot;
#[path = "cli_dynamodb_budgets_snapshot.rs"]
mod cli_dynamodb_budgets_snapshot;
#[path = "cli_dynamodb_cursor_snapshot.rs"]
mod cli_dynamodb_cursor_snapshot;
#[path = "cli_dynamodb_local_clients.rs"]
mod cli_dynamodb_local_clients;
#[path = "cli_dynamodb_rust_static_clients.rs"]
mod cli_dynamodb_rust_static_clients;

#[path = "cli_go_workspace.rs"]
mod cli_go_workspace;
