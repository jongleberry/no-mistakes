use no_mistakes_postgres_sql::{
    may_name_generated_array, schema_state::is_catalog_builtin_type_name,
};

pub(in crate::catalog::supplement::columns) fn visible(
    path: Option<&[String]>,
    name: &str,
    schema: &str,
    witnessed: bool,
) -> Option<bool> {
    let Some(path) = path else {
        // The default can also include the role's schema.
        return (schema == "public").then_some(true);
    };
    if matches!(schema, "pg_catalog" | "pg_temp") {
        return path
            .first()
            .is_some_and(|first| first == schema)
            .then_some(true);
    }
    // A built-in always wins before a later application schema. When omitted,
    // pg_catalog implicitly precedes all application entries.
    let candidates = if witnessed || guaranteed_catalog_array(name) {
        let end = path
            .iter()
            .position(|entry| entry == "pg_catalog")
            .unwrap_or(0);
        &path[..end]
    } else {
        path
    };
    if candidates.first().is_some_and(|first| first == schema) {
        return Some(true);
    }
    (!candidates
        .iter()
        .any(|entry| entry == schema || entry == "$user"))
    .then_some(false)
}

pub(super) fn array_name(name: &str, element: &str, catalog: bool) -> bool {
    // Only application arrays can need collision suffixes for known built-ins.
    if catalog && is_catalog_builtin_type_name(element) {
        return name.strip_prefix('_') == Some(element) && is_catalog_builtin_type_name(name);
    }
    may_name_generated_array(name, element)
}

// Snapshots carry no server version. Restrict precedence to arrays present
// in PostgreSQL 12 pg_type.dat as well as the current replay inventory.
fn guaranteed_catalog_array(name: &str) -> bool {
    let Some(element) = name.strip_prefix('_') else {
        return false;
    };
    is_catalog_builtin_type_name(name)
        && !element.ends_with("multirange")
        && !matches!(
            element,
            "pg_snapshot"
                | "regcollation"
                | "xid8"
                | "pg_attribute"
                | "pg_class"
                | "pg_proc"
                | "pg_type"
        )
}
