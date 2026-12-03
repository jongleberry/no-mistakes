use crate::fx::FxHashMap;
use sqlparser::ast::{
    Expr, Merge, MergeAction, MergeClauseKind, MergeInsertKind, MergeUpdateKind, SelectItem,
};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Unmatched {
    roots: FxHashMap<*const Expr, Range<usize>>,
    active: Vec<(*const Expr, Range<usize>)>,
}

impl Unmatched {
    pub(super) fn register(&mut self, merge: &Merge, returning: &[SelectItem], ids: Range<usize>) {
        if ids.is_empty() {
            return;
        }
        let mut returning_has_unmatched_source = false;
        for clause in &merge.clauses {
            if clause.clause_kind == MergeClauseKind::Matched {
                continue;
            }
            if let Some(predicate) = &clause.predicate {
                self.roots
                    .insert(std::ptr::from_ref(predicate), ids.clone());
            }
            match &clause.action {
                MergeAction::Insert(insert) => {
                    returning_has_unmatched_source = true;
                    if let MergeInsertKind::Values(values) = &insert.kind {
                        self.roots.extend(
                            values
                                .rows
                                .iter()
                                .flat_map(|row| row.iter())
                                .map(|value| (std::ptr::from_ref(value), ids.clone())),
                        );
                    }
                }
                MergeAction::Update(update) => {
                    if let MergeUpdateKind::Set(assignments) = &update.kind {
                        self.roots.extend(assignments.iter().map(|assignment| {
                            (std::ptr::from_ref(&assignment.value), ids.clone())
                        }));
                    }
                }
                _ => {}
            }
        }
        if returning_has_unmatched_source {
            self.roots.extend(returning.iter().filter_map(|item| {
                let (SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }) = item
                else {
                    return None;
                };
                Some((std::ptr::from_ref(expr), ids.clone()))
            }));
        }
    }

    pub(super) fn enter(&mut self, expr: &Expr) {
        let expr = std::ptr::from_ref(expr);
        if let Some(ids) = self.roots.remove(&expr) {
            self.active.push((expr, ids));
        }
    }

    pub(super) fn leave(&mut self, expr: &Expr) {
        if self
            .active
            .last()
            .is_some_and(|(root, _)| std::ptr::eq(*root, expr))
        {
            self.active.pop();
        }
    }

    pub(super) fn blocks(&self, index: usize) -> bool {
        self.active.iter().any(|(_, ids)| ids.contains(&index))
    }
}
