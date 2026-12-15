use super::{alter_key, mutation_key, relation_part_key, relation_suffix_key, Relation};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeMap;

/// Return the resolved destination and whether the table changed schemas.
pub fn move_table<T: Relation>(
    tables: &mut BTreeMap<String, T>,
    scope: Option<&SqlCreationNamespace>,
    declared: Option<&str>,
    relation: &str,
    schema: &str,
    guarded: bool,
) -> Option<(String, bool)> {
    let bare = relation_suffix_key(relation);
    let destination = format!("{}.{bare}", relation_part_key(schema));
    // IF EXISTS supplies no evidence that an ambient name resolved to a
    // unique peer outside the default search path.
    let target = if guarded
        && relation == bare
        && matches!(scope, None | Some(SqlCreationNamespace::Ambient))
        && !tables.contains_key(bare)
        && !tables.contains_key(&format!("pg_temp.{bare}"))
    {
        std::borrow::Cow::Owned(format!("{}.{bare}", declared.unwrap_or("public")))
    } else {
        mutation_key(tables, scope, declared, relation)?
    };
    if tables.contains_key(&destination) {
        // Only bare lookup is read-only. A qualified alter_key can promote
        // an inferred table, which would mutate the catalog on collision.
        let source = if target == bare {
            alter_key(tables, bare, guarded)?
        } else {
            target.into_owned()
        };
        return (source == destination && !source.starts_with("pg_temp."))
            .then_some((destination, false));
    }
    let source = alter_key(tables, &target, guarded)?;
    if source.starts_with("pg_temp.") {
        return None;
    }
    let mut table = tables.remove(&source)?;
    let identity = table.identity_mut();
    identity.qualification = None;
    identity.visible_by_bare = schema == declared.unwrap_or("public");
    tables.insert(destination.clone(), table);
    Some((destination, true))
}
