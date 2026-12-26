use super::project_base::stable_symbol;
use oxc_ast::ast::{
    BindingPattern, MemberExpression, Program, SimpleAssignmentTarget, UnaryExpression,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};

pub(super) type Writes = HashSet<SymbolId>;

// The fixture binding stays stable when code replaces its page property.
// Collect writes before crediting visits, including through a local alias.
pub(super) fn collect(program: &Program<'_>, scope: &Scoping) -> Writes {
    let mut visitor = Visitor {
        scope,
        aliases: HashMap::new(),
        written: Writes::new(),
    };
    visitor.visit_program(program);
    let mut pending: Vec<_> = visitor.written.iter().copied().collect();
    while let Some(id) = pending.pop() {
        if let Some(&parent) = visitor.aliases.get(&id) {
            if visitor.written.insert(parent) {
                pending.push(parent);
            }
        }
    }
    visitor.written
}

struct Visitor<'s> {
    scope: &'s Scoping,
    aliases: HashMap<SymbolId, SymbolId>,
    written: Writes,
}

impl Visitor<'_> {
    fn record(&mut self, member: &MemberExpression<'_>) {
        if member
            .static_property_name()
            .and_then(|key| key.as_str())
            .is_none_or(|key| key == "page")
        {
            self.written
                .extend(stable_symbol(member.object(), self.scope));
        }
    }
}

impl<'a> Visit<'a> for Visitor<'_> {
    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&node.id, &node.init) {
            if let (Some(alias), Some(parent)) =
                (id.symbol_id.get(), stable_symbol(init, self.scope))
            {
                self.aliases.insert(alias, parent);
            }
        }
        walk::walk_variable_declarator(self, node);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if crate::property_writes::mutates(call, "page") {
            if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                self.written.extend(stable_symbol(target, self.scope));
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
