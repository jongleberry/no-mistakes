use super::bindings::{Bindings, Scope};
use super::{Audit, Candidate};
use crate::fx::FxHashSet;
use sqlparser::ast::{
    Assignment, Expr, FromTable, MergeAction, MergeClauseKind, MergeInsertKind, MergeUpdateKind,
    OutputClause, SelectItem, Statement, UpdateTableFromKind,
};

impl Audit {
    pub(super) fn enter_statement(&mut self, statement: &Statement) {
        let queries = &self.queries;
        let is_cte = |name: &str| {
            queries
                .iter()
                .rev()
                .any(|query| query.cte_names.contains(name))
        };
        let scope = collect(statement, &is_cte, &mut self.candidates, &mut self.id_refs);
        self.statement_scopes.push(scope.is_some());
        if let Some((scope, returning)) = scope {
            visit_action_values(statement, |value| {
                super::embedding::projection_functions(value, &mut self.projection_calls);
            });
            for item in returning {
                self.inspect_projection(item, &scope);
            }
            self.selects.push(scope);
        }
    }

    pub(super) fn leave_statement(&mut self) {
        if self.statement_scopes.pop() == Some(true) {
            self.finish_select();
        }
    }
}

fn collect<'a>(
    statement: &'a Statement,
    is_cte: &impl Fn(&str) -> bool,
    candidates: &mut Vec<Candidate>,
    id_refs: &mut FxHashSet<*const Expr>,
) -> Option<(Scope, &'a [SelectItem])> {
    let mut bindings = Bindings::new(is_cte, &[], candidates, id_refs);
    let (returning, selection) = match statement {
        Statement::Update(update) => {
            bindings.join_root(&update.table, false);
            if let Some(
                UpdateTableFromKind::BeforeSet(from) | UpdateTableFromKind::AfterSet(from),
            ) = &update.from
            {
                for chain in from {
                    bindings.join_root(chain, true);
                }
            }
            (update.returning.as_deref(), update.selection.as_ref())
        }
        Statement::Delete(delete) => {
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
            for chain in from {
                bindings.join_root(chain, false);
            }
            for chain in delete.using.iter().flatten() {
                bindings.join_root(chain, true);
            }
            (delete.returning.as_deref(), delete.selection.as_ref())
        }
        Statement::Merge(merge) => {
            bindings.register_root(&merge.table, false);
            bindings.register_root(&merge.source, true);
            let returning = match &merge.output {
                Some(OutputClause::Returning { select_items, .. }) => Some(select_items.as_slice()),
                _ => None,
            };
            let inserts_unmatched = merge.clauses.iter().any(|clause| {
                matches!(
                    clause.clause_kind,
                    MergeClauseKind::NotMatched | MergeClauseKind::NotMatchedByTarget
                ) && !matches!(clause.action, MergeAction::DoNothing { .. })
            });
            (returning, (!inserts_unmatched).then_some(merge.on.as_ref()))
        }
        _ => return None,
    };
    Some((bindings.finish(selection), returning.unwrap_or_default()))
}

fn visit_action_values(statement: &Statement, mut visit: impl FnMut(&Expr)) {
    match statement {
        Statement::Update(update) => visit_assignment_values(&update.assignments, &mut visit),
        Statement::Merge(merge) => {
            for clause in &merge.clauses {
                match &clause.action {
                    MergeAction::Update(update) => {
                        if let MergeUpdateKind::Set(values) = &update.kind {
                            visit_assignment_values(values, &mut visit);
                        }
                    }
                    MergeAction::Insert(insert) => {
                        if let MergeInsertKind::Values(values) = &insert.kind {
                            for value in values.rows.iter().flat_map(|row| row.iter()) {
                                visit(value);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn visit_assignment_values(assignments: &[Assignment], visit: &mut impl FnMut(&Expr)) {
    for assignment in assignments {
        visit(&assignment.value);
    }
}
