use crate::sql_cross_file::prepared::Facts;
use crate::sql_cross_file::prepared::Graph;
use crate::sql_cross_file::Bindings;
use no_mistakes_ts_facts::extract::ValueExpression;
use std::path::Path;

pub fn projection(
    graph: &dyn Graph,
    facts: &dyn Facts,
    bindings: &Bindings<'_>,
    file: &Path,
    value: &ValueExpression,
    members: &[String],
) -> bool {
    let (value, field) = match (value, members) {
        (ValueExpression::Member(base, field), []) => (base.as_ref(), field.as_str()),
        (ValueExpression::Call(_, _), [field]) => (value, field.as_str()),
        _ => return false,
    };
    let value = match value {
        ValueExpression::Named {
            name,
            scope: Some(scope),
            offset,
            ..
        } => {
            let Some(binding) = bindings
                .value(file, *scope, name, *offset)
                .filter(|binding| binding.immutable)
            else {
                return false;
            };
            &binding.value
        }
        value => value,
    };
    let ValueExpression::Call(offset, _) = value else {
        return false;
    };
    let Some((owner_file, owner)) = graph.unique_call(file, *offset) else {
        return false;
    };
    if owner_file != file {
        return false;
    }
    let Some(ts) = facts.get_ts_facts(file) else {
        return false;
    };
    if ts.parse_error.is_some()
        || ts.operational_error.is_some()
        || ts.value_flow.incomplete_reason.is_some()
    {
        return false;
    }
    ts.value_flow.metadata_row_helpers.iter().any(|helper| {
        helper.owner == *owner
            && helper.fields.iter().any(|key| key == field)
            && !ts.value_flow.registry_mutations.iter().any(|mutation| {
                mutation.name == helper.source.0 && mutation.scope == helper.source.1
            })
    })
}

#[cfg(test)]
#[path = "metadata_rows_tests.rs"]
mod tests;
