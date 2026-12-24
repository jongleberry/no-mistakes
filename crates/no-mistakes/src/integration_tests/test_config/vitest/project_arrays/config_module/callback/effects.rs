use super::super::calls;
use super::objects::config_root::node_function;
use super::Ctx;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression, Expression,
    Function, FunctionBody, IdentifierReference, NewExpression, ObjectProperty, Program,
    ReturnStatement, Statement, UnaryExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::BTreeSet;

pub(super) mod fields;

/// Every name an expression reads, through local values and functions too.
pub(super) fn mentioned<'a>(value: &Expression<'a>, ctx: &Ctx<'a, '_>) -> BTreeSet<String> {
    let mut mentions = Mentions {
        names: BTreeSet::new(),
        ctx,
    };
    mentions.visit_expression(value);
    mentions.names
}

/// Names that a statement of the module changes after it declares them.
pub(super) fn changed_by_module(program: &Program<'_>, ctx: &Ctx<'_, '_>) -> BTreeSet<String> {
    let mut effects = Effects(Mentions {
        names: BTreeSet::new(),
        ctx,
    });
    for statement in &program.body {
        if !statement.is_module_declaration() && !statement.is_declaration() {
            effects.visit_statement(statement);
        }
    }
    without_primitives(effects.0.names, ctx)
}

/// Declared names that a call or an assignment before the `return` can change.
pub(super) fn changed_names<'a>(body: &FunctionBody<'a>, ctx: &Ctx<'a, '_>) -> BTreeSet<String> {
    let mut effects = Effects(Mentions {
        names: BTreeSet::new(),
        ctx,
    });
    for statement in &body.statements {
        if matches!(statement, Statement::ReturnStatement(_)) {
            break;
        }
        effects.visit_statement(statement);
    }
    without_primitives(effects.0.names, ctx)
}

fn without_primitives(mut names: BTreeSet<String>, ctx: &Ctx<'_, '_>) -> BTreeSet<String> {
    names.retain(|name| !is_primitive(name, ctx));
    names
}

/// `return` statements of this function, without those of nested functions.
pub(super) fn return_count(body: &FunctionBody<'_>) -> usize {
    let mut returns = Returns(0);
    walk::walk_function_body(&mut returns, body);
    returns.0
}

fn is_primitive(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    !ctx.reassigned.contains(name)
        && ctx.bindings.get(name).is_some_and(|value| {
            matches!(
                unwrap_ts_wrappers(value),
                Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)
            )
        })
}

struct Mentions<'a, 'c, 'r> {
    names: BTreeSet<String>,
    ctx: &'c Ctx<'a, 'r>,
}

impl<'a> Visit<'a> for Mentions<'a, '_, '_> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        let name = identifier.name.as_str();
        if !self.names.insert(name.to_owned()) {
            return;
        }
        if let Some(value) = self.ctx.bindings.get(name).copied() {
            self.visit_expression(value);
        } else if let Some(body) = self.ctx.functions.get(name).copied() {
            self.visit_function_body(body);
        }
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if !fields::is_exclude_list(property) {
            walk::walk_object_property(self, property);
        }
    }
}

struct Effects<'a, 'c, 'r>(Mentions<'a, 'c, 'r>);

impl<'a> Visit<'a> for Effects<'a, '_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if calls::role(&call.callee, None, self.0.ctx).is_some() {
            return walk::walk_arguments(self, &call.arguments);
        }
        // Node's `path` and `url` functions only read their arguments.
        if fields::is_console(&call.callee, self.0.ctx)
            || node_function(&call.callee, self.0.ctx).is_some()
        {
            return walk::walk_arguments(self, &call.arguments);
        }
        // A call cannot change the imported binding that it runs.
        match &call.callee {
            Expression::StaticMemberExpression(method) if fields::keeps_tests(&method.object) => {}
            Expression::Identifier(callee)
                if self.0.ctx.imports.contains_key(callee.name.as_str()) => {}
            callee => self.0.visit_expression(callee),
        }
        for argument in &call.arguments {
            match argument.as_expression() {
                Some(value) if fields::keeps_tests(value) => {}
                _ => self.0.visit_argument(argument),
            }
        }
    }

    fn visit_new_expression(&mut self, expression: &NewExpression<'a>) {
        self.0.visit_arguments(&expression.arguments);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(member) = &assignment.left {
            if fields::member_keeps_tests(member) || fields::is_export(member) {
                return self.visit_expression(&assignment.right);
            }
        }
        self.0.visit_assignment_expression(assignment);
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        self.0.visit_update_expression(update);
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if unary.operator != UnaryOperator::Delete {
            return walk::walk_unary_expression(self, unary);
        }
        match unwrap_ts_wrappers(&unary.argument) {
            Expression::StaticMemberExpression(member) if fields::member_keeps_tests(member) => {}
            removed => self.0.visit_expression(removed),
        }
    }
}

struct Returns(usize);

impl<'a> Visit<'a> for Returns {
    fn visit_return_statement(&mut self, _statement: &ReturnStatement<'a>) {
        self.0 += 1;
    }
    fn visit_function(&mut self, _function: &Function<'a>, _flags: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}
}
