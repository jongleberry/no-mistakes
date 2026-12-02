use super::{
    set_config::{possible_default_isolation, statement_default_isolation},
    settings::{resets_default, setting},
    SqlIsolation,
};
use crate::idents::ident_key;
use sqlparser::ast::{DiscardObject, Expr, Ident, ObjectName, Statement};
use sqlparser::tokenizer::TokenWithSpan;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct PreparedStatements {
    may_change_default: BTreeMap<String, bool>,
}

impl PreparedStatements {
    pub(super) fn record(&mut self, statement: &Statement, tokens: &[TokenWithSpan]) -> bool {
        match statement {
            Statement::Prepare {
                name, statement, ..
            } => {
                let may_change = changes_isolation(statement, tokens);
                self.may_change_default
                    .entry(prepared_key(name))
                    .and_modify(|existing| *existing |= may_change)
                    .or_insert(may_change);
                true
            }
            Statement::Deallocate { name, .. } => {
                if name.quote_style.is_none() && name.value.eq_ignore_ascii_case("all") {
                    self.may_change_default.clear();
                } else {
                    self.may_change_default.remove(&prepared_key(name));
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn clear(&mut self) {
        self.may_change_default.clear();
    }

    pub(super) fn execute_isolation(
        &self,
        name: Option<&ObjectName>,
        immediate: bool,
        parameters: &[Expr],
    ) -> Option<SqlIsolation> {
        if self.execute_may_change(name, immediate) {
            Some(SqlIsolation::Unknown)
        } else {
            parameters.iter().find_map(possible_default_isolation)
        }
    }

    fn execute_may_change(&self, name: Option<&ObjectName>, immediate: bool) -> bool {
        let key = (!immediate)
            .then_some(name)
            .flatten()
            .and_then(|name| name.0.first().filter(|_| name.0.len() == 1))
            .and_then(|part| part.as_ident())
            .map(prepared_key);
        key.as_deref()
            .and_then(|key| self.may_change_default.get(key))
            .copied()
            .unwrap_or(true)
    }
}

pub(super) fn changes_isolation(statement: &Statement, tokens: &[TokenWithSpan]) -> bool {
    match statement {
        Statement::StartTransaction { .. }
        | Statement::Commit { .. }
        | Statement::Rollback { .. }
        | Statement::Discard {
            object_type: DiscardObject::ALL,
        } => true,
        Statement::Set(set) => setting(set).is_some(),
        Statement::Reset(reset) => resets_default(&reset.reset),
        _ => {
            statement_default_isolation(statement, &PreparedStatements::default(), tokens).is_some()
        }
    }
}

fn prepared_key(ident: &Ident) -> String {
    let mut key = ident_key(ident);
    key.truncate(key.floor_char_boundary(63));
    key
}
