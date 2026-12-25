use super::support::{fixtures, load_catalog, Database};

#[test]
fn timestamptz_index_expressions_are_identical_across_session_time_zones() {
    let Some(database) = Database::create("time_zone") else {
        return;
    };
    let fixture = fixtures().join("time-zone");
    database.load(&fixture.join("schema.sql"));
    let name = database.query("SELECT quote_ident(current_database())");
    let name = name.trim();
    let arguments = ["--current-database", "time_zone_demo"];

    database.query(&format!("ALTER DATABASE {name} SET TimeZone = 'UTC'"));
    assert_eq!(database.query("SHOW TimeZone").trim(), "UTC");
    let utc = String::from_utf8(database.catalog_bytes_with("time_zone_demo", &arguments)).unwrap();

    database.query(&format!(
        "ALTER DATABASE {name} SET TimeZone = 'America/Los_Angeles'"
    ));
    assert_eq!(
        database.query("SHOW TimeZone").trim(),
        "America/Los_Angeles"
    );
    let pacific =
        String::from_utf8(database.catalog_bytes_with("time_zone_demo", &arguments)).unwrap();

    assert_eq!(pacific, utc);
    assert_eq!(
        utc,
        std::fs::read_to_string(fixture.join("schema.json")).unwrap()
    );
    assert!(load_catalog(&fixture, "schema.json")
        .table("events")
        .is_some());
}
