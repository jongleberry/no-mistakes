use super::{exports, shared, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrowFunctionBody, Expression, FormalParameters, FunctionBody, Program, Statement,
};

pub(super) fn exported<'a>(
    program: &'a Program<'a>,
    name: &str,
) -> Option<(&'a FormalParameters<'a>, &'a Expression<'a>)> {
    let value = match exports::find(program, name)? {
        exports::Export::Function(f) => return Some((&f.params, single(f.body.as_ref()?)?)),
        exports::Export::Value(value) => value,
        exports::Export::Local(name, _) => {
            *shared::top_level_object_bindings(program).get(&name)?
        }
        _ => return None,
    };
    match unwrap_ts_wrappers(value) {
        Expression::FunctionExpression(f) => Some((&f.params, single(f.body.as_ref()?)?)),
        Expression::ArrowFunctionExpression(f) => Some((
            &f.params,
            match &f.body {
                ArrowFunctionBody::FunctionBody(body) => single(body)?,
                body => body.to_expression(),
            },
        )),
        _ => None,
    }
}

fn single<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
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

// A read such as Object.fromEntries(files.map(...)) can itself contain a write.
// Require each use of the parameter to be the receiver of a known reader.
pub(super) fn reads_only(expr: &Expression<'_>, param: &str) -> bool {
    use oxc_ast::ast::{CallExpression, IdentifierReference, StaticMemberExpression};
    use oxc_ast_visit::{walk, Visit};
    struct Uses<'s> {
        param: &'s str,
        exposed: bool,
    }
    impl<'a> Visit<'a> for Uses<'_> {
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            self.exposed |= id.name == self.param;
        }
        fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
            if !member.object.is_specific_id(self.param) || member.property.name != "length" {
                walk::walk_static_member_expression(self, member);
            }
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
        exposed: false,
    };
    uses.visit_expression(expr);
    !uses.exposed
}
