pub(super) fn snapshot_path(name: &str) -> &'static str {
    if name == "container_image_policy" {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../no-mistakes-rules-actions/tests/snapshots"
        )
    } else if [
        "package_json_",
        "structured_config_",
        "pnpm_overrides_ban",
        "pnpm_release_age_policy",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
    {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../no-mistakes-rules-quality/tests/snapshots"
        )
    } else if [
        "postgres_sql_shape_policy",
        "postgres_guarded_identifier_composition_",
        "postgres_aliased_identifier_guard_",
        "postgres_imported_identifier_guard_",
        "postgres_workspace_identifier_sources_",
        "postgres_generated_identifier",
        "postgres_bounded_",
        "postgres_sql_fragment_escape_",
        "postgres_lock_written_rows_",
        "postgres_lock_ordering",
        "postgres_lock_reason",
        "postgres_lock_inventory",
        "postgres_conflict_ordering",
        "postgres_required_predicates",
        "postgres_no_test_state_mutation",
        "postgres_sql_statement_policy",
        "postgres_generated_column_predicates",
        "postgres_no_generated_column_writes",
        "postgres_unproven_member_query_sites",
        "postgres_nullable_executors",
        "postgres_generated_replay_default_drop",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || matches!(
            name,
            "postgres_no_offset"
                | "postgres_no_transformed_uuid_predicates"
                | "postgres_no_unbounded_sql_identifier"
                | "postgres_guard_provenance"
                | "postgres_session_evidence"
                | "postgres_indexed_identifier"
                | "postgres_imported_tuple_identifier"
                | "postgres_open_identifier_compositions"
                | "postgres_open_conditional_fragments"
                | "postgres_shadowed_set_guard"
                | "postgres_low_typed_transports"
                | "postgres_low_recovery"
                | "postgres_low_await_using"
        )
        || (name.starts_with("postgres_identifier_")
            && !matches!(
                name,
                "postgres_identifier_length" | "postgres_identifier_holes"
            ))
    {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../no-mistakes-postgres-rules/tests/snapshots"
        )
    } else {
        "snapshots"
    }
}
