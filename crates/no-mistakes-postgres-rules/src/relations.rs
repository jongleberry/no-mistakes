use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::decoded_parts;

/// Whether `name` is an application table that nothing in `catalog` describes.
/// System and temporary relations are never declared by a migration.
pub(crate) fn unknown_user_table(catalog: &SchemaCatalog, name: &str) -> bool {
    let parts = decoded_parts(name);
    let system = match parts.as_slice() {
        [.., schema, _] => schema.starts_with("pg_") || schema == "information_schema",
        [relation] => relation.starts_with("pg_"),
        [] => true,
    };
    !system
        && catalog.relation(name).is_none()
        && catalog.view_relation(name).is_none()
        && catalog.builtin_relation(name).is_none()
}

/// Whether a configured relation name and a queried one mean the same table when no
/// catalog describes it: a missing schema stands for `default_schema`.
pub fn names_relation(configured: &str, queried: &str, default_schema: &str) -> bool {
    let qualified = |name: &str| {
        let mut parts = decoded_parts(name);
        if parts.len() == 1 {
            parts.insert(0, default_schema.to_string());
        }
        parts
    };
    qualified(configured) == qualified(queried)
}
