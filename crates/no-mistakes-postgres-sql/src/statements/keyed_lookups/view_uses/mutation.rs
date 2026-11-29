use super::bindings::{Bindings, Scope};
use super::{Audit, Candidate};
use crate::fx::FxHashSet;
use sqlparser::ast::{
    Assignment, Expr, FromTable, MergeAction, MergeInsertKind, MergeUpdateKind, OutputClause,
    SelectItem, Statement, UpdateTableFromKind,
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
    let mut bindings = Bindings::new(is_cte, candidates, id_refs);
    let returning = match statement {
        Statement::Update(update) => {
            bindings.join_chain(&update.table, false, false, None);
            if let Some(
                UpdateTableFromKind::BeforeSet(from) | UpdateTableFromKind::AfterSet(from),
            ) = &update.from
            {
                for chain in from {
                    bindings.join_chain(chain, true, false, update.selection.as_ref());
                }
            }
            update.returning.as_deref()
        }
        Statement::Delete(delete) => {
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
            for chain in from {
                bindings.join_chain(chain, false, false, None);
            }
            for chain in delete.using.iter().flatten() {
                bindings.join_chain(chain, true, false, delete.selection.as_ref());
            }
            delete.returning.as_deref()
        }
        Statement::Merge(merge) => {
            bindings.register(&merge.table, false, None, None);
            bindings.register(&merge.source, true, None, Some((&merge.on, false)));
            match &merge.output {
                Some(OutputClause::Returning { select_items, .. }) => Some(select_items.as_slice()),
                _ => None,
            }
        }
        _ => return None,
    };
    Some((bindings.finish(), returning.unwrap_or_default()))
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
