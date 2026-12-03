use super::resolve;
use crate::schema_state::{SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay) fn validate(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    name: &str,
    only: bool,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        return;
    };
    let relation = state
        .relations
        .get_mut(&key)
        .expect("existing validation target");
    if let Some(foreign_key) = relation.foreign_keys.get_mut(name) {
        foreign_key.validated = true;
        if relation.kind == crate::schema_state::SchemaRelationKind::PartitionedTable {
            super::super::alter::partition::validate_foreign_key(state, &key, name);
        }
        return;
    }
    if let Some(check) = relation.check_constraints.get_mut(name) {
        check.validated = true;
        if !only && !check.no_inherit {
            for descendant in resolve::inheritance_order(state, &key).into_iter().skip(1) {
                if let Some(inherited) = state
                    .relations
                    .get_mut(&descendant)
                    .and_then(|relation| relation.check_constraints.get_mut(name))
                    .filter(|check| check.inheritance_count > 0)
                {
                    inherited.validated = true;
                }
            }
        }
    }
}
