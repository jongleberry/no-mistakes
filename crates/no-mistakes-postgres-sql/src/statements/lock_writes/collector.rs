use super::{
    advisory, helpers, object_name_identity, row_locks, scope, sequences, settings, trigger_writes,
    BTreeSet, ControlFlow, Expr, LockWriteFacts, PlaceholderPositions, Query, Statement, Visitor,
};

pub(super) struct Collector<'a, 'p, 'segments, 'sql, const ADVANCED: bool> {
    pub(super) out: &'a mut LockWriteFacts,
    pub(super) scopes: Vec<BTreeSet<String>>,
    pub(super) cte_depth: usize,
    pub(super) with_stack: Vec<bool>,
    pub(super) positions: PlaceholderPositions<'p>,
    pub(super) sequence: Option<&'a mut sequences::Pending<'segments, 'sql>>,
    pub(super) share_top_level: bool,
}
impl<const ADVANCED: bool> Visitor for Collector<'_, '_, '_, '_, ADVANCED> {
    type Break = ();
    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if ADVANCED {
            self.scopes.push(scope::cte_names(query));
        } else {
            self.with_stack.push(query.with.is_some());
            self.cte_depth += usize::from(query.with.is_some());
        }
        if !query.locks.is_empty() {
            if ADVANCED {
                row_locks::collect_advanced(
                    query,
                    self.positions,
                    &self.scopes,
                    &mut self.out.locks,
                    self.sequence.as_deref_mut(),
                    self.share_top_level && self.scopes.len() == 1,
                );
            } else {
                self.out.locks.push(row_locks::collect_legacy(
                    query,
                    self.positions,
                    self.cte_depth == 0,
                ));
            }
        }
        ControlFlow::Continue(())
    }
    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        if ADVANCED {
            self.scopes.pop().expect("balanced SQL query");
        } else {
            self.cte_depth -= usize::from(self.with_stack.pop().expect("balanced SQL query"));
        }
        ControlFlow::Continue(())
    }
    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        trigger_writes::collect(statement, &mut self.out.trigger_writes);
        match statement {
            Statement::CreateTable(table) if table.temporary => {
                self.out.relation_identity_changed = true;
            }
            Statement::Commit { .. } | Statement::Rollback { .. } => {
                self.out.transaction_boundary = true;
            }
            Statement::Update(update) => {
                if let Some(sequence) = self.sequence.as_deref_mut() {
                    sequence.record_update(
                        self.out.writes.len(),
                        &update.assignments,
                        self.positions,
                    );
                }
                self.out.writes.push(sequences::write(
                    &update.table,
                    update.selection.as_ref(),
                    update.from.is_some(),
                    self.positions,
                ));
            }
            Statement::Delete(delete) => {
                if let Some(row) = sequences::delete(delete, self.positions) {
                    if let Some(sequence) = self.sequence.as_deref_mut() {
                        sequence.record_delete(self.out.writes.len());
                    }
                    self.out.writes.push(row);
                }
            }
            Statement::Lock(lock) => self.out.table_locks.extend(lock.tables.iter().map(|table| {
                (!helpers::generated_name(&table.name, self.positions))
                    .then(|| object_name_identity(&table.name))
            })),
            _ => {}
        }
        ControlFlow::Continue(())
    }
    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.out.dynamic_setting_name |= settings::dynamic_setting_name(expr);
        if let Some(keys) = advisory::keys(expr, ADVANCED) {
            self.out.advisory_keys.push(keys);
        }
        ControlFlow::Continue(())
    }
}
