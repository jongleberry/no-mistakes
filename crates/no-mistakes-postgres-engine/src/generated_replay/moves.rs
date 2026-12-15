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
    let destination = move_destination(relation, schema);
    let target = move_target(scope, declared, relation, guarded, |key| {
        tables.contains_key(key)
    });
    // A bare CREATE on the same ordered path can be known even when no
    // qualified key exists yet. Preserve that proof through the move.
    let target = match target {
        Some(key) if key != bare => key,
        _ => mutation_key(tables, scope, declared, relation)?,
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

pub fn move_destination(relation: &str, schema: &str) -> String {
    format!(
        "{}.{}",
        relation_part_key(schema),
        relation_suffix_key(relation)
    )
}

// Ordered lookup includes the destination. If it wins, SET SCHEMA is a no-op.
pub fn move_target<'a>(
    scope: Option<&SqlCreationNamespace>,
    declared: Option<&str>,
    relation: &'a str,
    guarded: bool,
    exists: impl Fn(&str) -> bool,
) -> Option<std::borrow::Cow<'a, str>> {
    if guarded
        && relation == relation_suffix_key(relation)
        && matches!(scope, None | Some(SqlCreationNamespace::Ambient))
        && !exists(relation)
        && !exists(&format!("pg_temp.{relation}"))
    {
        return Some(std::borrow::Cow::Owned(format!(
            "{}.{relation}",
            declared.unwrap_or("public")
        )));
    }
    SqlCreationNamespace::mutation_key(scope, relation, declared, exists)
}
