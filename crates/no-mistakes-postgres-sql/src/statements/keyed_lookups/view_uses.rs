mod bindings;
mod embedding;
mod key;
mod mutation;
mod refs;

use crate::fx::FxHashSet;
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use crate::statement_facts::SqlViewUseFact;
use bindings::{collect_bindings, Scope};
use sqlparser::ast::{Expr, Query, Select, Statement, Visit, Visitor};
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
                whole_row_on_id: candidate.keyed && candidate.embedded && !candidate.other_use,
                unqualified_columns: candidate.unqualified_columns,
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
    scalar_queries: FxHashSet<*const Query>,
    id_refs: FxHashSet<*const Expr>,
    projection_calls: FxHashSet<*const Expr>,
    row_refs: FxHashSet<*const Expr>,
    statement_scopes: Vec<bool>,
}

struct QueryFrame {
    cte_names: FxHashSet<String>,
    direct_select: Option<*const Select>,
    scalar: bool,
    scope_depth: usize,
    retained_scope: bool,
}

struct Candidate {
    relation: String,
    keyed: bool,
    embedded: bool,
    other_use: bool,
    unqualified_columns: Vec<String>,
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
        self.queries.push(QueryFrame {
            cte_names: query
                .with
                .iter()
                .flat_map(|with| &with.cte_tables)
                .map(|cte| ident_key(&cte.alias.name))
                .collect(),
            direct_select: query.body.as_select().map(std::ptr::from_ref),
            scalar: self.scalar_queries.remove(&std::ptr::from_ref(query)),
            scope_depth: self.selects.len(),
            retained_scope: false,
        });
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        if self.queries.pop().is_some_and(|frame| frame.retained_scope) {
            self.finish_select();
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
            Expr::Function(function) => {
                if self.projection_calls.remove(&ptr) {
                    if let Some((row, qualifier)) = embedding::whole_row(function) {
                        if let Some(index) = self.candidate(&qualifier) {
                            self.candidates[index].embedded = true;
                            self.row_refs.insert(std::ptr::from_ref(row));
                        }
                    }
                }
                for qualifier in embedding::qualified_wildcard_args(function) {
                    self.disallow(&qualifier);
                }
            }
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => {
                let qualifier = parts[..parts.len() - 1]
                    .iter()
                    .map(|part| relation_part_key(&ident_key(part)))
                    .collect::<Vec<_>>()
                    .join(".");
                self.disallow(&qualifier);
            }
            Expr::QualifiedWildcard(name, _) => self.disallow(&object_name_identity(name)),
            Expr::Identifier(name) => self.inspect_bare_identifier(&ident_key(name)),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
