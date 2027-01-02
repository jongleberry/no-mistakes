use oxc_ast::ast::{
    CallExpression, Expression, MemberExpression, Program, SimpleAssignmentTarget, Statement,
    UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

struct Export {
    keys: &'static [&'static str],
    aliases: BTreeSet<String>,
    sub_aliases: BTreeSet<String>,
    written: Option<u32>,
}

pub(super) fn written(program: &Program<'_>, keys: &'static [&'static str]) -> Option<u32> {
    // A later assignment of the entire export replaces earlier properties.
    let last = program
        .body
        .iter()
        .rposition(|stmt| super::super::commonjs_config_expression(stmt).is_some());
    let mut export = Export {
        keys,
        aliases: BTreeSet::new(),
        sub_aliases: BTreeSet::new(),
        written: None,
    };
    if last.is_none() {
        export.aliases.insert("exports".to_owned());
    }
    for stmt in &program.body[last.map_or(0, |i| i + 1)..] {
        if matches!(stmt, Statement::ExportDefaultDeclaration(_)) {
            return None;
        }
        export.visit_statement(stmt);
    }
    export.written
}

impl Export {
    fn owns(&self, value: &Expression<'_>) -> bool {
        let value = value.get_inner_expression();
        if let Expression::Identifier(id) = value {
            return self.aliases.contains(id.name.as_str());
        }
        value.as_member_expression().is_some_and(|member| {
            matches!(member.object().get_inner_expression(), Expression::Identifier(id) if id.name == "module")
                && member.static_property_name().and_then(|name| name.as_str()) == Some("exports")
        })
    }

    fn owned_first_key<'a>(&self, member: &'a MemberExpression<'a>) -> Option<Option<&'a str>> {
        let mut current = member;
        loop {
            if self.owns(current.object()) {
                return Some(
                    current
                        .static_property_name()
                        .and_then(|name| name.as_str()),
                );
            }
            current = current
                .object()
                .get_inner_expression()
                .as_member_expression()?;
        }
    }

    fn owns_sub(&self, value: &Expression<'_>) -> bool {
        let mut current = value.get_inner_expression();
        loop {
            match current {
                Expression::Identifier(id) => return self.sub_aliases.contains(id.name.as_str()),
                _ => {
                    let Some(member) = current.as_member_expression() else {
                        return false;
                    };
                    if self.owns(member.object()) {
                        return member
                            .static_property_name()
                            .and_then(|name| name.as_str())
                            .is_none_or(|name| self.keys.contains(&name));
                    }
                    current = member.object().get_inner_expression();
                }
            }
        }
    }

    fn property(&mut self, member: &MemberExpression<'_>) {
        let tracks_member = self
            .owned_first_key(member)
            .is_some_and(|key| key.is_none_or(|name| self.keys.contains(&name)))
            || self.owns_sub(member.object());
        if tracks_member {
            self.written.get_or_insert(member.span().start);
        }
    }
}

impl<'a> Visit<'a> for Export {
    fn visit_function(&mut self, _: &oxc_ast::ast::Function<'a>, _: oxc_semantic::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        if let (Some(name), Some(init)) =
            (super::super::binding_identifier_name(&node.id), &node.init)
        {
            if self.owns(init) {
                self.aliases.insert(name.to_owned());
            } else if self.owns_sub(init) {
                self.sub_aliases.insert(name.to_owned());
            }
        }
        walk::walk_variable_declarator(self, node);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression() {
            self.property(member);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, expression: &UnaryExpression<'a>) {
        if expression.operator.is_delete() {
            if let Some(member) = expression.argument.get_member_expr() {
                self.property(member);
            }
        }
        walk::walk_unary_expression(self, expression);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression()) {
            let mutates_root = self.owns(target)
                && self
                    .keys
                    .iter()
                    .any(|key| crate::property_writes::mutates(call, key));
            let mut mutates_sub = false;
            if self.owns_sub(target) {
                crate::property_writes::written_keys(call, |_| mutates_sub = true);
            }
            if mutates_root || mutates_sub {
                self.written.get_or_insert(call.span.start);
            }
        }
        if let Some(method) = call.callee.get_inner_expression().as_member_expression() {
            const MUTATORS: &[&str] = &[
                "push",
                "pop",
                "shift",
                "unshift",
                "splice",
                "reverse",
                "sort",
                "copyWithin",
                "fill",
            ];
            if method
                .static_property_name()
                .and_then(|key| key.as_str())
                .is_some_and(|name| MUTATORS.contains(&name))
                && self.owns_sub(method.object())
            {
                self.written.get_or_insert(call.span.start);
            }
        }
        walk::walk_call_expression(self, call);
    }
}

/// A module specifier names the source of the config. It is never the
/// options object passed to a config wrapper.
pub(super) fn module_load(value: &Expression<'_>) -> Option<u32> {
    match value.get_inner_expression() {
        Expression::ImportExpression(load) => Some(load.span.start),
        Expression::CallExpression(call) => {
            let callee = call.callee.get_inner_expression();
            let require = match callee {
                Expression::Identifier(id) => id.name == "require",
                Expression::StaticMemberExpression(member) => {
                    member.property.name == "require"
                        && matches!(member.object.get_inner_expression(), Expression::Identifier(id) if id.name == "module")
                }
                _ => false,
            };
            require.then_some(call.span.start)
        }
        _ => None,
    }
}
