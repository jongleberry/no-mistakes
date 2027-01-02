use super::{field::field, referenced_symbol, Factory, QueueVisitor, Selected};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingIdentifier, BindingPattern, Declaration,
    Expression, FormalParameters, Function, FunctionBody, Program, Statement,
    VariableDeclarationKind,
};
use oxc_semantic::Scoping;

pub(crate) fn index<'a>(visitor: &mut QueueVisitor<'a>, program: &'a Program<'a>) {
    visitor.facts.returned.enabled = super::candidate(visitor.source);
    if visitor.scoping.is_none() || !super::demand::body(visitor.source) {
        return;
    }
    visitor.facts.returned.enabled = true;
    for statement in &program.body {
        let vars = match statement {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(vars) => vars,
                Declaration::FunctionDeclaration(func) => {
                    function(visitor, func);
                    continue;
                }
                _ => continue,
            },
            Statement::FunctionDeclaration(func) => {
                function(visitor, func);
                continue;
            }
            Statement::VariableDeclaration(vars) => vars,
            _ => continue,
        };
        if vars.kind != VariableDeclarationKind::Const {
            continue;
        }
        for var in &vars.declarations {
            let (BindingPattern::BindingIdentifier(id), Some(init)) = (&var.id, &var.init) else {
                continue;
            };
            match init.get_inner_expression() {
                Expression::ArrowFunctionExpression(f) if !f.r#async => match &f.body {
                    ArrowFunctionBody::FunctionBody(body) => block(visitor, id, &f.params, body),
                    _ => record(visitor, id, &f.params, f.get_expression(), None),
                },
                Expression::FunctionExpression(f) if !f.r#async && !f.generator => {
                    if let Some(body) = &f.body {
                        block(visitor, id, &f.params, body);
                    }
                }
                _ => {}
            }
        }
    }
}

fn function<'a>(visitor: &mut QueueVisitor<'a>, f: &'a Function<'a>) {
    if !f.r#async && !f.generator {
        if let (Some(id), Some(body)) = (&f.id, &f.body) {
            block(visitor, id, &f.params, body);
        }
    }
}

fn arrow<'a>(f: &'a ArrowFunctionExpression<'a>, statement: bool) -> Option<&'a Expression<'a>> {
    match &f.body {
        ArrowFunctionBody::FunctionBody(body) => result(body, statement),
        _ => f.get_expression(),
    }
}

fn result<'a>(body: &'a FunctionBody<'a>, expression: bool) -> Option<&'a Expression<'a>> {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(stmt)] => stmt.argument.as_ref(),
        [Statement::ExpressionStatement(stmt)] if expression => Some(&stmt.expression),
        _ => None,
    }
}

pub(super) fn stable(scope: &Scoping, id: &BindingIdentifier<'_>) -> bool {
    id.symbol_id
        .get()
        .is_some_and(|symbol| !scope.get_resolved_references(symbol).any(|r| r.is_write()))
}

fn record<'a>(
    v: &mut QueueVisitor<'a>,
    id: &BindingIdentifier<'a>,
    params: &'a FormalParameters<'a>,
    inner: Option<&'a Expression<'a>>,
    destructured: Option<&'a BindingPattern<'a>>,
) {
    let Some(scope) = v.scoping else { return };
    if !stable(scope, id) {
        return;
    }
    let Some(param) = params.items.first() else {
        return;
    };
    let pattern = destructured.unwrap_or(&param.pattern);
    let Some(inner) = inner else {
        return;
    };
    let expr = match inner.get_inner_expression() {
        Expression::ArrowFunctionExpression(f) => arrow(f, true),
        Expression::FunctionExpression(f) if !f.generator => {
            f.body.as_ref().and_then(|b| result(b, true))
        }
        _ => None,
    };
    let Some(mut expr) = expr.map(Expression::get_inner_expression) else {
        return;
    };
    if let Expression::AwaitExpression(awaited) = expr {
        expr = awaited.argument.get_inner_expression();
    }
    let Expression::CallExpression(call) = expr else {
        return;
    };
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return;
    };
    if member.property.name != "add" {
        return;
    }
    let Some(queue) = field(v, pattern, &member.object) else {
        return;
    };
    let Some(job) = Selected::argument(call, 0)
        .value()
        .and_then(|e| field(v, pattern, e))
    else {
        return;
    };
    let Some(symbol) = id.symbol_id.get() else {
        return;
    };
    let references = scope.get_resolved_reference_ids(symbol).len();
    let tokens = super::context::tokens(v, inner, call);
    let returned = &mut v.facts.returned;
    returned.definitions.insert(
        id.span.start,
        Factory {
            queue,
            job,
            tokens,
            options: Default::default(),
            checks: Vec::new(),
            coverage: super::coverage::Coverage::new(references),
        },
    );
    returned.exports.insert(id.name.to_string(), id.span.start);
    returned.bodies.insert(call.span.start, id.span.start);
}

fn block<'a>(
    visitor: &mut QueueVisitor<'a>,
    id: &BindingIdentifier<'a>,
    params: &'a FormalParameters<'a>,
    body: &'a FunctionBody<'a>,
) {
    if let [Statement::VariableDeclaration(vars), Statement::ReturnStatement(ret)] =
        body.statements.as_slice()
    {
        let [var] = vars.declarations.as_slice() else {
            return;
        };
        let Some(Expression::Identifier(source)) =
            var.init.as_ref().map(Expression::get_inner_expression)
        else {
            return;
        };
        let Some(BindingPattern::BindingIdentifier(options)) =
            params.items.first().map(|p| &p.pattern)
        else {
            return;
        };
        if vars.kind == VariableDeclarationKind::Const
            && matches!(var.id, BindingPattern::ObjectPattern(_))
            && options
                .symbol_id
                .get()
                .is_some_and(|s| referenced_symbol(visitor, source) == Some(s))
        {
            record(visitor, id, params, ret.argument.as_ref(), Some(&var.id));
        }
    } else {
        record(visitor, id, params, result(body, false), None);
    }
}
