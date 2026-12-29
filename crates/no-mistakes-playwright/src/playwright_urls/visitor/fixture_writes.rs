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

mod collect;
pub(super) use collect::collect;
pub use collect::option_writes;

struct Visitor<'s> {
    scope: &'s Scoping,
    options: bool,
    keys: no_mistakes_ts_facts::fx::FxHashMap<SymbolId, bool>,
    mergers: HashSet<SymbolId>,
    helpers: helpers::Helpers,
    aliases: HashMap<SymbolId, Vec<SymbolId>>,
    written: Writes,
    base_writes: Writes,
    imports: collect::ImportWrites,
}

impl Visitor<'_> {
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
        if self.options {
            if let MemberExpression::ComputedMemberExpression(key) = member {
                if super::computed::keys::status(&self.keys, &key.expression, self.scope)
                    == Some(true)
                {
                    return;
                }
            }
        }
        let key = member.static_property_name().and_then(|key| key.as_str());
        if key.is_none_or(|key| self.tracks(key)) {
            self.record_target(member.object(), key == Some("baseURL"));
        }
    }
}

impl<'a> Visit<'a> for Visitor<'_> {
    fn visit_statements(
        &mut self,
        statements: &oxc_allocator::Vec<'a, oxc_ast::ast::Statement<'a>>,
    ) {
        self.declare_keys(statements);
        walk::walk_statements(self, statements);
    }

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
        self.record_literal(node);
        walk::walk_assignment_expression(self, node);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if let Expression::Identifier(id) = call.callee.get_inner_expression() {
            if let Some(callee) = self.symbol(id) {
                self.link_arguments(callee, call);
            }
        }
        let mut mutates = false;
        let mut base_only = true;
        crate::property_writes::written_keys(call, |key| {
            if key.is_none_or(|key| self.tracks(key)) {
                mutates = true;
                base_only &= key == Some("baseURL");
            }
        });
        if mutates {
            if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                self.record_target(target, base_only);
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
