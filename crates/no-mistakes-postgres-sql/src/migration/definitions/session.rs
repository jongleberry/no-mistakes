use super::{identifier_parts, Event};
use sqlparser::ast::{ContextModifier, Expr, ObjectName, Reset, Set, Statement};

pub(super) fn record(statement: &Statement) -> Option<Event> {
    match statement {
        Statement::Set(Set::SingleAssignment {
            variable,
            scope,
            values,
            ..
        }) if is_search_path(variable) => {
            let default = matches!(values.as_slice(), [Expr::Identifier(ident)]
                    if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("default"));
            Some(Event::SearchPath {
                default,
                assignment: true,
                local: *scope == Some(ContextModifier::Local),
            })
        }
        Statement::Reset(reset)
            if matches!(&reset.reset, Reset::ALL)
                || matches!(&reset.reset, Reset::ConfigurationParameter(name) if is_search_path(name)) =>
        {
            Some(Event::SearchPath {
                default: true,
                assignment: false,
                local: false,
            })
        }
        Statement::StartTransaction { .. } => Some(Event::TransactionStart),
        Statement::Commit { chain, .. }
        | Statement::Rollback {
            chain,
            savepoint: None,
        } => Some(Event::TransactionEnd {
            chain: *chain,
            rolled_back: matches!(statement, Statement::Rollback { .. }),
        }),
        _ => None,
    }
}

fn is_search_path(name: &ObjectName) -> bool {
    identifier_parts(name).is_some_and(|[name]| name.eq_ignore_ascii_case("search_path"))
}
