use crate::schema_state::SchemaRelation;

pub(super) fn clear_collisions(relation: &mut SchemaRelation) {
    let mut names = std::collections::BTreeSet::new();
    names.extend(
        relation
            .columns
            .iter()
            .filter(|column| column.local_not_null)
            .filter_map(|column| column.not_null_name.clone()),
    );
    for column in &mut relation.columns {
        if !column.local_not_null
            && column.not_null_name.as_deref().is_some_and(|name| {
                !names.insert(name.to_owned())
                    || relation.check_constraints.contains_key(name)
                    || relation.unique_constraints.contains_key(name)
                    || relation.foreign_keys.contains_key(name)
                    || relation
                        .primary_key
                        .as_ref()
                        .is_some_and(|key| key.name == name)
            })
        {
            // PostgreSQL chooses a new name for a conflicting inherited NOT NULL.
            column.not_null_name = None;
        }
    }
}
