//! Pair each block body with the binding registered by the unit scope.
use super::{expr, module};
use oxc_ast::ast::{ArrowFunctionBody, Declaration, Expression, FormalParameter, Statement};
type HandlerSlice<'a> = (
    oxc_semantic::SymbolId,
    &'a [FormalParameter<'a>],
    &'a [Statement<'a>],
    usize,
);

pub(super) fn top_handler_bodies<'a>(
    stmt: &'a Statement<'a>,
    react: &module::ReactHooks,
    scoping: &oxc_semantic::Scoping,
) -> Vec<HandlerSlice<'a>> {
    match stmt {
        Statement::FunctionDeclaration(f) => fn_body(f),
        Statement::VariableDeclaration(v) => var_handler_bodies(v, react, scoping),
        Statement::ExportDeclaration(e) => match &e.declaration {
            Declaration::VariableDeclaration(v) => var_handler_bodies(v, react, scoping),
            Declaration::FunctionDeclaration(f) => fn_body(f),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn fn_body<'a>(f: &'a oxc_ast::ast::Function<'a>) -> Vec<HandlerSlice<'a>> {
    let Some(b) = &f.body else { return Vec::new() };
    let Some(id) = &f.id else { return Vec::new() };
    vec![(
        id.symbol_id(),
        f.params.items.as_slice(),
        b.statements.as_slice(),
        f.span.start as usize,
    )]
}

fn var_handler_bodies<'a>(
    v: &'a oxc_ast::ast::VariableDeclaration<'a>,
    react: &module::ReactHooks,
    scoping: &oxc_semantic::Scoping,
) -> Vec<HandlerSlice<'a>> {
    let mut out = Vec::new();
    for d in &v.declarations {
        let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &d.id else {
            continue;
        };
        let Some(mut init) = d.init.as_ref().map(expr::unwrap_expr) else {
            continue;
        };
        if let Expression::CallExpression(call) = init {
            if react.is_hook_call(&call.callee, scoping, "useCallback") {
                if let Some(cb) = call.arguments.first().and_then(|a| a.as_expression()) {
                    init = expr::unwrap_expr(cb);
                }
            }
        }
        match init {
            Expression::ArrowFunctionExpression(a) => {
                if let ArrowFunctionBody::FunctionBody(body) = &a.body {
                    out.push((
                        id.symbol_id(),
                        a.params.items.as_slice(),
                        body.statements.as_slice(),
                        a.span.start as usize,
                    ));
                }
            }
            Expression::FunctionExpression(f) => {
                if let Some(b) = &f.body {
                    out.push((
                        id.symbol_id(),
                        f.params.items.as_slice(),
                        b.statements.as_slice(),
                        f.span.start as usize,
                    ));
                }
            }
            _ => {}
        }
    }
    out
}
