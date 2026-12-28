use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, IdentifierReference,
    MemberExpression, Program, SimpleAssignmentTarget, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};

mod fields;
mod helpers;

pub(super) type Writes = HashSet<SymbolId>;

// The fixture binding stays stable when code replaces its page property.
// Collect writes before crediting visits, including through a local alias.
pub(super) fn collect(program: &Program<'_>, scope: &Scoping) -> Writes {
    collect_writes(program, scope, false, |_| false)
}

pub fn option_writes<'a>(
    program: &'a Program<'a>,
    scope: &Scoping,
    skip: impl FnMut(&'a oxc_ast::ast::Statement<'a>) -> bool,
) -> HashSet<SymbolId> {
    collect_writes(program, scope, true, skip)
}

mod collect;
use collect::collect_writes;

struct Visitor<'s> {
    scope: &'s Scoping,
    options: bool,
    helpers: helpers::Helpers,
    aliases: HashMap<SymbolId, Vec<SymbolId>>,
    written: Writes,
}

impl Visitor<'_> {
    fn tracks(&self, key: &str) -> bool {
        if self.options {
            crate::playwright_urls::overrides_project_page(key)
        } else {
            key == "page"
        }
    }

    // Reassignment invalidates positive page proof, but every object ever
    // assigned to that symbol is still a possible recipient of a write.
    fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.scope.get_reference(id.reference_id.get()?).symbol_id()
    }

    fn sources(&self, value: &Expression<'_>) -> Vec<SymbolId> {
        let mut result = Vec::new();
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            match value.get_inner_expression() {
                Expression::Identifier(id) => result.extend(self.symbol(id)),
                Expression::AssignmentExpression(assign) => pending.push(&assign.right),
                Expression::ConditionalExpression(choice) => {
                    pending.extend([&choice.consequent, &choice.alternate]);
                }
                Expression::LogicalExpression(choice) => {
                    pending.extend([&choice.left, &choice.right]);
                }
                Expression::SequenceExpression(sequence) => {
                    pending.extend(sequence.expressions.last());
                }
                Expression::AwaitExpression(wait) => pending.push(&wait.argument),
                Expression::CallExpression(call) if returns_target(&call.callee) => {
                    pending.extend(call.arguments.first().and_then(|arg| arg.as_expression()));
                }
                _ => {}
            }
        }
        result
    }

    fn alias(&mut self, alias: SymbolId, value: &Expression<'_>) {
        self.alias_path(alias, value);
        let parents = self.sources(value);
        if !parents.is_empty() {
            self.aliases.entry(alias).or_default().extend(parents);
        }
    }

    fn record(&mut self, member: &MemberExpression<'_>) {
        if member
            .static_property_name()
            .and_then(|key| key.as_str())
            .is_none_or(|key| self.tracks(key))
        {
            self.record_member_path(member.object());
            self.written.extend(self.sources(member.object()));
        }
    }
}

impl<'a> Visit<'a> for Visitor<'_> {
    fn visit_function(
        &mut self,
        function: &oxc_ast::ast::Function<'a>,
        flags: oxc_semantic::ScopeFlags,
    ) {
        if let Some(id) = function.id.as_ref().and_then(|id| id.symbol_id.get()) {
            self.helpers.register(id, &function.params);
        }
        walk::walk_function(self, function, flags);
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&node.id, &node.init) {
            if let Some(alias) = id.symbol_id.get() {
                self.remember_fields(alias, init);
                match init.get_inner_expression() {
                    Expression::ArrowFunctionExpression(f) => {
                        self.helpers.register(alias, &f.params);
                    }
                    Expression::FunctionExpression(f) => self.helpers.register(alias, &f.params),
                    Expression::ArrayExpression(array) => {
                        let slots = self.array_sources(array);
                        self.helpers.arrays.insert(alias, slots);
                    }
                    _ => {
                        let slots = self.spread_sources(init);
                        if !slots.is_empty() {
                            self.helpers.arrays.insert(alias, slots);
                        }
                        self.alias(alias, init);
                    }
                }
            }
        } else if let Some(init) = &node.init {
            self.alias_pattern(&node.id, init);
        }
        walk::walk_variable_declarator(self, node);
    }

    fn visit_assignment_expression(&mut self, node: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &node.left {
            if let Some(alias) = self.symbol(id) {
                self.alias(alias, &node.right);
            }
        }
        walk::walk_assignment_expression(self, node);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if let Expression::Identifier(id) = call.callee.get_inner_expression() {
            if let Some(callee) = self.symbol(id) {
                self.link_arguments(callee, call);
            }
        }
        let mut mutates = false;
        crate::property_writes::written_keys(call, |key| {
            mutates |= key.is_none_or(|key| self.tracks(key));
        });
        if mutates {
            if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                self.record_member_path(target);
                self.written.extend(self.sources(target));
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression().or_else(|| {
            target
                .get_expression()?
                .get_inner_expression()
                .as_member_expression()
        }) {
            self.record(member);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, node: &UnaryExpression<'a>) {
        if node.operator.is_delete() {
            if let Some(member) = node.argument.get_member_expr() {
                self.record(member);
            }
        }
        walk::walk_unary_expression(self, node);
    }
}

fn returns_target(callee: &Expression<'_>) -> bool {
    let Some(member) = callee.get_inner_expression().as_member_expression() else {
        return false;
    };
    matches!(member.object().get_inner_expression(), Expression::Identifier(id) if id.name == "Object")
        && matches!(
            member.static_property_name().and_then(|name| name.as_str()),
            Some("assign" | "defineProperty" | "defineProperties")
        )
}
