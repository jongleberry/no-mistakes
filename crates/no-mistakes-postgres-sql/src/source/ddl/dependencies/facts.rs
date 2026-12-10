use super::{expressions, Locations, PostgresSqlFunctionReference, PostgresSqlName};
use crate::schema_state::call_arguments::known_signature;
use sqlparser::ast::{ObjectName, Statement, TableFactor, TableObject};
use sqlparser::tokenizer::Span;
use std::collections::BTreeMap;

pub(in crate::source::ddl) enum Signatures<'a> {
    None,
    Routine(&'a BTreeMap<String, String>),
    View,
}

impl Signatures<'_> {
    pub(super) fn enabled(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub(super) fn expression(
        &self,
        function: &sqlparser::ast::Function,
        outside_query: bool,
    ) -> Option<Vec<String>> {
        match self {
            Self::None => None,
            Self::Routine(columns) if outside_query => known_signature(function, columns),
            _ => known_signature(function, &BTreeMap::new()),
        }
    }
}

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
    pub(crate) count_star: bool,
    pub(crate) argument_count: Option<usize>,
    pub(crate) unsupported_count_syntax: bool,
}

impl DdlFunctionReference {
    pub(super) fn new(
        name: &ObjectName,
        span: Span,
        locations: Option<&Locations<'_>>,
        argument_types: Option<Vec<String>>,
        argument_count: Option<usize>,
    ) -> Self {
        Self {
            reference: PostgresSqlFunctionReference {
                name: expressions::name(name),
                span: locations.and_then(|locations| locations.span(span)),
            },
            argument_types,
            count_star: false,
            argument_count,
            unsupported_count_syntax: false,
        }
    }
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
            .then_with(|| left.argument_count.cmp(&right.argument_count))
            .then_with(|| left.count_star.cmp(&right.count_star))
            .then_with(|| {
                left.unsupported_count_syntax
                    .cmp(&right.unsupported_count_syntax)
            })
    });
    functions.dedup();
}

#[cfg(test)]
mod tests;
