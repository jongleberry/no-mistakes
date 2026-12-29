//! A filter on a derived output cannot be attributed to a base column without
//! proving its projection. Follow only FROM inputs, never unrelated subqueries.
use super::SqlSelectFact;
use crate::erased_visit::{Flow, VisitErased};
use crate::idents::{ident_key, object_name_key};
use crate::statements::value::PlaceholderPositions;
use sqlparser::ast::{
    Query, Select, SetExpr, Statement, TableFactor, TableWithJoins, UpdateTableFromKind, Visitor,
};
use sqlparser::ast::{Spanned, Table};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

type Position = (usize, usize);
type Scope = BTreeMap<String, (sqlparser::tokenizer::Location, Vec<Position>)>;

#[derive(Default)]
struct Inputs<'a> {
    positions: PlaceholderPositions<'a>,
    scopes: Vec<Scope>,
    sources: BTreeMap<Position, Vec<Position>>,
    filtered: Vec<Position>,
}

pub(super) fn mark(
    statement: &Statement,
    positions: PlaceholderPositions<'_>,
    selects: &mut [SqlSelectFact],
) {
    if selects.is_empty() {
        return;
    }
    let mut inputs = Inputs {
        positions,
        ..Default::default()
    };
    let _ = statement.visit_erased(&mut inputs);
    let mut reached = BTreeSet::new();
    while let Some(pos) = inputs.filtered.pop() {
        if reached.insert(pos) {
            if let Some(next) = inputs.sources.remove(&pos) {
                inputs.filtered.extend(next);
            }
        }
    }
    for select in selects {
        if reached.contains(&select.sql_position) {
            for relation in &mut select.relations {
                let filter = relation.index_filter.get_or_insert_with(Default::default);
                std::sync::Arc::make_mut(filter).outer_filter = true;
            }
        }
    }
}

fn position(select: &Select) -> Position {
    let start = select.select_token.0.span.start;
    (start.line as usize, start.column as usize)
}

pub(in crate::statements) fn table_position(table: &Table) -> Position {
    let Some(name) = &table.table_name else {
        return (0, 0);
    };
    let at = name.span.start;
    (at.line as usize, at.column as usize)
}

fn outputs(body: &SetExpr, out: &mut Vec<Position>) {
    match body {
        SetExpr::Select(select) => out.push(position(select)),
        SetExpr::Table(table) => out.push(table_position(table)),
        SetExpr::Query(query) => outputs(&query.body, out),
        SetExpr::SetOperation { left, right, .. } => {
            outputs(left, out);
            outputs(right, out);
        }
        _ => {}
    }
}

impl Inputs<'_> {
    fn factor(&self, factor: &TableFactor, out: &mut Vec<Position>) {
        match factor {
            TableFactor::Derived { subquery, .. } => outputs(&subquery.body, out),
            TableFactor::Table {
                name, args: None, ..
            } if name.0.len() == 1 => {
                let at = name.span().start;
                let name = object_name_key(name);
                if let Some((_, rows)) = self
                    .scopes
                    .iter()
                    .rev()
                    .find_map(|scope| scope.get(&name).filter(|(visible, _)| *visible <= at))
                {
                    out.extend(rows);
                }
            }
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => self.table(table_with_joins, out),
            _ => {}
        }
    }

    fn table(&self, table: &TableWithJoins, out: &mut Vec<Position>) {
        self.factor(&table.relation, out);
        for join in &table.joins {
            self.factor(&join.relation, out);
        }
    }

    fn inputs(&self, tables: &[TableWithJoins]) -> Vec<Position> {
        let mut out = Vec::new();
        for table in tables {
            self.table(table, &mut out);
        }
        out
    }
}

impl Visitor for Inputs<'_> {
    type Break = ();
    fn pre_visit_query(&mut self, query: &Query) -> Flow {
        let mut scope = Scope::new();
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                // Non-recursive names enter scope after their definition.
                let visible = if with.recursive {
                    sqlparser::tokenizer::Location::new(0, 0)
                } else {
                    cte.closing_paren_token.0.span.end
                };
                let mut rows = Vec::new();
                outputs(&cte.query.body, &mut rows);
                scope.insert(ident_key(&cte.alias.name), (visible, rows));
            }
        }
        self.scopes.push(scope);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> Flow {
        self.scopes.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> Flow {
        let inputs = self.inputs(&select.from);
        if !inputs.is_empty() {
            if select.selection.is_some()
                || crate::statements::predicates::scan_filters(select, self.positions).any()
                || select.from.len() > 1
                || select.from.iter().any(|t| {
                    !t.joins.is_empty() || matches!(t.relation, TableFactor::NestedJoin { .. })
                })
            {
                self.filtered.extend(&inputs);
            }
            self.sources.insert(position(select), inputs);
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_statement(&mut self, statement: &Statement) -> Flow {
        let tables = match statement {
            Statement::Update(update) => update.from.as_ref().map(|from| match from {
                UpdateTableFromKind::BeforeSet(t) | UpdateTableFromKind::AfterSet(t) => {
                    t.as_slice()
                }
            }),
            Statement::Delete(delete) => delete.using.as_deref(),
            _ => None,
        };
        if let Some(tables) = tables {
            self.filtered.extend(self.inputs(tables));
        }
        ControlFlow::Continue(())
    }
}
