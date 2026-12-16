use no_mistakes_postgres_engine::statements::{SqlBoundItem, SqlQualifiedRead};
use no_mistakes_postgres_engine::SchemaCatalog;

/// Whether a qualified read refers to a relation in its local scopes.
///
/// A matching unaliased table proves locality only when both names resolve to the same catalog
/// relation. Unknown relation kinds and catalog entries remain conservative because they may
/// shadow the outer relation.
pub(super) fn reads_outer(reads: &[SqlQualifiedRead], catalog: &SchemaCatalog) -> bool {
    reads.iter().any(|read| {
        if catalog.bounded_relation(&read.qualifier).is_none() {
            return true;
        }
        for scope in &read.scopes {
            if scope.unknown {
                return true;
            }
            let mut resolved_scope = false;
            for name in &scope.tables {
                if catalog.bounded_relation(name).is_none() {
                    return true;
                }
                if catalog.same_relation(&read.qualifier, name) {
                    resolved_scope = true;
                    break;
                }
            }
            if resolved_scope {
                return false;
            }
        }
        true
    })
}

/// Operator order matters even when the table is named explicitly.
pub(super) fn pins_key(
    item: &SqlBoundItem,
    name: &str,
    column: &str,
    catalog: &SchemaCatalog,
    sole_owner: bool,
) -> bool {
    if !item.pg_catalog_first || item.possible_temporary.is_some() {
        return false;
    }
    if !item.qualified_values.iter().any(|(relation, key)| {
        key == column
            && relation.as_ref().map_or(sole_owner, |qualified| {
                catalog.same_relation(qualified, name)
            })
    }) {
        return false;
    }
    relation_matches(item, name, catalog)
        && catalog.bounded_relation(name).is_some_and(|table| {
            table.columns.iter().any(|c| {
                c.name == column && matches!(c.data_type.as_str(), "integer" | "int4" | "int")
            })
        })
}

fn relation_matches(item: &SqlBoundItem, name: &str, catalog: &SchemaCatalog) -> bool {
    // A qualified member bypasses search_path. The bounded relation lookup
    // still needs an exact entry or a catalog that declares this schema.
    if let [schema, _] = no_mistakes_postgres_sql::decoded_parts(name).as_slice() {
        return schema != "pg_temp"
            && (catalog.declared_schema() == Some(schema) || catalog.has_exact_relation(name));
    }
    // A bare member needs inventory to exclude an earlier system namesake.
    let Some(schema) = item.key_schema.as_ref() else {
        return false;
    };
    if catalog.declared_schema() != Some(schema) || schema == "pg_temp" {
        return false;
    }
    let path = ["pg_catalog".to_owned(), schema.clone()];
    matches!(catalog.resolve_before_temp(&path, name),
        no_mistakes_postgres_sql::SearchPathResolution::Physical(owner) if owner == *schema)
}
