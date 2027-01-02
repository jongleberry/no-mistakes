use no_mistakes_postgres_sql::erased_visit_mut::VisitMutErased;
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{
    BinaryOperator, Expr, ObjectNamePart, Query, SetExpr, TableFactor, VisitorMut,
};
use std::collections::BTreeMap;
use std::ops::ControlFlow;

mod values;

type Columns = BTreeMap<String, values::ColumnValue>;
type Ctes = BTreeMap<String, Columns>;

pub(super) fn inline(query: &Query, functions: &[String]) -> Query {
    let mut query = query.clone();
    let _ = query.visit_mut_erased(&mut Inline {
        functions,
        scopes: Vec::new(),
        cte_scopes: BTreeMap::new(),
        range_depth: 0,
        range_stack: Vec::new(),
        saved_range_depths: Vec::new(),
    });
    query
}

struct Inline<'a> {
    functions: &'a [String],
    scopes: Vec<(Ctes, BTreeMap<String, Columns>)>,
    cte_scopes: BTreeMap<*const Query, Ctes>,
    range_depth: usize,
    range_stack: Vec<bool>,
    saved_range_depths: Vec<usize>,
}

fn is_range_expr(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::BinaryOp {
            op: BinaryOperator::Gt
                | BinaryOperator::GtEq
                | BinaryOperator::Lt
                | BinaryOperator::LtEq,
            ..
        } | Expr::Between { negated: false, .. }
    )
}

impl VisitorMut for Inline<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        self.saved_range_depths.push(self.range_depth);
        self.range_depth = 0;
        let mut ctes = self
            .cte_scopes
            .remove(&std::ptr::from_ref(query))
            .unwrap_or_else(|| {
                self.scopes
                    .last()
                    .map(|scope| scope.0.clone())
                    .unwrap_or_default()
            });
        if let Some(with) = &query.with {
            if with.recursive {
                for cte in &with.cte_tables {
                    ctes.remove(&ident_key(&cte.alias.name));
                }
            }
            for cte in &with.cte_tables {
                self.cte_scopes
                    .insert(std::ptr::from_ref(&*cte.query), ctes.clone());
                if !with.recursive {
                    let name = ident_key(&cte.alias.name);
                    ctes.remove(&name);
                    if let Some(columns) = columns(&cte.query, self.functions, &cte.alias.columns) {
                        ctes.insert(name, columns);
                    }
                }
            }
        }
        let mut bindings = BTreeMap::new();
        let mut counts = BTreeMap::<String, usize>::new();
        if let SetExpr::Select(select) = &*query.body {
            for factor in select.from.iter().flat_map(|from| {
                std::iter::once(&from.relation).chain(from.joins.iter().map(|join| &join.relation))
            }) {
                if let TableFactor::Table {
                    name,
                    alias,
                    args: None,
                    ..
                } = factor
                {
                    let [ObjectNamePart::Identifier(name)] = name.0.as_slice() else {
                        continue;
                    };
                    let name = ident_key(name);
                    let qualifier = alias
                        .as_ref()
                        .map_or_else(|| name.clone(), |alias| ident_key(&alias.name));
                    *counts.entry(qualifier.clone()).or_default() += 1;
                    if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()) {
                        if let Some(columns) = ctes.get(&name) {
                            bindings.insert(qualifier, columns.clone());
                        }
                    }
                }
            }
        }
        bindings.retain(|name, _| counts.get(name) == Some(&1));
        self.scopes.push((ctes, bindings));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &mut Query) -> ControlFlow<()> {
        self.scopes.pop();
        self.range_depth = self.saved_range_depths.pop().unwrap_or(0);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        let entered_range = is_range_expr(expr);
        self.range_stack.push(entered_range);
        if entered_range {
            self.range_depth += 1;
        }
        if let Expr::CompoundIdentifier(parts) = expr {
            if let [qualifier, column] = parts.as_slice() {
                if let Some(value) = self
                    .scopes
                    .last()
                    .and_then(|scope| scope.1.get(&ident_key(qualifier)))
                    .and_then(|columns| columns.get(&ident_key(column)))
                {
                    match value {
                        values::ColumnValue::Single(replacement) => *expr = replacement.clone(),
                        values::ColumnValue::Multi(replacement) if self.range_depth > 0 => {
                            *expr = replacement.clone();
                        }
                        values::ColumnValue::Multi(_) => {}
                    }
                }
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, _: &mut Expr) -> ControlFlow<()> {
        if self.range_stack.pop().unwrap_or(false) {
            self.range_depth = self.range_depth.saturating_sub(1);
        }
        ControlFlow::Continue(())
    }
}

fn columns(
    query: &Query,
    functions: &[String],
    aliases: &[sqlparser::ast::TableAliasColumnDef],
) -> Option<Columns> {
    let values = values::query_columns(query, functions)?;
    let mut columns = Columns::new();
    for (index, (name, exprs)) in values.into_iter().enumerate() {
        let name = aliases
            .get(index)
            .map_or(name, |alias| ident_key(&alias.name));
        let expr = values::representative(&exprs, functions);
        if name.is_empty() || columns.insert(name, expr).is_some() {
            return None;
        }
    }
    Some(columns)
}

#[cfg(test)]
mod tests;
