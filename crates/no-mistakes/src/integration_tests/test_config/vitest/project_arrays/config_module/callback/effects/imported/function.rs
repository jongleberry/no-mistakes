use super::{exports, import_bindings, shared, unwrap_ts_wrappers, ImportBinding};
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, Expression, FormalParameters, FunctionBody, Program, Statement,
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
            Some(Resolved::Function(&f.params, Body::Block(f.body.as_ref()?)))
        }
        exports::Export::From(import, _) => Some(Resolved::Reexport(import)),
        exports::Export::Local(local, _) => resolve_local(program, &local),
        exports::Export::Value(value) => resolve_expression(program, value),
        exports::Export::CommonJs(_) => None,
    }
}

fn resolve_expression<'a>(
    program: &'a Program<'a>,
    value: &'a Expression<'a>,
) -> Option<Resolved<'a>> {
    match unwrap_ts_wrappers(value) {
        Expression::FunctionExpression(f) => {
            Some(Resolved::Function(&f.params, Body::Block(f.body.as_ref()?)))
        }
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
            return Some(Resolved::Function(&f.params, Body::Block(f.body.as_ref()?)));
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
                && ret.argument.as_ref().is_none_or(|value| {
                    value.is_literal() || matches!(value, Expression::Identifier(_))
                }) =>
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

fn callback_hides_receiver(arg: Option<&Argument<'_>>) -> bool {
    let Some(expr) = arg.and_then(Argument::as_expression) else {
        return false;
    };
    let params = match unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) => &arrow.params,
        Expression::FunctionExpression(func) => &func.params,
        _ => return false,
    };
    params.items.len() < 3 && params.rest.is_none()
}

// Check the whole body before restricting static writes to a single expression.
// Passing the parameter itself on exposes it, even inside a reader's callback.
pub(super) fn reads_only(
    body: Body<'_>,
    param: &str,
    list: bool,
    scalar: impl Fn(&str) -> bool,
) -> bool {
    use oxc_ast::ast::{CallExpression, ForOfStatement, IdentifierReference};
    use oxc_ast_visit::{walk, Visit};

    struct Uses<'s, F> {
        param: &'s str,
        list: bool,
        scalar: F,
        exposed: bool,
    }
    impl<'a, F: Fn(&str) -> bool> Visit<'a> for Uses<'_, F> {
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            self.exposed |= id.name == self.param || id.name == "arguments";
        }

        fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
            self.visit_for_statement_left(&statement.left);
            if !self.list || !statement.right.is_specific_id(self.param) {
                self.visit_expression(&statement.right);
            }
            self.visit_statement(&statement.body);
        }

        // Only skip value reads. Assignment targets still visit the receiver.
        fn visit_expression(&mut self, expr: &Expression<'a>) {
            if let Expression::StaticMemberExpression(member) = expr {
                if member.object.is_specific_id(self.param)
                    && (self.scalar)(member.property.name.as_str())
                {
                    return;
                }
            }
            if let Expression::ComputedMemberExpression(member) = expr {
                if self.list && member.object.is_specific_id(self.param) {
                    return self.visit_expression(&member.expression);
                }
            }
            walk::walk_expression(self, expr);
        }

        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            if let Expression::StaticMemberExpression(method) = &call.callee {
                let name = method.property.name.as_str();
                if method.object.is_specific_id(self.param) && super::fields::reading_method(name) {
                    if super::fields::callback_receives_receiver(name)
                        && !callback_hides_receiver(call.arguments.first())
                    {
                        self.exposed = true;
                        return;
                    }
                    return self.visit_arguments(&call.arguments);
                }
            }
            walk::walk_call_expression(self, call);
        }
    }
    let mut uses = Uses {
        param,
        list,
        scalar,
        exposed: false,
    };
    match body {
        Body::Block(body) => uses.visit_function_body(body),
        Body::Expression(expr) => uses.visit_expression(expr),
    }
    !uses.exposed
}
