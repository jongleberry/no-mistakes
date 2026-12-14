use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, IdentifierReference,
    NewExpression, Program, SimpleAssignmentTarget, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use std::collections::BTreeMap;

mod callbacks;
mod calls;
mod known;
mod targets;
use targets::Target;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Mutation {
    Write,
    Call,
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
) -> Option<Mutation> {
    if bindings.is_empty() {
        return None;
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scope = semantic.scoping();
    let mut writes = Writes::new(&semantic, name_only);
    writes.visit_program(program);
    let exported =
        super::ast_nav::default_export_object(program, bindings).map(|(object, _)| object.span);
    let invalid = writes.invalidated(exported);
    // Remove writes before possible mutations so an unrelated call cannot
    // take credit for invalidating the exported object.
    let mut lost = None;
    for cause in [Mutation::Write, Mutation::Call] {
        let count = bindings.len();
        for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
            if invalid.get(&symbol) == Some(&cause) {
                bindings.remove(scope.symbol_name(symbol));
            }
        }
        if lost.is_none()
            && bindings.len() != count
            && exported.is_some()
            && super::ast_nav::default_export_object(program, bindings).is_none()
        {
            lost = Some(cause);
        }
    }
    lost
}

struct Writes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    invalid: BTreeMap<SymbolId, Mutation>,
    pending: Vec<(Target, Mutation)>,
    aliases: BTreeMap<SymbolId, Vec<Target>>,
    name_only: bool,
}

pub(super) fn playwright_merges(program: &Program<'_>, wrappers: &[&Expression<'_>]) -> bool {
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let writes = Writes::new(&semantic, false);
    wrappers.iter().all(|callee| writes.merge_wrapper(callee))
}

impl<'s, 'a> Writes<'s, 'a> {
    fn new(semantic: &'s Semantic<'a>, name_only: bool) -> Self {
        Self {
            semantic,
            invalid: BTreeMap::new(),
            name_only,
            pending: Vec::new(),
            aliases: BTreeMap::new(),
        }
    }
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
            self.bind_pattern(&declaration.id, target);
        }
        walk::walk_variable_declarator(self, declaration);
    }

    // Rebinding a parameter does not mutate the caller's object. Oxc also
    // marks shorthand destructuring and loop binding writes on the reference.
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(reference) = id.reference_id.get() {
            let reference = self.semantic.scoping().get_reference(reference);
            if reference.is_write() {
                if let Some(symbol) = reference.symbol_id() {
                    self.invalid.insert(symbol, Mutation::Write);
                }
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
