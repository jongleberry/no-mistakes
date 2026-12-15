use super::{DomainKey, SchemaState};
use crate::schema_state::type_identity::canonical_type_name;

// The original declaration can have moved outside the modeled namespace.
// Keep its expression, but let later drops treat the cast as unresolved.
pub(super) fn forget_reused_casts(state: &mut SchemaState, key: &DomainKey) {
    let scalar = canonical_type_name(key, "");
    let array = format!("{scalar}[]");
    for relation in state.relations.values_mut() {
        for column in &mut relation.columns {
            column
                .generated_domain_casts
                .retain(|_, bound| bound != &scalar && bound != &array);
        }
    }
}
