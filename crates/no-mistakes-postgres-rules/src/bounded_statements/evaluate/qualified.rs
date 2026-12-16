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

/// A bare fallback alone cannot distinguish a local relation from an outer one.
pub(super) fn pins_key(
    item: &no_mistakes_postgres_engine::statements::SqlBoundItem,
    name: &str,
    column: &str,
    catalog: &SchemaCatalog,
) -> bool {
    item.pg_catalog_first
        && item.qualified_values.iter().any(|(qualified, key)| {
            key == column
                && catalog.bounded_relation(qualified).is_some()
                && catalog.same_relation(qualified, name)
                && catalog
                    .builtin_relation(&format!("pg_catalog.{name}"))
                    .is_none()
        })
}
