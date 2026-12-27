use super::scope::matches_qualifier;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashMap;
use crate::statements::select::uses::scope::BaseRel;
use sqlparser::ast::{Expr, Query, TableFactor, Visitor};
use std::ops::ControlFlow;

#[derive(Default)]
pub(super) struct Scopes {
    pending: FxHashMap<usize, Vec<BaseRel>>,
    active: Vec<Vec<BaseRel>>,
}

impl Scopes {
    pub(super) fn enter(&mut self, query: &Query) {
        let relations = self
            .pending
            .remove(&identity(query))
            .unwrap_or_else(|| self.outer().to_vec());
        self.active.push(relations);
    }

    pub(super) fn exit(&mut self) {
        self.active.pop();
    }

    pub(super) fn outer(&self) -> &[BaseRel] {
        self.active.last().map_or(&[], Vec::as_slice)
    }

    pub(super) fn register_predicate(&mut self, expression: &Expr, local: &[BaseRel]) {
        let mut queries = DirectQueries::default();
        let _ = expression.visit_erased(&mut queries);
        for query in queries.identities {
            self.register(query, local);
        }
    }

    pub(super) fn register_lateral(
        &mut self,
        factor: &TableFactor,
        preceding: &[BaseRel],
        joined: &[BaseRel],
    ) {
        let mut queries = DirectQueries::default();
        match factor {
            TableFactor::Derived {
                lateral: true,
                subquery,
                ..
            } => {
                queries.identities.push(identity(subquery));
            }
            TableFactor::Table {
                args: Some(args), ..
            } => {
                let _ = args.visit_erased(&mut queries);
            }
            TableFactor::Function { args, .. } => {
                let _ = args.visit_erased(&mut queries);
            }
            TableFactor::UNNEST { array_exprs, .. } => {
                let _ = array_exprs.visit_erased(&mut queries);
            }
            _ => return,
        }
        if !queries.identities.is_empty() {
            let local = preceding.iter().chain(joined).cloned().collect::<Vec<_>>();
            for query in queries.identities {
                self.register(query, &local);
            }
        }
    }

    fn register(&mut self, query: usize, local: &[BaseRel]) {
        let inherited = self.outer().iter().filter(|relation| {
            let name = relation.alias.as_deref().unwrap_or(&relation.table);
            !local.iter().any(|local| matches_qualifier(local, name))
        });
        let visible = local.iter().chain(inherited).cloned().collect();
        self.pending.insert(query, visible);
    }
}

fn identity(query: &Query) -> usize {
    std::ptr::from_ref(query) as usize
}

#[derive(Default)]
struct DirectQueries {
    depth: usize,
    identities: Vec<usize>,
}

impl Visitor for DirectQueries {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<Self::Break> {
        if self.depth == 0 {
            self.identities.push(identity(query));
        }
        self.depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<Self::Break> {
        self.depth -= 1;
        ControlFlow::Continue(())
    }
}

impl super::Collector<'_, '_> {
    pub(super) fn nested_joins(&mut self, factor: &TableFactor, ctes: &[String]) {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = factor
        {
            self.predicates(&[table_with_joins], None, ctes);
        }
    }

    pub(super) fn dml(&mut self, statement: &sqlparser::ast::Statement) {
        let ctes = self.ctes.visible().to_vec();
        match statement {
            sqlparser::ast::Statement::Update(update) => {
                let mut tables = vec![&update.table];
                if let Some(from) = &update.from {
                    match from {
                        sqlparser::ast::UpdateTableFromKind::BeforeSet(from)
                        | sqlparser::ast::UpdateTableFromKind::AfterSet(from) => {
                            tables.extend(from.iter());
                        }
                    }
                }
                let relations = super::base_relations(&tables, &ctes);
                for assignment in &update.assignments {
                    self.correlated
                        .register_predicate(&assignment.value, &relations);
                }
                self.predicates(&tables, update.selection.as_ref(), &ctes);
            }
            sqlparser::ast::Statement::Delete(delete) => {
                let mut tables = match &delete.from {
                    sqlparser::ast::FromTable::WithFromKeyword(from)
                    | sqlparser::ast::FromTable::WithoutKeyword(from) => {
                        from.iter().collect::<Vec<_>>()
                    }
                };
                if let Some(using) = &delete.using {
                    tables.extend(using.iter());
                }
                self.predicates(&tables, delete.selection.as_ref(), &ctes);
            }
            _ => {}
        }
    }
}
