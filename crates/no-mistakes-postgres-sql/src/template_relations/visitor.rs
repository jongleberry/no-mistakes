//! Relation names of parsed statements, each with what the statement does to it.
use super::{SqlTemplateRelation, SqlTemplateRelations, OUTER};
use crate::access::{self, SqlAccess};
use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, relation_part_key};
use crate::usage::scope::Scope;
use sqlparser::ast::{
    Expr, ObjectName, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, Statement,
    TableFactor, Visitor,
};
use std::collections::{BTreeSet, HashSet};
use std::ops::ControlFlow;

mod names;
mod targets;
mod unmarked;

use names::{parts, position};

#[derive(Default)]
struct Collect {
    out: SqlTemplateRelations,
    scope: Scope,
    /// Names the statement writes, by address.
    written: HashSet<usize>,
    /// Table functions, CTE references and `INTO` targets, by address.
    skipped: HashSet<usize>,
    bound: BTreeSet<String>,
    access: Option<SqlAccess>,
}

pub(super) fn collect(statements: &[Statement]) -> SqlTemplateRelations {
    let mut collect = Collect::default();
    for statement in statements {
        collect.access = Some(targets::other_relations(
            targets::explained(statement),
            access::ast::statement,
        ));
        let _ = statement.visit_erased(&mut collect);
        // Another statement may name what no relation of it shows.
        collect.out.unread_statement |= !unmarked::is_read_in_full(statement);
    }
    let Collect { mut out, bound, .. } = collect;
    out.qualifiers
        .retain(|(qualifier, ..)| !bound.contains(qualifier));
    out
}

impl Collect {
    fn relation(&mut self, name: &ObjectName, access: SqlAccess) {
        let mut parts = parts(name);
        let (line, column) = position(name);
        let Some(last) = parts.pop() else { return };
        let schema = parts.pop();
        if last.contains(OUTER) || schema.iter().any(|schema| schema.contains(OUTER)) {
            self.out.stand_ins.push((line, column));
            return;
        }
        if [Some(&last), schema.as_ref()]
            .into_iter()
            .flatten()
            .any(|part| part.contains("sql_placeholder_"))
        {
            if let Some(slot) = last
                .strip_prefix("sql_placeholder_")
                .and_then(|s| s.parse().ok())
            {
                self.out.dynamic_slots.push((slot, access));
            }
            self.out.dynamic_names.push((line, column));
            return;
        }
        self.bound.insert(relation_part_key(&last));
        if let Some(schema) = &schema {
            let [schema, last] = [schema, &last].map(|part| relation_part_key(part));
            self.bound.insert(format!("{schema}.{last}"));
        }
        self.out.relations.push(SqlTemplateRelation {
            schema,
            name: last,
            line,
            column,
            access,
        });
    }

    fn qualifier<'a>(&mut self, idents: impl Iterator<Item = &'a sqlparser::ast::Ident>) {
        let idents: Vec<_> = idents.collect();
        let Some(first) = idents.first() else { return };
        let start = first.span.start;
        let name = idents
            .iter()
            .map(|ident| relation_part_key(&ident_key(ident)))
            .collect::<Vec<_>>()
            .join(".");
        let stand_in = name.contains("sql_placeholder_") || name.contains(OUTER);
        if name != "excluded" && !stand_in {
            let (line, column) = (start.line.max(1) as u32, start.column.max(1) as u32);
            self.out.qualifiers.push((name, line, column));
        }
    }

    fn wildcard(&mut self, name: &ObjectName) {
        self.qualifier(name.0.iter().filter_map(|part| part.as_ident()));
    }
}

impl Visitor for Collect {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        for name in targets::written(statement) {
            self.written.insert(std::ptr::from_ref(name).addr());
        }
        if let Some(alias) = targets::insert_alias(statement) {
            self.bound.insert(relation_part_key(&ident_key(alias)));
        }
        for (name, access) in unmarked::names(statement) {
            self.relation(&name, access);
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        for cte in query.with.iter().flat_map(|with| &with.cte_tables) {
            self.bound
                .insert(relation_part_key(&ident_key(&cte.alias.name)));
        }
        self.scope.enter_query(query);
        targets::table_bodies(self, &query.body);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.scope.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        for target in select.into.iter().flat_map(|into| &into.targets) {
            // Its schema is not a column qualifier.
            self.skipped.insert(std::ptr::from_ref(target).addr());
        }
        for name in select.into.iter().flat_map(targets::into_names) {
            self.relation(&name, SqlAccess::Write);
        }
        for item in &select.projection {
            if let SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                _,
            ) = item
            {
                self.wildcard(name);
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if let TableFactor::Table { name, args, .. } = factor {
            let address = std::ptr::from_ref(name).addr();
            if args.is_some() || !self.written.contains(&address) && self.scope.is_cte(name) {
                self.skipped.insert(address);
            }
        }
        if let Some(alias) = targets::alias(factor) {
            self.bound.insert(relation_part_key(&ident_key(alias)));
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_relation(&mut self, name: &ObjectName) -> ControlFlow<()> {
        let address = std::ptr::from_ref(name).addr();
        if !self.skipped.contains(&address) {
            let access = if self.written.contains(&address) {
                SqlAccess::Write
            } else {
                self.access.unwrap_or(SqlAccess::Unknown)
            };
            self.relation(name, access);
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.skipped.contains(&std::ptr::from_ref(expr).addr()) {
            return ControlFlow::Continue(());
        }
        match expr {
            Expr::CompoundIdentifier(names) => {
                self.qualifier(names.iter().take(names.len().saturating_sub(1)));
            }
            Expr::QualifiedWildcard(name, _) => self.wildcard(name),
            _ => {}
        }
        ControlFlow::Continue(())
    }
}
