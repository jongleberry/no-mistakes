use super::super::calls;
use super::objects::config_root::node_function;
use super::Ctx;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression, Expression,
    Function, IdentifierReference, NewExpression, ObjectProperty, StaticMemberExpression,
    UnaryExpression, UnaryOperator, UpdateExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeMap, BTreeSet};

mod called;
mod constants;
pub(super) mod imported;
pub(super) mod fields;
mod returns;
mod statements;
pub(super) use constants::is_constant;
pub(super) use returns::return_count;
pub(super) use statements::changed_by_module;

/// Every name an expression reads, through local values and functions too.
pub(super) fn mentioned<'a>(value: &Expression<'a>, ctx: &Ctx<'a, '_>) -> BTreeSet<String> {
    let mut mentions = Mentions {
        names: BTreeSet::new(),
        ctx,
    };
    mentions.visit_expression(value);
    mentions.names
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

struct Effects<'a, 'c, 'r> {
    mentions: Mentions<'a, 'c, 'r>,
    /// Look for names that the config spreads: only a write to a field that selects
    /// tests matters there.
    spreads: bool,
    /// Direct local helper calls are handled by the statement reader. Other imported
    /// constructors in an initializer are assumed to read their arguments.
    initializer: bool,
    /// Local functions that were called, and whether their body changes anything.
    called: BTreeMap<String, bool>,
}

impl<'a> Effects<'a, '_, '_> {
    fn keeps_tests(&self, value: &Expression<'a>) -> bool {
        matches!(unwrap_ts_wrappers(value), Expression::StaticMemberExpression(member)
            if self.member_keeps_tests(member))
    }

    fn member_keeps_tests(&self, member: &StaticMemberExpression<'a>) -> bool {
        fields::member_keeps_tests(member, self.mentions.ctx)
            || (self.spreads && !fields::member_selects(member))
    }

    fn only_reads(&self, callee: &Expression<'a>) -> bool {
        let ctx = self.mentions.ctx;
        let imported = matches!(callee, Expression::Identifier(name)
            if ctx.imports.contains_key(name.name.as_str()));
        (self.initializer && imported)
            || fields::only_reads(callee, ctx)
            || node_function(callee, ctx).is_some()
    }
}

impl<'a> Visit<'a> for Effects<'a, '_, '_> {
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        let initializer = std::mem::take(&mut self.initializer);
        walk::walk_function(self, function, flags);
        self.initializer = initializer;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let initializer = std::mem::take(&mut self.initializer);
        walk::walk_arrow_function_expression(self, arrow);
        self.initializer = initializer;
    }

    fn visit_variable_declarator(&mut self, variable: &VariableDeclarator<'a>) {
        let initializer = std::mem::replace(&mut self.initializer, true);
        walk::walk_variable_declarator(self, variable);
        self.initializer = initializer;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if calls::role(&call.callee, None, self.mentions.ctx).is_some() {
            return walk::walk_arguments(self, &call.arguments);
        }
        if self.only_reads(&call.callee) {
            return walk::walk_arguments(self, &call.arguments);
        }
        if self.visit_local_call(call) {
            return;
        }
        // A call cannot change the imported binding that it runs.
        match &call.callee {
            Expression::StaticMemberExpression(method) if self.keeps_tests(&method.object) => {}
            Expression::Identifier(callee)
                if self.mentions.ctx.imports.contains_key(callee.name.as_str()) => {}
            callee => self.mentions.visit_expression(callee),
        }
        for argument in &call.arguments {
            match argument.as_expression() {
                Some(value) if self.keeps_tests(value) => {}
                _ => self.mentions.visit_argument(argument),
            }
        }
    }

    fn visit_new_expression(&mut self, expression: &NewExpression<'a>) {
        if self.initializer {
            return walk::walk_arguments(self, &expression.arguments);
        }
        self.mentions.visit_arguments(&expression.arguments);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(member) = &assignment.left {
            if self.member_keeps_tests(member)
                || fields::is_export(member)
                || constants::is_process(&member.object, self.mentions.ctx)
            {
                return self.visit_expression(&assignment.right);
            }
            if fields::is_named_export(member) {
                self.mentions.visit_expression(&member.object);
                return self.visit_expression(&assignment.right);
            }
        }
        if let AssignmentTarget::ComputedMemberExpression(member) = &assignment.left {
            // `shared.env['CI'] = 'true'`
            if self.keeps_tests(&member.object) {
                self.visit_expression(&member.expression);
                return self.visit_expression(&assignment.right);
            }
        }
        self.mentions.visit_assignment_expression(assignment);
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        self.mentions.visit_update_expression(update);
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if unary.operator != UnaryOperator::Delete {
            return walk::walk_unary_expression(self, unary);
        }
        match unwrap_ts_wrappers(&unary.argument) {
            Expression::StaticMemberExpression(member) if self.member_keeps_tests(member) => {}
            removed => self.mentions.visit_expression(removed),
        }
    }
}

pub(super) fn config_reader(callee: &Expression<'_>, scoped: &Ctx<'_, '_>) -> bool {
    let Expression::Identifier(id) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    scoped.imports.get(id.name.as_str()).is_some_and(|import| {
        matches!(import.source.as_str(), "vitest/config" | "vite")
            && matches!(
                import.imported.as_str(),
                "mergeConfig" | "defineConfig" | "defineProject"
            )
    })
}
