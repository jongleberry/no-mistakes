use no_mistakes_postgres_engine::statements::SqlQualifiedRead;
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

/// The complete namespace inventory must rule out an earlier system namesake.
/// Operator order alone only breaks ties between identical signatures.
pub(super) fn pins_key(
    item: &no_mistakes_postgres_engine::statements::SqlBoundItem,
    name: &str,
    column: &str,
    catalog: &SchemaCatalog,
    sole_owner: bool,
) -> bool {
    let Some(schema) = item.key_schema.as_ref() else {
        return false;
    };
    if catalog.declared_schema() != Some(schema) || schema == "pg_temp" {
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
    let path = ["pg_catalog".to_owned(), schema.clone()];
    matches!(catalog.resolve_before_temp(&path, name),
        no_mistakes_postgres_sql::SearchPathResolution::Physical(owner) if owner == *schema)
        && catalog.bounded_relation(name).is_some_and(|table| {
            table.columns.iter().any(|c| {
                c.name == column && matches!(c.data_type.as_str(), "integer" | "int4" | "int")
            })
        })
}
