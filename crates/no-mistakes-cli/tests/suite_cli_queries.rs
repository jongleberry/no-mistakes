// no-mistakes-disable-file test-correspondence: CLI integration test harness exercises the compiled no-mistakes binary
//! CLI query and test-planning integration tests.

// Share stateless fixture helpers across the modules in this harness.
#[path = "common/mod.rs"]
mod common;
#[expect(
    dead_code,
    reason = "only `materialize_tracked` and `git` are used here"
)]
#[path = "common/git_tracked_rule.rs"]
mod git_tracked_rule;
#[path = "common/gitignore_fixture.rs"]
mod gitignore_fixture;
#[path = "common/saved_fixture.rs"]
mod saved_fixture;

#[path = "cli.rs"]
mod cli;
#[path = "cli_auto_import_declarations.rs"]
mod cli_auto_import_declarations;
#[path = "cli_bracket_project_roots.rs"]
mod cli_bracket_project_roots;
#[path = "cli_changes_diff.rs"]
mod cli_changes_diff;
#[path = "cli_ci.rs"]
mod cli_ci;
#[path = "cli_codebase_acceptance.rs"]
mod cli_codebase_acceptance;
#[path = "cli_compact_json.rs"]
mod cli_compact_json;
#[path = "cli_computed_created_require.rs"]
mod cli_computed_created_require;
#[path = "cli_computed_import.rs"]
mod cli_computed_import;
#[path = "cli_config_resolve.rs"]
mod cli_config_resolve;
#[path = "cli_dart_visibility.rs"]
mod cli_dart_visibility;
#[path = "cli_deep_chains.rs"]
mod cli_deep_chains;
#[path = "cli_deleted_import_priority.rs"]
mod cli_deleted_import_priority;
#[path = "cli_diagnostic_resources.rs"]
mod cli_diagnostic_resources;
#[path = "cli_diagnostics.rs"]
mod cli_diagnostics;
#[path = "cli_dot_slash_globs.rs"]
mod cli_dot_slash_globs;
#[path = "cli_emitted_test_sources.rs"]
mod cli_emitted_test_sources;
#[path = "cli_emitted_test_sources_forced_skipped.rs"]
mod cli_emitted_test_sources_forced_skipped;
#[path = "cli_exported_value_receivers.rs"]
mod cli_exported_value_receivers;
#[path = "cli_extra.rs"]
mod cli_extra;
#[path = "cli_extra2.rs"]
mod cli_extra2;
#[path = "cli_flow.rs"]
mod cli_flow;
#[path = "cli_format.rs"]
mod cli_format;
#[path = "cli_format2.rs"]
mod cli_format2;
#[path = "cli_full_suite_projects_without_top_level.rs"]
mod cli_full_suite_projects_without_top_level;
#[path = "cli_graph_config.rs"]
mod cli_graph_config;
#[path = "cli_import_usages.rs"]
mod cli_import_usages;
#[path = "cli_imported_skipped_files.rs"]
mod cli_imported_skipped_files;
#[path = "cli_incomplete_edits.rs"]
mod cli_incomplete_edits;
#[path = "cli_infra_swift.rs"]
mod cli_infra_swift;
#[path = "cli_integration_route_coverage.rs"]
mod cli_integration_route_coverage;
#[path = "../../no-mistakes-invocation/tests/cli_invocation.rs"]
mod cli_invocation;
#[path = "cli_invocation_lock.rs"]
mod cli_invocation_lock;
#[path = "cli_js_jsx_graph.rs"]
mod cli_js_jsx_graph;
#[path = "cli_js_jsx_reports.rs"]
mod cli_js_jsx_reports;
#[path = "cli_json_empty.rs"]
mod cli_json_empty;
#[path = "cli_json_empty_commands.rs"]
mod cli_json_empty_commands;
#[path = "cli_lockfile.rs"]
mod cli_lockfile;
#[path = "cli_lockfile2.rs"]
mod cli_lockfile2;
#[path = "cli_markdown_reachability_depth_three.rs"]
mod cli_markdown_reachability_depth_three;
#[path = "cli_missing_paths.rs"]
mod cli_missing_paths;
#[path = "cli_missing_paths_queues_server.rs"]
mod cli_missing_paths_queues_server;
#[path = "cli_native_graph_gaps.rs"]
mod cli_native_graph_gaps;
#[path = "cli_native_http_evidence.rs"]
mod cli_native_http_evidence;
#[path = "cli_node_workspace_exports.rs"]
mod cli_node_workspace_exports;
#[path = "cli_path_spellings.rs"]
mod cli_path_spellings;
#[path = "cli_postgres_parse_sql.rs"]
mod cli_postgres_parse_sql;
#[path = "cli_proxy.rs"]
mod cli_proxy;
#[path = "cli_queries.rs"]
mod cli_queries;
#[path = "cli_queue_queries.rs"]
mod cli_queue_queries;
#[path = "cli_react_alias_imports.rs"]
mod cli_react_alias_imports;
#[path = "cli_react_same_file.rs"]
mod cli_react_same_file;
#[path = "cli_react_usages.rs"]
mod cli_react_usages;
#[path = "cli_relative_directory_main.rs"]
mod cli_relative_directory_main;
#[path = "cli_rule_scope_test_files.rs"]
mod cli_rule_scope_test_files;
#[path = "cli_rust_name_resolution.rs"]
mod cli_rust_name_resolution;
#[path = "cli_rust_symbol_recall.rs"]
mod cli_rust_symbol_recall;
#[path = "cli_vitest_workers_inputs.rs"]
mod cli_vitest_workers_inputs;
#[path = "cli_vue_symbols.rs"]
mod cli_vue_symbols;

#[path = "cli_rust_workspace_aliases.rs"]
mod cli_rust_workspace_aliases;
#[path = "cli_server.rs"]
mod cli_server;
#[path = "cli_server_bun.rs"]
mod cli_server_bun;
#[path = "cli_server_lang.rs"]
mod cli_server_lang;
#[path = "cli_server_owners.rs"]
mod cli_server_owners;
#[path = "cli_skill.rs"]
mod cli_skill;
#[path = "cli_sql_relations.rs"]
mod cli_sql_relations;
#[path = "cli_static_call_properties.rs"]
mod cli_static_call_properties;
#[path = "cli_string_literals.rs"]
mod cli_string_literals;
#[path = "cli_symbol_importers.rs"]
mod cli_symbol_importers;
#[path = "cli_ts_resolution_followups.rs"]
mod cli_ts_resolution_followups;
#[path = "cli_ts_resolution_symbols.rs"]
mod cli_ts_resolution_symbols;
#[path = "cli_tsconfig_extends.rs"]
mod cli_tsconfig_extends;
#[path = "cli_typescript_paths_precedence.rs"]
mod cli_typescript_paths_precedence;
#[path = "cli_unbuilt_workspace_exports.rs"]
mod cli_unbuilt_workspace_exports;
#[path = "cli_unique_exports.rs"]
mod cli_unique_exports;

#[path = "cli_fetches.rs"]
mod cli_fetches;
#[path = "cli_fetches2.rs"]
mod cli_fetches2;
#[path = "cli_gitignore_tsconfig.rs"]
mod cli_gitignore_tsconfig;
#[path = "cli_readable_output.rs"]
mod cli_readable_output;
#[path = "cli_test_plan_export_name_client_barrel.rs"]
mod cli_test_plan_export_name_client_barrel;
#[path = "cli_test_plan_export_name_fetch_names.rs"]
mod cli_test_plan_export_name_fetch_names;
#[path = "cli_test_plan_export_name_folder_barrel.rs"]
mod cli_test_plan_export_name_folder_barrel;
#[path = "cli_test_plan_export_name_forms.rs"]
mod cli_test_plan_export_name_forms;
#[path = "cli_test_plan_export_name_kept.rs"]
mod cli_test_plan_export_name_kept;
#[path = "cli_test_plan_export_name_load_call.rs"]
mod cli_test_plan_export_name_load_call;
#[path = "cli_test_plan_export_name_load_effect.rs"]
mod cli_test_plan_export_name_load_effect;
#[path = "cli_test_plan_export_name_member_call.rs"]
mod cli_test_plan_export_name_member_call;
#[path = "cli_test_plan_export_name_relay_warnings.rs"]
mod cli_test_plan_export_name_relay_warnings;
#[path = "cli_test_plan_playwright_barrel_edge_cases.rs"]
mod cli_test_plan_playwright_barrel_edge_cases;
#[path = "cli_test_plan_playwright_http_export_precision.rs"]
mod cli_test_plan_playwright_http_export_precision;
#[path = "cli_test_plan_playwright_http_wrappers.rs"]
mod cli_test_plan_playwright_http_wrappers;
#[path = "cli_test_plan_playwright_page_objects.rs"]
mod cli_test_plan_playwright_page_objects;
#[path = "cli_test_plan_playwright_route_scope.rs"]
mod cli_test_plan_playwright_route_scope;
#[path = "cli_test_plan_unread_backend.rs"]
mod cli_test_plan_unread_backend;
#[path = "cli_workspace_tsconfig.rs"]
mod cli_workspace_tsconfig;
#[path = "cli_workspace_tsconfig_config_use.rs"]
mod cli_workspace_tsconfig_config_use;
#[path = "cli_workspace_tsconfig_covering.rs"]
mod cli_workspace_tsconfig_covering;
#[path = "cli_workspace_tsconfig_nested.rs"]
mod cli_workspace_tsconfig_nested;
#[path = "cli_workspace_tsconfig_uncovered.rs"]
mod cli_workspace_tsconfig_uncovered;
#[path = "cli_wrapped_folder_flag.rs"]
mod cli_wrapped_folder_flag;
#[path = "fetch_method_routes.rs"]
mod fetch_method_routes;

include!("cli_queries_test_plans.rs");

#[cfg(target_os = "linux")]
#[path = "cli_lock_fallback.rs"]
mod cli_lock_fallback;

#[path = "cli_borrowed_rust_files.rs"]
mod cli_borrowed_rust_files;
#[path = "cli_borrowed_rust_unread.rs"]
mod cli_borrowed_rust_unread;
#[path = "cli_go_build_diff.rs"]
mod cli_go_build_diff;
#[path = "cli_go_command_folders.rs"]
mod cli_go_command_folders;
#[path = "cli_go_context.rs"]
mod cli_go_context;
#[path = "cli_go_nested_module_deps.rs"]
mod cli_go_nested_module_deps;
#[path = "cli_go_program_plans.rs"]
mod cli_go_program_plans;
#[path = "cli_native_program_plans.rs"]
mod cli_native_program_plans;
#[path = "cli_native_runtime_reads.rs"]
mod cli_native_runtime_reads;
#[path = "cli_rust_name_proof.rs"]
mod cli_rust_name_proof;
#[path = "cli_test_plan_cargo_bench_unparsed.rs"]
mod cli_test_plan_cargo_bench_unparsed;
#[path = "cli_test_plan_cargo_benches.rs"]
mod cli_test_plan_cargo_benches;
#[path = "cli_test_plan_cargo_deleted.rs"]
mod cli_test_plan_cargo_deleted;
#[path = "cli_unrelated_names.rs"]
mod cli_unrelated_names;

#[test]
fn repeated_and_reordered_query_roots_produce_identical_reports() {
    let root = common::fixture("deterministic-roots");
    for command in ["dependents", "symbols"] {
        let query = |files: &[&str]| {
            let mut args = vec![
                command,
                "--root",
                root.to_str().unwrap(),
                "--format",
                "json",
            ];
            args.extend_from_slice(files);
            let output = common::run(&args);
            assert!(output.status.success(), "{output:?}");
            output
        };
        let once = query(&["a.mjs", "b.mjs"]);
        let repeated = query(&["b.mjs", "a.mjs", "b.mjs"]);
        assert_eq!(
            common::stdout(&once),
            common::stdout(&repeated),
            "{command}"
        );
        assert_eq!(once.stderr, repeated.stderr, "{command}");
    }
}

#[test]
fn structured_dependents_keep_selectors_with_their_files() {
    use no_mistakes::codebase::dependencies::{run_json, Direction, TraverseArgs};

    let args = TraverseArgs {
        root: Some(common::fixture("deterministic-roots")),
        files: vec!["b.mjs".into(), "a.mjs".into(), "b.mjs".into()],
        file_symbols: vec![Some("b".into()), Some("a".into()), Some("b".into())],
        file_entrypoints_are_structured: vec![true; 3],
        ..TraverseArgs::default()
    };
    let json = run_json(args, Direction::Dependents).unwrap();
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["roots"], serde_json::json!(["a.mjs#a", "b.mjs#b"]));
}

// Regressions across graph queries and import resolution.
#[path = "cli_review_8908.rs"]
mod cli_review_8908;
