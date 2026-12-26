use super::support::{fixtures, Database};

#[test]
fn catalog_distinguishes_unvalidated_not_null_constraints() {
    let Some(database) = Database::create("nullability") else {
        return;
    };
    if database
        .query("SHOW server_version_num")
        .trim()
        .parse::<u32>()
        .unwrap()
        < 180000
    {
        return;
    }
    database.load(&fixtures().join("nullability/schema.sql"));
    let catalog = database.catalog("public", None);
    let columns = &catalog["tables"]["accounts"]["columns"];
    assert_eq!(columns["id"]["nullable"], false);
    assert_eq!(columns["confirmed_id"]["nullable"], false);
    assert_eq!(columns["legacy_id"]["nullable"], true);
    assert_eq!(columns["optional_id"]["nullable"], true);
}
