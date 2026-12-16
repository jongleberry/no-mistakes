use super::{PostgresParseError, RowWildcards};
use crate::erased_visit_mut::VisitMutErased;
use sqlparser::ast::{
    Expr, ObjectNamePart, OutputClause, Select, SelectItem, SelectItemQualifiedWildcardKind,
    Statement, VisitMut, VisitorMut,
};
use std::collections::HashMap;
use std::ops::ControlFlow;

impl RowWildcards {
    pub(crate) fn restore<T: VisitMut>(&self, tree: &mut T) -> bool {
        if !self.outputs.active && self.entries.is_empty() {
            return true;
        }
        let mut used = vec![false; self.entries.len()];
        let mut restore = Restore::new(self, &mut used);
        let _ = tree.visit_mut_erased(&mut restore);
        used.into_iter().all(|seen| seen)
    }

    pub(crate) fn restore_all(
        &self,
        statements: &mut [Statement],
    ) -> Result<(), PostgresParseError> {
        if !self.outputs.active && self.entries.is_empty() {
            return Ok(());
        }
        let mut used = vec![false; self.entries.len()];
        let mut restore = Restore::new(self, &mut used);
        for statement in statements {
            let _ = statement.visit_mut_erased(&mut restore);
        }
        if used.into_iter().all(|seen| seen) {
            Ok(())
        } else {
            Err(PostgresParseError {
                message: "parenthesized row wildcard is only supported in projection lists".into(),
            })
        }
    }
}

struct Restore<'a> {
    outputs: &'a super::returning::Outputs,
    entries: &'a [(String, Expr)],
    by_name: HashMap<&'a str, usize>,
    used: &'a mut [bool],
}

impl<'a> Restore<'a> {
    fn new(plan: &'a RowWildcards, used: &'a mut [bool]) -> Self {
        let entries = &plan.entries;
        let by_name = entries
            .iter()
            .enumerate()
            .map(|(idx, (name, _))| (name.as_str(), idx))
            .collect();
        Self {
            outputs: &plan.outputs,
            entries,
            by_name,
            used,
        }
    }

    fn restore_items(&mut self, items: &mut [SelectItem]) {
        for item in items {
            let SelectItem::QualifiedWildcard(kind, _) = item else {
                continue;
            };
            let SelectItemQualifiedWildcardKind::ObjectName(name) = kind else {
                continue;
            };
            let [ObjectNamePart::Identifier(ident)] = name.0.as_slice() else {
                continue;
            };
            if ident.quote_style.is_some() {
                continue;
            }
            if let Some(&idx) = self.by_name.get(ident.value.as_str()) {
                *kind = SelectItemQualifiedWildcardKind::Expr(self.entries[idx].1.clone());
                self.used[idx] = true;
            }
        }
    }
}

impl VisitorMut for Restore<'_> {
    type Break = ();

    fn pre_visit_select(&mut self, select: &mut Select) -> ControlFlow<()> {
        self.restore_items(&mut select.projection);
        ControlFlow::Continue(())
    }

    fn pre_visit_statement(&mut self, statement: &mut Statement) -> ControlFlow<()> {
        self.outputs.bind(statement);
        let items = match statement {
            Statement::Insert(insert) => insert.returning.as_deref_mut(),
            Statement::Update(update) => update.returning.as_deref_mut(),
            Statement::Delete(delete) => delete.returning.as_deref_mut(),
            Statement::Merge(merge) => match &mut merge.output {
                Some(OutputClause::Returning { select_items, .. }) => {
                    Some(select_items.as_mut_slice())
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(items) = items {
            self.restore_items(items);
        }
        ControlFlow::Continue(())
    }
}
