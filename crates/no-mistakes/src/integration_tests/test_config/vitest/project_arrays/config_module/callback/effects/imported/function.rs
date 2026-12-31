use super::{exports, import_bindings, shared, unwrap_ts_wrappers, ImportBinding};
use oxc_ast::ast::{
    ArrowFunctionBody, Expression, FormalParameters, Function, FunctionBody, Program, Statement,
};

#[derive(Clone, Copy)]
pub(super) enum Body<'a> {
    Block(&'a FunctionBody<'a>),
    Expression(&'a Expression<'a>),
}

pub(super) enum Resolved<'a> {
    Function(&'a FormalParameters<'a>, Body<'a>),
    Reexport(ImportBinding),
}

pub(super) fn resolve<'a>(program: &'a Program<'a>, name: &str) -> Option<Resolved<'a>> {
    match exports::find(program, name)? {
        exports::Export::Function(f) => {
            if f.id.as_ref().is_some_and(|id| {
                shared::reassigned_program_names(program).contains(id.name.as_str())
            }) {
                return None;
            }
            resolve_function(f)
        }
        exports::Export::From(import, _) => Some(Resolved::Reexport(import)),
        exports::Export::Local(local, _) => resolve_local(program, &local),
        exports::Export::Value(value) => resolve_expression(program, value),
        exports::Export::CommonJs(_) => None,
    }
}

// A call creates the iterator. Its body only runs when the iterator advances.
fn resolve_function<'a>(f: &'a Function<'a>) -> Option<Resolved<'a>> {
    if f.generator {
        return None;
    }
    Some(Resolved::Function(&f.params, Body::Block(f.body.as_ref()?)))
}

fn resolve_expression<'a>(
    program: &'a Program<'a>,
    value: &'a Expression<'a>,
) -> Option<Resolved<'a>> {
    match unwrap_ts_wrappers(value) {
        Expression::FunctionExpression(f) => resolve_function(f),
        Expression::ArrowFunctionExpression(f) => Some(Resolved::Function(
            &f.params,
            match &f.body {
                ArrowFunctionBody::FunctionBody(body) => Body::Block(body),
                body => Body::Expression(body.to_expression()),
            },
        )),
        Expression::Identifier(id) => resolve_local(program, id.name.as_str()),
        _ => None,
    }
}

fn resolve_local<'a>(program: &'a Program<'a>, name: &str) -> Option<Resolved<'a>> {
    let bindings = shared::top_level_object_bindings(program);
    let imports = import_bindings(program);
    let reassigned = shared::reassigned_program_names(program);
    let mut current = name;
    for _ in 0..=bindings.len() {
        if reassigned.contains(current) {
            return None;
        }
        if let Some(f) = exports::declared_function(program, current) {
            return resolve_function(f);
        }
        if let Some(import) = imports.get(current) {
            return Some(Resolved::Reexport(import.clone()));
        }
        match unwrap_ts_wrappers(*bindings.get(current)?) {
            Expression::Identifier(id) => current = id.name.as_str(),
            other => return resolve_expression(program, other),
        }
    }
    None
}

pub(super) fn single(body: Body<'_>) -> Option<&Expression<'_>> {
    let body = match body {
        Body::Block(body) => body,
        Body::Expression(expr) => return Some(expr),
    };
    let statements = match body.statements.as_slice() {
        [prefix @ .., Statement::ReturnStatement(ret)]
            if !prefix.is_empty()
                && ret.argument.as_ref().is_none_or(|value| value.is_literal()) =>
        {
            prefix
        }
        all => all,
    };
    match statements {
        [Statement::ExpressionStatement(s)] => Some(&s.expression),
        [Statement::ReturnStatement(s)] => s.argument.as_ref(),
        _ => None,
    }
}
