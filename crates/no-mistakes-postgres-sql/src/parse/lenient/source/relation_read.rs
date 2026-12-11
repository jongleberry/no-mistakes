use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use sqlparser::ast::{ObjectName, ObjectNamePart, Query, SetExpr, Visitor};
use std::ops::ControlFlow;

pub(in crate::parse::lenient) fn has_relation(value: &impl VisitErased) -> bool {
    value.visit_erased(&mut RelationRead::default()).is_break()
}

pub(in crate::parse::lenient) fn has_relation_or_lock(value: &impl VisitErased) -> bool {
    value
        .visit_erased(&mut RelationRead {
            track_query_locks: true,
            ..RelationRead::default()
        })
        .is_break()
}

#[derive(Default)]
struct RelationRead {
    ctes: Vec<String>,
    skip_queries: usize,
    track_query_locks: bool,
}

impl RelationRead {
    fn check_query(&mut self, query: &Query) -> ControlFlow<()> {
        if self.track_query_locks && !query.locks.is_empty() {
            return ControlFlow::Break(());
        }
        let mut inner_ctes = self.ctes.clone();
        if let Some(with) = &query.with {
            if with.recursive {
                inner_ctes.extend(with.cte_tables.iter().map(|cte| ident_key(&cte.alias.name)));
            }
            for cte in &with.cte_tables {
                let mut child = RelationRead {
                    ctes: inner_ctes.clone(),
                    skip_queries: 0,
                    track_query_locks: self.track_query_locks,
                };
                child.check_query(&cte.query)?;
                if !with.recursive {
                    inner_ctes.push(ident_key(&cte.alias.name));
                }
            }
        }
        table_arm(&query.body, &inner_ctes)?;
        let mut child = RelationRead {
            ctes: inner_ctes,
            skip_queries: 0,
            track_query_locks: self.track_query_locks,
        };
        query.body.visit_erased(&mut child)?;
        query.order_by.visit_erased(&mut child)?;
        query.limit_clause.visit_erased(&mut child)?;
        query.fetch.visit_erased(&mut child)?;
        query.locks.visit_erased(&mut child)?;
        query.for_clause.visit_erased(&mut child)?;
        ControlFlow::Continue(())
    }
}

impl Visitor for RelationRead {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if self.skip_queries > 0 {
            self.skip_queries += 1;
            return ControlFlow::Continue(());
        }
        self.check_query(query)?;
        self.skip_queries = 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.skip_queries = self.skip_queries.saturating_sub(1);
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, relation: &ObjectName) -> ControlFlow<()> {
        if self.skip_queries > 0 {
            return ControlFlow::Continue(());
        }
        if let [ObjectNamePart::Identifier(ident)] = relation.0.as_slice() {
            if self.ctes.iter().any(|cte| cte == &ident_key(ident)) {
                return ControlFlow::Continue(());
            }
        }
        ControlFlow::Break(())
    }
}

fn table_arm(body: &SetExpr, ctes: &[String]) -> ControlFlow<()> {
    match body {
        SetExpr::Table(table)
            if table.schema_name.is_none()
                && table
                    .table_name
                    .as_ref()
                    .is_some_and(|name| ctes.iter().any(|cte| cte == &ident_key(name))) =>
        {
            ControlFlow::Continue(())
        }
        SetExpr::Table(_)
        | SetExpr::Insert(_)
        | SetExpr::Update(_)
        | SetExpr::Delete(_)
        | SetExpr::Merge(_) => ControlFlow::Break(()),
        SetExpr::SetOperation { left, right, .. } => {
            table_arm(left, ctes)?;
            table_arm(right, ctes)
        }
        _ => ControlFlow::Continue(()),
    }
}
