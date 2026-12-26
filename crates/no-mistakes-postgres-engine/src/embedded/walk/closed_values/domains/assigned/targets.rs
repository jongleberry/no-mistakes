//! The member expressions writes pass through, behind any TS wrapping.

/// The member expression a simple assignment target writes through, behind
/// any TS wrapping.
pub(super) fn target_member<'b, 'a>(
    target: &'b oxc_ast::ast::SimpleAssignmentTarget<'a>,
) -> Option<&'b oxc_ast::ast::MemberExpression<'a>> {
    use oxc_ast::ast::SimpleAssignmentTarget as Target;
    let wrapped = match target {
        Target::AssignmentTargetIdentifier(_) => return None,
        Target::TSAsExpression(value) => Some(&value.expression),
        Target::TSSatisfiesExpression(value) => Some(&value.expression),
        Target::TSNonNullExpression(value) => Some(&value.expression),
        Target::TSTypeAssertion(value) => Some(&value.expression),
        _ => None,
    };
    match wrapped {
        Some(expression) => expression.get_inner_expression().as_member_expression(),
        None => target.as_member_expression(),
    }
}

use super::Assigned;
use oxc_ast::ast::{AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty};

impl Assigned {
    /// Every member-write root inside an assignment target, including the
    /// targets nested in destructuring patterns: `({ filter: options.filter }
    /// = ...)` writes the object behind `options` exactly as a direct member
    /// assignment does, so the capture scan records it the same way.
    pub(super) fn note_target_roots(&mut self, target: &AssignmentTarget<'_>) {
        if let Some(member) = target.as_simple_assignment_target().and_then(target_member) {
            self.note_member_write_root(member.object());
        }
        match target {
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        // An identifier property binds a plain name, never a
                        // member, so only property targets can write objects.
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(_) => {}
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(property) => {
                            self.note_maybe_default_roots(&property.binding);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    self.note_target_roots(&rest.target);
                }
            }
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for element in &array.elements {
                    if let Some(target) = element.as_assignment_target_maybe_default() {
                        self.note_maybe_default_roots(target);
                    }
                }
                if let Some(rest) = &array.rest {
                    self.note_target_roots(&rest.target);
                }
            }
            _ => {}
        }
    }

    fn note_maybe_default_roots(&mut self, target: &AssignmentTargetMaybeDefault<'_>) {
        match target {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => {
                self.note_target_roots(&default.binding);
            }
            _ => {
                if let Some(target) = target.as_assignment_target() {
                    self.note_target_roots(target);
                }
            }
        }
    }
}

use super::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// The root identifier a write through `expression` reaches, behind any
/// member chain and TS wrapping.
pub(super) fn write_root_name(expression: &Expression<'_>) -> Option<String> {
    let mut current = expression;
    loop {
        match unwrap_ts_wrappers(current) {
            Expression::Identifier(id) => return Some(id.name.to_string()),
            Expression::StaticMemberExpression(member) => current = &member.object,
            Expression::ComputedMemberExpression(member) => current = &member.object,
            _ => return None,
        }
    }
}

impl Assigned {
    /// Every local object an argument hands the callee: the root behind a
    /// member chain exactly as a bare argument, and every shared source an
    /// inline container stores — the object behind `{ options }` escapes
    /// through the call exactly as `options` itself does.
    fn argument_roots(expression: &Expression<'_>) -> Vec<String> {
        let mut roots = Vec::new();
        if let Some(root) = write_root_name(expression) {
            roots.push(root);
        }
        super::shares::collect_shared(expression, &mut roots);
        roots.sort();
        roots.dedup();
        roots
    }

    /// A call may mutate the objects it reaches exactly as an explicit member
    /// write does: a method call on the object itself, and the objects passed
    /// into it. For a member callee like `Object.assign` no local proof either
    /// way exists, so the escape is unconditional. A bare callee the file
    /// itself declares is unproven exactly as far — its body may mutate what
    /// it receives and no sharing edge connects its parameter to the argument
    /// — so the escape records against the callee, resolved once every
    /// declaration is known; an undeclared callee is an import, the helpers
    /// the analysis proves pure, and stays out of it. A constructor is the
    /// same kind of unproven bare callee: its body may mutate what it is
    /// given exactly as a function's may.
    pub(super) fn note_call_escapes(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[oxc_ast::ast::Argument<'_>],
    ) {
        if let Expression::Identifier(callee) = unwrap_ts_wrappers(callee) {
            for argument in arguments {
                if let Some(expression) = argument.as_expression() {
                    for root in Self::argument_roots(expression) {
                        self.pending_escapes
                            .push((self.current, root, callee.name.to_string()));
                    }
                }
            }
            return;
        }
        let object = match unwrap_ts_wrappers(callee) {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            Expression::ComputedMemberExpression(member) => Some(&member.object),
            _ => None,
        };
        let Some(object) = object else { return };
        self.note_member_write_root(object);
        for argument in arguments {
            if let Some(expression) = argument.as_expression() {
                for root in Self::argument_roots(expression) {
                    self.pending_mutations.push((self.current, root));
                }
            }
        }
    }
}

impl Assigned {
    /// A for-in or for-of loop target writes exactly as the assignment it
    /// is: a var declaration rebinds the function-scoped names, a target
    /// writes the pattern and every member root in it.
    pub(super) fn note_loop_target(&mut self, left: &oxc_ast::ast::ForStatementLeft<'_>) {
        use oxc_ast::ast::{ForStatementLeft, VariableDeclarationKind};
        if let ForStatementLeft::VariableDeclaration(declaration) = left {
            if declaration.kind == VariableDeclarationKind::Var {
                for declarator in &declaration.declarations {
                    self.write_pattern(&declarator.id);
                }
            }
        }
        if let Some(target) = left.as_assignment_target() {
            crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name(
                target,
                &mut |name| self.write(name),
            );
            self.note_target_roots(target);
        }
    }
}

impl Assigned {
    /// A declaration's name binds in the enclosing scope, so the escape scan
    /// can tell a declared — unproven — bare callee from an imported one.
    /// The walk enters the declaration's own scope first, so the binding
    /// lands in its parent.
    pub(super) fn bind_function_name(&mut self, function: &oxc_ast::ast::Function<'_>) {
        if let Some(id) = &function.id {
            self.bind_enclosing(id.name.as_str());
        }
    }

    /// A class name binds exactly as a function declaration's does.
    pub(super) fn bind_class_name(&mut self, class: &oxc_ast::ast::Class<'_>) {
        if let Some(id) = &class.id {
            self.bind_enclosing(id.name.as_str());
        }
    }
    fn bind_enclosing(&mut self, name: &str) {
        let parent = self.scopes[self.current].parent;
        self.scopes[parent].names.insert(name.to_string());
    }
}
