use crate::schema_state::{SchemaFunctionKey, SchemaProvenance, SchemaState};

pub(super) fn drop_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    introduced_at: Option<&SchemaProvenance>,
    at: &SchemaProvenance,
) {
    super::super::expression_dependents::drop_function(state, key, introduced_at, at);
}
