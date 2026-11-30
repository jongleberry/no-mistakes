use super::qualified_column;
use crate::idents::{ident_key, object_name_ident, unwrap_expr};
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, SetExpr, TableFactor,
    TableWithJoins, Update, Visit, Visitor,
};
use std::ops::ControlFlow;

pub(super) fn prior_reads(update: &Update, alias: &str, prior: &[String]) -> Option<Vec<String>> {
    if update
        .assignments
        .visit(&mut Referenced {
            alias,
            columns: prior,
            assignments: true,
            query_tails: Vec::new(),
            shadowed: Vec::new(),
            unqualified: Vec::new(),
        })
        .is_break()
    {
        return None;
    }
    let mut returning = Referenced {
        alias,
        columns: prior,
        assignments: false,
        query_tails: Vec::new(),
        shadowed: Vec::new(),
        unqualified: Vec::new(),
    };
    let items = update.returning.as_ref()?;
    let qualified = items.iter().any(|item| {
        matches!(item,
            SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::ObjectName(name), _)
            if object_name_ident(name).is_some_and(|name| ident_key(name) == alias))
    }) || items.visit(&mut returning).is_break();
    if !qualified && returning.unqualified.is_empty() {
        return None;
    }
    Some(if qualified {
        Vec::new()
    } else {
        returning.unqualified
    })
}

struct Referenced<'a> {
    alias: &'a str,
    columns: &'a [String],
    assignments: bool,
    unqualified: Vec<String>,
    query_tails: Vec<QueryTail>,
    shadowed: Vec<bool>,
}

struct QueryTail {
    select: Option<*const Select>,
    shadowed: bool,
    local_sources: bool,
}

impl Visitor for Referenced<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        let (select, local_sources) = match query.body.as_ref() {
            SetExpr::Select(select) => (
                Some(std::ptr::from_ref(select.as_ref())),
                !select.from.is_empty(),
            ),
            _ => (None, true),
        };
        self.query_tails.push(QueryTail {
            select,
            shadowed: false,
            local_sources,
        });
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_tails.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.shadowed.push(
            self.shadowed.last() == Some(&true)
                || select
                    .from
                    .iter()
                    .any(|join| joined_alias(join, self.alias)),
        );
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        let shadowed = self.shadowed.pop().unwrap_or_default();
        if let Some(tail) = self.query_tails.last_mut() {
            if tail.select == Some(std::ptr::from_ref(select)) {
                tail.shadowed = shadowed;
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.shadowed.last() == Some(&true) || self.query_tails.iter().any(|tail| tail.shadowed)
        {
            return ControlFlow::Continue(());
        }
        let column = match unwrap_expr(expr) {
            Expr::Identifier(column) => {
                let name = ident_key(column);
                if self.assignments && name == self.alias {
                    return ControlFlow::Break(());
                }
                if !self.assignments {
                    if self.query_tails.iter().any(|tail| tail.local_sources) {
                        return ControlFlow::Continue(());
                    }
                    if name == self.alias
                        || self
                            .columns
                            .iter()
                            .filter(|&column| column == &name)
                            .count()
                            == 1
                    {
                        self.unqualified.push(name);
                    }
                    return ControlFlow::Continue(());
                }
                Some(name)
            }
            _ => qualified_column(expr, self.alias),
        };
        if column.is_some_and(|column| self.columns.contains(&column)) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

fn joined_alias(join: &TableWithJoins, alias: &str) -> bool {
    std::iter::once(&join.relation)
        .chain(join.joins.iter().map(|join| &join.relation))
        .any(|table| factor_alias(table, alias))
}

fn factor_alias(table: &TableFactor, name: &str) -> bool {
    match table {
        TableFactor::Derived { alias, .. }
        | TableFactor::NestedJoin {
            alias: alias @ Some(_),
            ..
        } => alias
            .as_ref()
            .is_some_and(|alias| ident_key(&alias.name) == name),
        TableFactor::NestedJoin {
            table_with_joins,
            alias: None,
        } => joined_alias(table_with_joins, name),
        _ => super::helpers::qualifier(table).as_deref() == Some(name),
    }
}
