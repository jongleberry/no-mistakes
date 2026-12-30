# Rust exception allowlist for #6851

Each row corresponds to one inline `#[expect]` or `#![expect]` under `crates/`.
The inline attributes enforce the scope and fail when the expectation goes
unfulfilled. Remove the row when the exception disappears. This list may only shrink.

## Monotonic clocks (disallowed_methods)

- `no-mistakes-invocation/src/invocation/child/stream/tests.rs` — Bound the wait for child stream shutdown independently of telemetry.
- `no-mistakes-invocation/src/invocation/cli_output/tests.rs` — Measure whether blocked CLI output respects its time limit.
- `no-mistakes-invocation/src/invocation/clock.rs` — Enforce deadlines even when instrumentation is disabled.
- `no-mistakes-invocation/src/invocation/deadline/output/tests.rs` — Measure output deadline enforcement against elapsed time.
- `no-mistakes-invocation/src/invocation/deadline/snapshot/offset.rs` — Anchor serialized deadline offsets to one process-wide monotonic epoch.
- `no-mistakes-invocation/src/invocation/deadline/tests.rs` — Construct expired deadlines and check actual timeout bounds.
- `no-mistakes-invocation/src/invocation/tests.rs` — Exercise invocation expiry independently of progress reporting.
- [Hung filesystem monitor test](../../crates/no-mistakes-invocation/tests/cli_invocation/fsmonitor.rs) — Bound the wait for a stalled filesystem monitor.
- `no-mistakes-invocation/tests/support/blocked_watchdog.rs` — Time blocked subprocesses outside their own watchdog.
- `no-mistakes-rule-kernel/src/diagnostics/context.rs` — Pass a lazy clock to optional measurements so disabled calls skip timing.
- `no-mistakes-rule-kernel/src/diagnostics/observer.rs` — Own the observer start time and elapsed measurement clock.
- `no-mistakes-rule-kernel/src/diagnostics/observer/source_read.rs` — Time source reads only for detailed diagnostics.
- `no-mistakes-rule-kernel/src/diagnostics/progress/output/tests.rs` — Check that a blocked writer cannot stall emission or cleanup.
- `no-mistakes-rule-kernel/src/diagnostics/progress/tests.rs` — Verify progress timing against monotonic elapsed time.
- `no-mistakes-rule-kernel/src/diagnostics/timeout/tests.rs` — Check timeout reporting against the real execution interval.
- `no-mistakes-cli/benches/check_timeout.rs` — Benchmark timeout enforcement independently of the measured invocation.
- `no-mistakes/src/codebase/postgres/query_annotation/evaluate/run/reachability/tests.rs` — Measure export reachability runs outside the analysis observer.
- `no-mistakes/src/codebase/postgres/query_annotation/progress.rs` — Pass a lazy start clock gated by detailed annotation diagnostics.
- `no-mistakes/src/codebase/postgres/query_annotation/project/profile_lifetimes_tests.rs` — Bound the wait for a completed profile to release its module.
- `no-mistakes/src/codebase/timing.rs` — Measure serial phases only after an observer starts the timer.
- `no-mistakes/src/codebase/timing/tests.rs` — Verify phase timing with a real monotonic reference.
- `no-mistakes/src/codebase/ts_source/file_inventory/tests/mod.rs` — Compare serial and parallel file inventory duration.
- `no-mistakes/src/diagnostics/resources_usage_tests.rs` — Supply real monotonic samples to the resource timing test.
- `no-mistakes/src/diagnostics/tests/progress_invocation.rs` — Bound the child readiness wait during progress signal tests.
- `no-mistakes-test-plan/src/impacted_checks/timing.rs` — Time requested progress, N-API timings or observer phases only.

## SQL traversal (disallowed_methods)

- `no-mistakes-postgres-sql/src/erased_visit.rs#walk_dyn` — Keep one shared traversal per node type across erased visitors.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#closure_walkers_match_sqlparser` — Use sqlparser as the independent reference for visitor parity.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#statement_and_mutable_closure_walkers_match_sqlparser` — Use sqlparser as the independent reference for visitor parity.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_expression_walker_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_mutable_expression_walker_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_relation_walker_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_mutable_relation_walker_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_statement_walker_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_mutable_statement_walker_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_fn_tests.rs#direct_walker_function_value_is_disallowed` — Prove Clippy rejects this direct walker even if the policy changes.
- `no-mistakes-postgres-sql/src/erased_visit_mut.rs#walk_mut_dyn` — Keep one shared traversal per node type across erased visitors.
- `no-mistakes-postgres-sql/src/erased_visit_tests.rs#every_hook_fires_in_sqlparser_order` — Use sqlparser as the independent reference for visitor parity.
- `no-mistakes-postgres-sql/src/erased_visit_tests.rs#an_early_break_stops_both_walks_at_the_same_hook` — Use sqlparser as the independent reference for visitor parity.
- `no-mistakes-postgres-sql/src/erased_visit_tests.rs#captured_breaks_carry_the_visitors_value` — Use sqlparser as the independent reference for visitor parity.
- `no-mistakes-postgres-sql/src/erased_visit_tests.rs#mutable_walks_match_and_apply_edits` — Use sqlparser as the independent reference for visitor parity.

## Native harnesses (dead_code, plus unused_imports for invocation)

- `no-mistakes-invocation/tests/macos_invocation.rs#invocation` — Compile shared invocation tests with their production imports and helpers, including those unused on this target.
- `no-mistakes-invocation/tests/macos_invocation.rs#platform` — Compile the production platform module while testing only the native adapters.
- `no-mistakes-invocation/tests/windows_invocation.rs#invocation` — Compile shared invocation tests with their production imports and helpers, including those unused on this target.
- `no-mistakes-invocation/tests/windows_invocation.rs#platform` — Compile the production platform module while testing only the native adapters.
