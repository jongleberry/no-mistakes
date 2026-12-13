use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, IdentifierReference,
    NewExpression, Program, SimpleAssignmentTarget, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use std::collections::{BTreeMap, BTreeSet};

mod calls;
mod known;
mod targets;

/// Filter spread sources and check whether the previously resolved export was lost.
pub(super) fn filter_invalidates_export<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> bool {
    let count = bindings.len();
    exclude_written(program, bindings);
    bindings.len() != count && super::ast_nav::default_export_object(program, bindings).is_none()
}

// Initializers are not reliable spread sources once the binding or its
// properties have been written. Invalidate aliases of the same object too.
pub(crate) fn exclude_written(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
) {
    filter_writes(program, bindings, false);
}

pub(super) fn filter_writes(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
    name_only: bool,
) {
    if bindings.is_empty() {
        return;
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scope = semantic.scoping();
    let mut writes = Writes {
        semantic: &semantic,
        rebound: BTreeSet::new(),
        name_only,
        symbols: BTreeSet::new(),
        aliases: BTreeMap::new(),
    };
    writes.visit_program(program);
    // Keep identity through alias chains. Only project back to names at the
    // boundary with the parser's top-level initializer map.
    let mut pending: Vec<_> = writes.symbols.iter().copied().collect();
    while let Some(symbol) = pending.pop() {
        for target in writes.aliases.remove(&symbol).unwrap_or_default() {
            if writes.symbols.insert(target) {
                pending.push(target);
            }
        }
    }
    writes.symbols.extend(writes.rebound);
    for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
        if writes.symbols.contains(&symbol) {
            bindings.remove(scope.symbol_name(symbol));
        }
    }
}

struct Writes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    rebound: BTreeSet<SymbolId>,
    symbols: BTreeSet<SymbolId>,
    aliases: BTreeMap<SymbolId, Vec<SymbolId>>,
    name_only: bool,
}

impl<'a> Visit<'a> for Writes<'_, '_> {
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            if let (Some(alias), Some(target)) = (self.symbol(id), self.root(&assignment.right)) {
                self.aliases.entry(alias).or_default().push(target);
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_variable_declarator(&mut self, declaration: &VariableDeclarator<'a>) {
        if let Some(target) = declaration.init.as_ref().and_then(|expr| self.root(expr)) {
            for binding in declaration.id.get_binding_identifiers() {
                if let Some(symbol) = binding.symbol_id.get() {
                    self.aliases.entry(symbol).or_default().push(target);
                }
            }
        }
        walk::walk_variable_declarator(self, declaration);
    }

    // Rebinding a parameter does not mutate the caller's object. Oxc also
    // marks shorthand destructuring and loop binding writes on the reference.
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(reference) = id.reference_id.get() {
            let reference = self.semantic.scoping().get_reference(reference);
            if reference.is_write() {
                self.rebound.extend(reference.symbol_id());
            }
        }
    }

    // Assignments, destructuring leaves, loop targets and updates all visit this node.
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression().or_else(|| {
            target
                .get_expression()?
                .get_inner_expression()
                .as_member_expression()
        }) {
            self.member_write(member);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, expression: &UnaryExpression<'a>) {
        if expression.operator.is_delete() {
            if let Some(member) = expression.argument.get_member_expr() {
                self.member_write(member);
            }
        }
        walk::walk_unary_expression(self, expression);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.link_arguments(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, call: &NewExpression<'a>) {
        self.unknown_arguments(&call.arguments);
        walk::walk_new_expression(self, call);
    }
}
