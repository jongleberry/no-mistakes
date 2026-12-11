use super::{reference_to, Reference, RelationKey};
use crate::schema_state::pg_type::format_type_reference;
use crate::schema_state::replay::auxiliary::domains::RoleDomain;
use crate::schema_state::replay::auxiliary::named::types::matches_type_or_array;
use crate::schema_state::replay::auxiliary::type_references::{
    cast_data_type, cast_type, relation_type,
};
use sqlparser::ast::Expr;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn reference(
    expression: &Expr,
    cast_types: &BTreeMap<String, String>,
    enumeration: Option<&RelationKey>,
    domains: &BTreeSet<RelationKey>,
    possible: &BTreeSet<RelationKey>,
    role_domain: Option<&RoleDomain>,
) -> Option<Reference> {
    if !cast_types.is_empty() {
        let data_type = cast_data_type(expression)?;
        if let Some(bound) = cast_types.get(&format_type_reference(data_type)) {
            let bound = relation_type(bound.trim_end_matches("[]"))?;
            let identity = (bound.schema?, bound.name);
            return domains
                .contains(&identity)
                .then_some(Reference::Bound)
                .or_else(|| {
                    possible
                        .contains(&identity)
                        .then_some(Reference::Unresolved)
                });
        }
    }
    let cast = cast_type(expression)?;
    if let Some(reference) = enumeration.and_then(|(schema, name)| {
        reference_to(&cast.name, cast.schema.as_deref(), name, schema, false)
    }) {
        return Some(reference);
    }
    let generated_allowed = role_domain
        .zip(cast.schema.as_deref())
        .is_none_or(|(domain, schema)| !domain.excludes(schema, &cast.name));
    let named_match = domains
        .iter()
        .chain(possible)
        .any(|key| (cast.name == key.1 || generated_allowed) && matches_type_or_array(&cast, key));
    (named_match
        || role_domain.is_some_and(|domain| domain.matches(cast.schema.as_deref(), &cast.name)))
    .then_some(Reference::Unresolved)
}
