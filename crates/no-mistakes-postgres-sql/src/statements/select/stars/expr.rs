use super::{record_qualified, BaseRel, SqlStarProjectionFact};
use crate::erased_visit::VisitErased;
use crate::schema::relation_name;
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Spanned};

pub(super) fn walk_expr(
    expr: &Expr,
    rels: &[BaseRel],
    position: (usize, usize),
    out: &mut Vec<SqlStarProjectionFact>,
) {
    use sqlparser::ast::Visitor;
    struct Functions<'a> {
        rels: &'a [BaseRel],
        position: (usize, usize),
        out: &'a mut Vec<SqlStarProjectionFact>,
        query_depth: usize,
    }
    impl Visitor for Functions<'_> {
        type Break = ();
        fn pre_visit_expr(&mut self, expr: &Expr) -> std::ops::ControlFlow<()> {
            if self.query_depth == 0 {
                if let Expr::Function(function) = expr {
                    walk_function(
                        function,
                        self.rels,
                        span_position(expr.span(), self.position),
                        self.out,
                    );
                }
            }
            std::ops::ControlFlow::Continue(())
        }
        fn pre_visit_query(&mut self, _: &sqlparser::ast::Query) -> std::ops::ControlFlow<()> {
            self.query_depth += 1;
            std::ops::ControlFlow::Continue(())
        }
        fn post_visit_query(&mut self, _: &sqlparser::ast::Query) -> std::ops::ControlFlow<()> {
            self.query_depth -= 1;
            std::ops::ControlFlow::Continue(())
        }
    }
    let _ = expr.visit_erased(&mut Functions {
        rels,
        position,
        out,
        query_depth: 0,
    });
}

fn walk_function(
    function: &Function,
    rels: &[BaseRel],
    position: (usize, usize),
    out: &mut Vec<SqlStarProjectionFact>,
) {
    let FunctionArguments::List(list) = &function.args else {
        return;
    };
    let name = relation_name(&function.name).to_ascii_lowercase();
    for arg in &list.args {
        let expr = arg_expr(arg);
        match expr {
            FunctionArgExpr::QualifiedWildcard(object) => {
                record_qualified(
                    rels,
                    object,
                    Some(name.clone()),
                    span_position(object.span(), position),
                    out,
                );
            }
            FunctionArgExpr::Expr(_) => {}
            FunctionArgExpr::Wildcard | FunctionArgExpr::WildcardWithOptions(_) => {}
        }
    }
}

pub(super) fn span_position(
    span: sqlparser::tokenizer::Span,
    fallback: (usize, usize),
) -> (usize, usize) {
    if span.start == span.end || span.start.line == 0 {
        (fallback.0.max(1), fallback.1.max(1))
    } else {
        (span.start.line as usize, span.start.column.max(1) as usize)
    }
}

pub(in crate::statements) fn arg_expr(arg: &FunctionArg) -> &FunctionArgExpr {
    match arg {
        FunctionArg::Unnamed(expr)
        | FunctionArg::Named { arg: expr, .. }
        | FunctionArg::ExprNamed { arg: expr, .. } => expr,
    }
}
