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
pub(crate) fn exclude_written<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    filter_writes(program, bindings, false);
}

pub(super) fn filter_writes<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    name_only: bool,
) -> (Option<Mutation>, bool) {
    filter_bindings(program, bindings, name_only, None, |_, _| true)
}

// Even "workers" may be a profile name, so preserve the key selected by the caller.
pub(crate) fn exclude_written_profiles<'a>(
    member: &str,
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    filter_bindings(program, bindings, false, Some(member), |_, _| true);
}

pub(super) fn filter_bindings<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    name_only: bool,
    profile: Option<&str>,
    should_remove: impl Fn(&str, bool) -> bool,
) -> (Option<Mutation>, bool) {
    if bindings.is_empty()
        && !matches!(
            super::ast_nav::export_expression(program).map(Expression::get_inner_expression),
            Some(Expression::CallExpression(_))
        )
    {
        return (None, false);
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scope = semantic.scoping();
    let mut writes = Writes {
        semantic: &semantic,
        invalid: BTreeMap::new(),
        name_only,
        pending: Vec::new(),
        aliases: BTreeMap::new(),
        maps: Default::default(),
    };
    writes.visit_program(program);
    let exported =
        super::ast_nav::default_export_object(program, bindings).map(|(object, _)| object.span);
    writes.invalidate(profile);
    // A var redeclaration can replace an initializer without an assignment reference.
    for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
        if !scope.symbol_redeclarations(symbol).is_empty() {
            writes.invalid.insert(symbol, Mutation::Write);
        }
    }
    let opaque =
        super::ast_nav::export_value(program, bindings, |callee| writes.config_wrapper(callee))
            .is_some_and(|(_, uncertain)| uncertain);

    // Remove writes before possible mutations so an unrelated call cannot
    // take credit for invalidating the exported object.
    let mut lost = None;
    for cause in [Mutation::Write, Mutation::Call] {
        let count = bindings.len();
        for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
            let name = scope.symbol_name(symbol);
            if writes.invalid.get(&symbol) == Some(&cause)
                && should_remove(name, cause == Mutation::Write)
            {
                bindings.remove(name);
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
    (lost, opaque)
}

struct Writes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    invalid: BTreeMap<SymbolId, Mutation>,
    pending: Vec<(Target, Mutation)>,
    aliases: BTreeMap<SymbolId, Vec<Target>>,
    maps: std::collections::BTreeSet<(SymbolId, String)>,
    name_only: bool,
}

impl<'a> Visit<'a> for Writes<'_, '_> {
    fn visit_object_property_kind(&mut self, property: &oxc_ast::ast::ObjectPropertyKind<'a>) {
        if let oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) = property {
            self.profile_read(&spread.argument);
        }
        walk::walk_object_property_kind(self, property);
    }

    fn visit_array_expression(&mut self, array: &oxc_ast::ast::ArrayExpression<'a>) {
        for element in &array.elements {
            if let Some(expression) = element.as_expression() {
                self.profile_read(expression);
            }
        }
        walk::walk_array_expression(self, array);
    }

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
