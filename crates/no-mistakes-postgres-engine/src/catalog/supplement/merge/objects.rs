pub(super) fn fill_relation_coverage(
    locations: &mut crate::catalog::locations::CatalogLocations,
    resolved: &std::collections::BTreeMap<
        (String, String),
        std::collections::BTreeSet<no_mistakes_postgres_sql::SchemaCoverageCategory>,
    >,
    schema: Option<&str>,
) {
    use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
    for ((owner, name), categories) in resolved {
        let key = crate::catalog::from_state::format_relation_key(owner, name, schema);
        if categories.contains(&Category::Columns) {
            locations.unknown_columns.remove(&key);
        }
        if categories.contains(&Category::Triggers) {
            locations.unknown_triggers.remove(&key);
        }
    }
}
