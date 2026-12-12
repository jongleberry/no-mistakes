use no_mistakes_postgres_sql::{
    erased_visit_mut::VisitMutErased,
    idents::{ident_key, unwrap_expr},
};
use sqlparser::ast::{
    Distinct, Expr, OrderBy, OrderByKind, Query, Select, SetExpr, Statement, VisitorMut,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

mod bindings;
mod outputs;

pub(super) fn normalize(statements: &mut [Statement]) {
    let mut columns = Columns {
        shapes: Vec::new(),
        protected_roots: BTreeSet::new(),
    };
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_mut_erased(&mut columns);
    }
}

struct Columns {
    shapes: Vec<QueryShape>,
    protected_roots: BTreeSet<usize>,
}

#[derive(Default)]
struct QueryShape {
    sources: Vec<String>,
    unknown_sources: usize,
    outputs: Vec<outputs::OutputColumn>,
    top_level: bool,
    ctes: Vec<usize>,
    resolved_order: Option<usize>,
}

impl QueryShape {
    // Sound only without column evidence: one source, no outer query, no unknown
    // inputs — the qualifier cannot change resolution, so it is always redundant.
    fn can_strip(&self, qualifier: &str) -> bool {
        self.top_level
            && self.unknown_sources == 0
            && self.sources.len() == 1
            && self.sources[0] == qualifier
    }
}

impl Columns {
    fn shape(&self, query: &Query) -> QueryShape {
        let SetExpr::Select(select) = query.body.as_ref() else {
            return QueryShape::default();
        };
        let (sources, unknown_sources) = bindings::collect(select);
        if sources.is_empty() {
            return QueryShape::default();
        }
        QueryShape {
            sources,
            unknown_sources,
            outputs: outputs::collect(select),
            ..QueryShape::default()
        }
    }

    fn protect_root(&mut self, expr: &Expr) {
        let Some(shape) = self.shapes.last() else {
            return;
        };
        let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
            return;
        };
        let [_, column] = parts.as_slice() else {
            return;
        };
        if outputs::shadows(&shape.outputs, &ident_key(column)) {
            self.protected_roots
                .insert(std::ptr::from_ref(unwrap_expr(expr)) as usize);
        }
    }
}

impl VisitorMut for Columns {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        let mut shape = self.shape(query);
        // A root WITH item cannot correlate to the SELECT that consumes it.
        // CTEs within correlated subqueries must retain their qualifiers.
        shape.top_level = self.shapes.last().is_none_or(|parent| {
            parent.top_level && parent.ctes.contains(&(std::ptr::from_ref(query) as usize))
        });
        if let Some(with) = &query.with {
            shape.ctes = with
                .cte_tables
                .iter()
                .map(|cte| std::ptr::from_ref(cte.query.as_ref()) as usize)
                .collect();
        }
        // Bare output aliases have already become positions. A qualified
        // input can now lose its qualifier without becoming an alias.
        if shape.top_level && super::order::known_outputs(query) {
            shape.resolved_order = query
                .order_by
                .as_ref()
                .map(|order| std::ptr::from_ref(order) as usize);
        }
        self.shapes.push(shape);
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
        if self.shapes.last().and_then(|shape| shape.resolved_order)
            == Some(std::ptr::from_ref(order_by) as usize)
        {
            return ControlFlow::Continue(());
        }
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
        let column = match expr {
            Expr::CompoundIdentifier(parts) if parts.len() == 2 => {
                // An unquoted keyword spelling stops being a column reference once bare.
                // SQL keyword spellings stop being column references once bare
                // (`jobs.user` is a column, `user` is SESSION_USER's sibling keyword).
                if matches!(
                    parts[1].value.to_ascii_lowercase().as_str(),
                    "current_catalog"
                        | "current_date"
                        | "current_role"
                        | "current_schema"
                        | "current_time"
                        | "current_timestamp"
                        | "current_user"
                        | "localtime"
                        | "localtimestamp"
                        | "session_user"
                        | "user"
                ) {
                    None
                } else {
                    shape
                        .can_strip(&ident_key(&parts[0]))
                        .then(|| parts[1].clone())
                }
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
