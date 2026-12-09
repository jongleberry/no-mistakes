use no_mistakes_postgres_sql::{
    erased_visit_mut::VisitMutErased,
    idents::{ident_key, unwrap_expr},
    implicit_output_label,
};
use sqlparser::ast::{
    Distinct, Expr, OrderBy, OrderByKind, Query, Select, SelectItem, SetExpr, Statement,
    TableFactor, VisitorMut,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) fn normalize(statements: &mut [Statement]) {
    let mut columns = Columns::default();
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_mut_erased(&mut columns);
    }
}

#[derive(Default)]
struct Columns {
    shapes: Vec<QueryShape>,
    protected_roots: BTreeSet<usize>,
}

#[derive(Default)]
struct QueryShape {
    source: Option<String>,
    outputs: Vec<OutputColumn>,
}

struct OutputColumn {
    name: String,
    direct_source_column: Option<String>,
}

impl Columns {
    fn shape(query: &Query) -> QueryShape {
        let SetExpr::Select(select) = query.body.as_ref() else {
            return QueryShape::default();
        };
        let [source] = select.from.as_slice() else {
            return QueryShape::default();
        };
        if !source.joins.is_empty() {
            return QueryShape::default();
        }
        let TableFactor::Table { name, alias, .. } = &source.relation else {
            return QueryShape::default();
        };
        let Some(qualifier) = alias
            .as_ref()
            .map(|alias| ident_key(&alias.name))
            .or_else(|| {
                name.0
                    .last()
                    .and_then(|part| part.as_ident())
                    .map(ident_key)
            })
        else {
            return QueryShape::default();
        };
        QueryShape {
            outputs: output_columns(select, &qualifier),
            source: Some(qualifier),
        }
    }

    fn protect_root(&mut self, expr: &Expr) {
        let Some(shape) = self.shapes.last() else {
            return;
        };
        let Some(source) = shape.source.as_ref() else {
            return;
        };
        let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
            return;
        };
        let [table, column] = parts.as_slice() else {
            return;
        };
        if ident_key(table) == *source && output_shadows(&shape.outputs, &ident_key(column)) {
            self.protected_roots
                .insert(std::ptr::from_ref(unwrap_expr(expr)) as usize);
        }
    }
}

impl VisitorMut for Columns {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        self.shapes.push(Self::shape(query));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _query: &mut Query) -> ControlFlow<()> {
        self.shapes.pop();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &mut Select) -> ControlFlow<()> {
        if let Some(Distinct::On(keys)) = &select.distinct {
            for key in keys {
                self.protect_root(key);
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_order_by(&mut self, order_by: &mut OrderBy) -> ControlFlow<()> {
        if let OrderByKind::Expressions(expressions) = &order_by.kind {
            for sort in expressions {
                self.protect_root(&sort.expr);
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        let Some(shape) = self.shapes.last() else {
            return ControlFlow::Continue(());
        };
        let Some(source) = shape.source.as_ref() else {
            return ControlFlow::Continue(());
        };
        let column = match expr {
            Expr::CompoundIdentifier(parts)
                if parts.len() == 2
                    && ident_key(&parts[0]) == *source
                    && ident_key(&parts[1]) != *source =>
            {
                Some(parts[1].clone())
            }
            _ => None,
        };
        if let Some(column) = column {
            let root = std::ptr::from_ref(&*expr) as usize;
            if !self.protected_roots.contains(&root) {
                *expr = Expr::Identifier(column);
            }
        }
        ControlFlow::Continue(())
    }
}

fn output_columns(select: &Select, qualifier: &str) -> Vec<OutputColumn> {
    select
        .projection
        .iter()
        .filter_map(|item| output_column(item, qualifier))
        .collect()
}

fn output_column(item: &SelectItem, qualifier: &str) -> Option<OutputColumn> {
    match item {
        SelectItem::ExprWithAlias { expr, alias } => Some(OutputColumn {
            name: ident_key(alias),
            direct_source_column: direct_source_column(expr, qualifier),
        }),
        SelectItem::UnnamedExpr(expr) => Some(OutputColumn {
            name: implicit_output_label(expr)?,
            direct_source_column: direct_source_column(expr, qualifier),
        }),
        _ => None,
    }
}

fn direct_source_column(expr: &Expr, qualifier: &str) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(column) => Some(ident_key(column)),
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [table, column] if ident_key(table) == qualifier => Some(ident_key(column)),
            _ => None,
        },
        _ => None,
    }
}

fn output_shadows(outputs: &[OutputColumn], column: &str) -> bool {
    outputs
        .iter()
        .find(|output| output.name == column)
        .is_some_and(|output| output.direct_source_column.as_deref() != Some(column))
}
