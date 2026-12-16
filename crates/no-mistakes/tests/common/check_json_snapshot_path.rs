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
            "postgres_no_offset" | "postgres_no_transformed_uuid_predicates"
        )
    {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../no-mistakes-postgres-rules/tests/snapshots"
        )
    } else {
        "snapshots"
    }
}
