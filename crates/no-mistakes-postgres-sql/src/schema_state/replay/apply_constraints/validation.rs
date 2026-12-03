use crate::schema_state::{SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay) fn validate(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    name: &str,
) {
    if let Some(relation) = super::resolve::existing_mut(state, table) {
        if let Some(foreign_key) = relation.foreign_keys.get_mut(name) {
            foreign_key.validated = true;
        }
        if let Some(check) = relation.check_constraints.get_mut(name) {
            check.validated = true;
        }
    }
}
