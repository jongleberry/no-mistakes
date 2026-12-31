use super::{exports, shared, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrowFunctionBody, Expression, FormalParameters, FunctionBody, Program, Statement,
};

#[derive(Clone, Copy)]
pub(super) enum Body<'a> {
    Block(&'a FunctionBody<'a>),
    Expression(&'a Expression<'a>),
}

pub(super) fn exported<'a>(
    program: &'a Program<'a>,
    name: &str,
) -> Option<(&'a FormalParameters<'a>, Body<'a>)> {
    let value = match exports::find(program, name)? {
        exports::Export::Function(f) => return Some((&f.params, Body::Block(f.body.as_ref()?))),
        exports::Export::Value(value) => value,
        exports::Export::Local(name, _) => {
            *shared::top_level_object_bindings(program).get(&name)?
        }
        _ => return None,
    };
    match unwrap_ts_wrappers(value) {
        Expression::FunctionExpression(f) => Some((&f.params, Body::Block(f.body.as_ref()?))),
        Expression::ArrowFunctionExpression(f) => Some((
            &f.params,
            match &f.body {
                ArrowFunctionBody::FunctionBody(body) => Body::Block(body),
                body => Body::Expression(body.to_expression()),
            },
        )),
        _ => None,
    }
}

pub(super) fn single<'a>(body: Body<'a>) -> Option<&'a Expression<'a>> {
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
            self.exposed |= id.name == self.param;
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
                if method.object.is_specific_id(self.param)
                    && super::fields::reading_method(method.property.name.as_str())
                {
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
