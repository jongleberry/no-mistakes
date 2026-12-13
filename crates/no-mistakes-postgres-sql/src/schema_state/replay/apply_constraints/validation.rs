use super::resolve;
use crate::schema_state::{SchemaRelation, SchemaState, SqlQualifiedName};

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
    let Some(check) = relation.check_constraints.get(name) else {
        return;
    };
    // Validation runs after this ALTER has bound its CHECKs. A routine
    // can install a shadowing type before the next statement binds.
    let recurse = !only && !check.no_inherit;
    let mut may_create_type = validate_check(relation, name, false);
    if recurse {
        for descendant in resolve::inheritance_order(state, &key).into_iter().skip(1) {
            if let Some(child) = state.relations.get_mut(&descendant) {
                may_create_type |= validate_check(child, name, true);
            }
        }
    }
    if may_create_type {
        state.fresh_type_schemas.clear();
    }
}

fn validate_check(relation: &mut SchemaRelation, name: &str, inherited: bool) -> bool {
    let Some(check) = relation.check_constraints.get_mut(name) else {
        return false;
    };
    if inherited && check.inheritance_count == 0 {
        return false;
    }
    let columns = if check.catalog_first && relation.coverage.columns.is_proven() {
        relation.columns.as_slice()
    } else {
        &[]
    };
    !std::mem::replace(&mut check.validated, true)
        && check
            .expression
            .as_deref()
            .is_none_or(|expr| super::super::type_inventory::check_calls_routine(expr, columns))
}
