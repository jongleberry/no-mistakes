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
    strip_root: bool,
    cte_queries: BTreeSet<usize>,
}

impl QueryShape {
    // Sound only without column evidence: one source, no outer column scope,
    // no unknown inputs — the qualifier cannot change resolution.
    fn can_strip(&self, qualifier: &str) -> bool {
        self.strip_root
            && self.unknown_sources == 0
            && self.sources.len() == 1
            && self.sources[0] == qualifier
    }
}

impl Columns {
    fn shape(&self, query: &Query) -> QueryShape {
        let cte_queries = query
            .with
            .iter()
            .flat_map(|with| &with.cte_tables)
            .map(|cte| std::ptr::from_ref(cte.query.as_ref()) as usize)
            .collect();
        let SetExpr::Select(select) = query.body.as_ref() else {
            return QueryShape {
                cte_queries,
                ..QueryShape::default()
            };
        };
        let (sources, unknown_sources) = bindings::collect(select);
        if sources.is_empty() {
            return QueryShape {
                cte_queries,
                ..QueryShape::default()
            };
        }
        QueryShape {
            sources,
            unknown_sources,
            outputs: outputs::collect(select),
            cte_queries,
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
        let query_ptr = std::ptr::from_ref(&*query) as usize;
        let mut shape = self.shape(query);
        shape.strip_root = self
            .shapes
            .last()
            .is_none_or(|parent| parent.strip_root && parent.cte_queries.contains(&query_ptr));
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
