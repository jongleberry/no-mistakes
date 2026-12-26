#[test]
fn later_varchar_overload_round_trips_through_the_live_catalog() {
    use crate::check_json_snapshot::assert_saved_fixture_report;

    let Some(database) = Database::create("varchar_ordered_overloads") else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture/ordered-overloads",
    );
    database.load(&root.join("bootstrap.sql"));
    database.load(&root.join("migration.sql"));
    let catalog = database.catalog("public", None);
    assert_eq!(
        catalog["tables"]["sales"]["varcharComparisonOverloads"],
        serde_json::json!([{
            "owner": "public", "symbol": "=",
            "left": {"schema": "pg_catalog", "name": "varchar"},
            "right": {"schema": "pg_catalog", "name": "text"},
        }])
    );

    let result = assert_saved_fixture_report(
        "postgres_live_ordered_overloads",
        &[("live", root.clone(), root.join("live.yml"))],
        &[("TEST_CATALOG_CONNECTION", database.url())],
        &[
            "--connection-env",
            "TEST_CATALOG_CONNECTION",
            "--catalog-conflicts",
            "error",
        ],
    );
    assert!(
        result["live"]["report"].get("incomplete").is_none(),
        "{result}"
    );
}
