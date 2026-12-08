use super::{identifier_parts, Event};
use crate::idents::ident_key;
use sqlparser::ast::{ContextModifier, DiscardObject, Expr, ObjectName, Reset, Set, Statement};

pub(super) fn record(statement: &Statement, out: &mut Vec<Event>) -> bool {
    let event = match statement {
        Statement::Set(Set::SingleAssignment {
            variable,
            scope,
            values,
            ..
        }) if is_search_path(variable) => {
            let default = matches!(values.as_slice(), [Expr::Identifier(ident)]
                    if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("default"));
            Event::SearchPath {
                default,
                assignment: true,
                local: *scope == Some(ContextModifier::Local),
            }
        }
        Statement::Reset(reset)
            if matches!(&reset.reset, Reset::ALL)
                || matches!(&reset.reset, Reset::ConfigurationParameter(name) if is_search_path(name)) =>
        {
            reset_search_path()
        }
        Statement::Discard { object_type } => match object_type {
            DiscardObject::ALL => {
                out.push(reset_search_path());
                Event::DiscardTemporary { all: true }
            }
            DiscardObject::TEMP => Event::DiscardTemporary { all: false },
            _ => return false,
        },
        Statement::StartTransaction { .. } => Event::TransactionStart,
        Statement::Commit { chain, .. }
        | Statement::Rollback {
            chain,
            savepoint: None,
        } => Event::TransactionEnd {
            chain: *chain,
            rolled_back: matches!(statement, Statement::Rollback { .. }),
        },
        Statement::Rollback {
            savepoint: Some(name),
            ..
        } => Event::RollbackToSavepoint(ident_key(name)),
        Statement::Savepoint { name } => Event::Savepoint(ident_key(name)),
        Statement::ReleaseSavepoint { name } => Event::ReleaseSavepoint(ident_key(name)),
        _ => return false,
    };
    out.push(event);
    true
}

fn reset_search_path() -> Event {
    Event::SearchPath {
        default: true,
        assignment: false,
        local: false,
    }
}

fn is_search_path(name: &ObjectName) -> bool {
    identifier_parts(name).is_some_and(|[name]| name.eq_ignore_ascii_case("search_path"))
}
