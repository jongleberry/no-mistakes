use super::{PostgresSqlFunctionReference, PostgresSqlName};
use sqlparser::ast::{ObjectName, Statement, TableFactor, TableObject};

pub(super) fn mutation_target(statement: &Statement) -> Option<&ObjectName> {
    match statement {
        Statement::Insert(insert) => match &insert.table {
            TableObject::TableName(name) => Some(name),
            _ => None,
        },
        Statement::Update(update) => match &update.table.relation {
            TableFactor::Table { name, .. } => Some(name),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn relation_name_key(fact: &PostgresSqlName) -> Vec<String> {
    fact.parts
        .iter()
        .map(|part| part.identity.clone())
        .collect()
}

pub(crate) struct DdlDependencies {
    pub(crate) relations: Vec<PostgresSqlName>,
    pub(crate) complete: bool,
    pub(crate) functions: Vec<DdlFunctionReference>,
}

#[derive(PartialEq, Eq)]
pub(crate) struct DdlFunctionReference {
    pub(crate) reference: PostgresSqlFunctionReference,
    pub(crate) argument_types: Option<Vec<String>>,
}

pub(super) fn sort_calls(functions: &mut Vec<DdlFunctionReference>) {
    functions.sort_by(|left, right| {
        fn names(call: &DdlFunctionReference) -> impl Iterator<Item = &str> {
            call.reference
                .name
                .parts
                .iter()
                .map(|part| part.identity.as_str())
        }
        let offset = |call: &DdlFunctionReference| {
            call.reference.span.as_ref().map(|span| span.start.offset)
        };
        names(left)
            .cmp(names(right))
            .then_with(|| offset(left).cmp(&offset(right)))
            .then_with(|| left.argument_types.cmp(&right.argument_types))
    });
    functions.dedup();
}

#[cfg(test)]
mod tests;
