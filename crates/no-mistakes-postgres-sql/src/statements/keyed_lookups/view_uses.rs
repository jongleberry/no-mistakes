mod bindings;
mod embedding;
mod join_scopes;
mod key;
mod mutation;
mod query_frame;
mod refs;
mod scalar_table;

use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use crate::statement_facts::{SqlBareViewRowRead, SqlNaturalJoinPeers, SqlViewUseFact};
use bindings::{collect_bindings, Scope};
use sqlparser::ast::{Expr, Query, Select, Statement, TableFactor, Visit, Visitor};
use std::ops::ControlFlow;

pub(crate) fn collect(statement: &Statement, out: &mut Vec<SqlViewUseFact>) {
    let mut audit = Audit::default();
    let _ = statement.visit(&mut audit);
    out.extend(
        audit
            .candidates
            .into_iter()
            .map(|candidate| SqlViewUseFact {
                relation: candidate.relation,
                whole_row_on_id: candidate.key_proof != key::KeyProof::None
                    && (candidate.embedded || !candidate.row_arguments.is_empty())
                    && !candidate.other_use,
                qualified_embedding: candidate.embedded,
                correlated_bare_id: candidate.correlated_bare_id,
                column_aliases: candidate.column_aliases,
                unqualified_columns: candidate.unqualified_columns,
                unresolved_column_ownership: candidate.unresolved_column_ownership,
                row_arguments: candidate.row_arguments,
                bare_row_reads: candidate.bare_row_reads,
                correlated_columns: candidate.correlated_columns,
                natural_join_peers: candidate.natural_join_peers,
                line: candidate.line,
                column: candidate.column,
            }),
    );
}

#[derive(Default)]
struct Audit {
    candidates: Vec<Candidate>,
    queries: Vec<QueryFrame>,
    selects: Vec<Scope>,
    active_joins: Vec<join_scopes::ActiveJoin>,
    hidden_derived_inputs: Vec<join_scopes::HiddenDerivedInputs>,
    scalar_queries: FxHashSet<*const Query>,
    id_refs: FxHashSet<*const Expr>,
    projection_calls: FxHashSet<*const Expr>,
    row_refs: FxHashSet<*const Expr>,
    statement_scopes: Vec<bool>,
}

struct QueryFrame {
    cte_names: FxHashSet<String>,
    pending_ctes: FxHashMap<*const Query, String>,
    sort_names: FxHashSet<*const Expr>,
    set_output_only: bool,
    wrapped_outputs: FxHashSet<String>,
    direct_select: Option<*const Select>,
    wrapped_body: Option<*const Query>,
    scalar: bool,
    scope_depth: usize,
    retained_scope: bool,
}

struct Candidate {
    relation: String,
    key_proof: key::KeyProof,
    correlated_bare_id: bool,
    column_aliases: Vec<String>,
    embedded: bool,
    other_use: bool,
    unqualified_columns: Vec<String>,
    unresolved_column_ownership: bool,
    row_arguments: Vec<SqlBareViewRowRead>,
    bare_row_reads: Vec<SqlBareViewRowRead>,
    correlated_columns: Vec<SqlBareViewRowRead>,
    natural_join_peers: Vec<SqlNaturalJoinPeers>,
    line: usize,
    column: usize,
}

impl Visitor for Audit {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        self.enter_statement(statement);
        ControlFlow::Continue(())
    }

    fn post_visit_statement(&mut self, _: &Statement) -> ControlFlow<()> {
        self.leave_statement();
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        let scalar = self.scalar_queries.remove(&std::ptr::from_ref(query));
        if scalar {
            query_frame::mark_scalar_body(&query.body, &mut self.scalar_queries);
        }
        self.queries
            .push(QueryFrame::new(query, scalar, self.selects.len()));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.collect_scalar_tables(query);
        let query = std::ptr::from_ref(query);
        if self.queries.pop().is_some_and(|frame| frame.retained_scope) {
            if let Some(parent) = self
                .queries
                .last_mut()
                .filter(|parent| parent.wrapped_body == Some(query))
            {
                parent.retained_scope = true;
            } else {
                self.finish_select();
            }
        }
        if let Some(parent) = self.queries.last_mut() {
            if let Some(name) = parent.pending_ctes.remove(&query) {
                parent.cte_names.insert(name);
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let scalar = self.queries.last().is_some_and(|query| query.scalar);
        let cte = |name: &str| {
            self.queries
                .iter()
                .rev()
                .any(|query| query.cte_names.contains(name))
        };
        let scope = collect_bindings(select, scalar, cte, &mut self.candidates, &mut self.id_refs);
        if self.selects.iter().rev().any(|scope| scope.inputs > 0) {
            for &index in &scope.candidates {
                let candidate = &mut self.candidates[index];
                candidate.correlated_bare_id = candidate.key_proof == key::KeyProof::Bare;
            }
        }
        for item in &select.projection {
            self.inspect_projection(item, &scope);
        }
        self.selects.push(scope);
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        if let Some(query) = self.queries.last_mut().filter(|query| {
            query.direct_select == Some(std::ptr::from_ref(select))
                && query.scope_depth + 1 == self.selects.len()
        }) {
            query.retained_scope = true;
        } else {
            self.finish_select();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.enter_join(factor);
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.leave_join(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        let ptr = std::ptr::from_ref(expr);
        if self.id_refs.remove(&ptr) || self.row_refs.remove(&ptr) {
            return ControlFlow::Continue(());
        }
        match expr {
            Expr::Subquery(query) => {
                self.scalar_queries
                    .insert(std::ptr::from_ref(query.as_ref()));
            }
            Expr::Function(function) => self.inspect_function(ptr, function),
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => {
                self.inspect_qualified_identifier(parts);
            }
            Expr::QualifiedWildcard(name, _) => self.disallow_wildcard(&object_name_identity(name)),
            Expr::Identifier(name) => self.inspect_bare_identifier(&ident_key(name), ptr),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
