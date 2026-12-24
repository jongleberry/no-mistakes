# Test Fixtures

Each subdirectory is a minimal project used by one or more tests. Add to this
file whenever you add a new fixture so orphans are immediately visible.

| Fixture | Owning test(s) |
|---------|----------------|
| `aliased/` | `src/dependencies/graph/tests.rs` — aliased import resolution |
| `codebase-intel/` | `tests/cli_codebase_acceptance.rs`; `src/dependencies/graph/tests.rs` — graph edge kinds and virtual nodes |
| `cross-boundary-monorepo/` | `tests/cli_codebase_acceptance.rs` — workspace, tsconfig, barrel, symbol, and baseUrl traversal |
| `dependents-basic/` | `tests/cli_codebase_acceptance.rs` — fixture-only `dependents` traversal, output, and relationship coverage |
| `workspace-conditional-exports/` | `src/workspaces/tests.rs::fixture_workspace_conditional_exports` |
| `filter/` | `src/dependencies/tests.rs` — `--filter` glob flag |
| `folder-suffix/` | `src/dependencies/tests.rs` — folder-suffix filter |
| `format-output/` | `src/dependencies/tests.rs` — `--format` output modes |
| `guardrails-config/` | `src/guardrails/config/tests.rs::parses_guardrails_config_fixture` |
| `import-forms/` | `tests/cli_codebase_acceptance.rs` — static, type-only, dynamic, require, and re-export edge kinds |
| `large-graph-monorepo/` | `tests/cli_codebase_acceptance.rs`; `crates/no-mistakes/benches/dependencies_large_repo.rs` — large synthetic `dependencies --relationship all` fixture |
| `migrations/` | `src/pg_schema/lint/tests.rs` — no-drop-view lint rule |
| `mixed-type-import/` | `src/dependencies/extract/tests.rs::fixture_mixed_type_import_file` |
| `lockfiles/` | `src/guardrails/rules/package_manager_lockfiles/tests.rs` |
| `max-file-size/` | `src/guardrails/rules/max_file_size/tests.rs` |
| `max-test-size/` | `src/guardrails/rules/max_test_size/tests.rs` |
| `mts-extensions-fs/` | `src/guardrails/rules/mts_extensions/tests.rs` |
| `glide-mq-required-backoff-jitter/` | `src/guardrails/rules/glide_mq_required_backoff_jitter/tests.rs` |
| `psql-test-location/` | `src/guardrails/rules/psql_test_files_location/tests.rs` |
| `repo-structure/` | `src/guardrails/rules/repo_structure/tests.rs` |
| `vitest-config/` | `src/guardrails/rules/single_vitest_config/tests.rs` |
| `web-middleware/` | `src/guardrails/rules/web_middleware_to_proxy/tests.rs` |
| `pg-schema-migrations/` | `src/pg_schema/lint/tests.rs`; `tests/cli_pg_schema.rs` |
| `queue-dashboard/` | `src/guardrails/rules/queue_dashboard_reachability/tests.rs`; `src/ts_queues/factory/tests.rs` |
| `queue-usage/` | `src/ts_queues/factory/tests.rs::fixture_queue_usage_extracts_queue_names` |
| `routes/` | `src/guardrails/rules/route_consistency/tests.rs`; `src/ts_routes/defs_frontend/tests.rs` |
| `routes-backend/` | `src/ts_routes/defs_backend/tests.rs::fixture_routes_backend_extracts_nested_router_pattern` |
| `simple/` | `src/dependencies/graph/tests.rs`; `tests/cli_dependencies.rs`; `tests/cli_guardrails.rs` |
| `symbols-output/` | `src/symbols/tests.rs` — fixture-backed symbols output and formatting coverage |
| `systems-worker-required-options/` | `src/guardrails/rules/systems_worker_required_options/tests.rs` |
| *(inline)* | `src/ts_http_calls/tests.rs` — HTTP client call extraction (inline source strings, no fixture dir) |
| *(inline)* | `src/ts_process_spawn/tests.rs` — process spawn extraction (tempdir per test, no fixture dir) |
| `symbol-export/` | `src/dependencies/tests.rs` — `dependents` with symbol filter |
| `test-correspondence/` | `src/guardrails/rules/test_correspondence/tests.rs` |
| `test-framework/` | `src/dependencies/graph/tests.rs`; `src/dependencies/tests.rs` — Vitest/Playwright globs |
| `test-no-unmocked-dynamic-imports/` | `src/codebase/rules/test_no_unmocked_dynamic_imports/tests.rs`; `tests/cli_extra.rs` |
| `test-no-unmocked-dynamic-imports-mock-cut/` | `src/codebase/rules/test_no_unmocked_dynamic_imports/tests.rs`; `tests/cli_extra.rs` |
| `dotnet-graph-gaps/` | `tests/cli_native_graph_gaps.rs`; `no-mistakes-napi` — `.slnx`, `global using`, `<Using>`, `<ImplicitUsings>`, `Directory.Build.*`, `PackageReference`, multi-namespace, raw strings, and `Microsoft.Testing.Platform` |
| `swift-graph-gaps/` | `tests/cli_native_graph_gaps.rs`; `no-mistakes-napi` — `Package@swift-*`, `.systemLibrary`, `.binaryTarget`, import modifiers, scoped/backtick imports, nested comments, raw/multiline strings, and `package macro` |
| `native-http-boundaries/` | `tests/cli_native_http_evidence.rs`; `no-mistakes-napi` `native_evidence` — ASP.NET dynamic `MapGroup` fallback, lambda skip, cross-file helper limit, and named-only verb argument boundary cases |
| `native-kafka-support/` | `cli_codebase_acceptance::queue_virtual::native_kafka_support_projects_csharp_and_swift_edges` (#8097). Compare Kafka topic edges for Rust, TypeScript, C#, and Swift SDK calls. |
| `rust-use-layout/` | Manual audit (#7936), no owning test yet. Compare compact and multiline re-exports with an unrelated module. |
| `unique-exports-commonjs/` | `tests/cli_rrb_snapshot_policy.rs` — CommonJS configs, migrations, handlers and index files are clean; names that another file reads and two modules define are reported (#8812) |
| `unique-exports-import-barrels/` | `tests/cli_rrb_snapshot_policy.rs` — `import` then `export` resolves to its origin, inside a project scope and with an exclude (#8736) |
