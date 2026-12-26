//! The member expressions writes pass through, behind any TS wrapping.

use oxc_ast_visit::Visit;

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
pub(super) fn write_root_names(expression: &Expression<'_>, out: &mut Vec<String>) {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) => out.push(id.name.to_string()),
        Expression::StaticMemberExpression(member) => write_root_names(&member.object, out),
        Expression::ComputedMemberExpression(member) => write_root_names(&member.object, out),
        // A sequence evaluates to its final operand, so that operand alone
        // is what the expression passes. A conditional or logical selection
        // evaluates to either arm, so a write through it may target what
        // either one holds.
        Expression::SequenceExpression(sequence) => {
            if let Some(last) = sequence.expressions.last() {
                write_root_names(last, out);
            }
        }
        Expression::ConditionalExpression(conditional) => {
            write_root_names(&conditional.consequent, out);
            write_root_names(&conditional.alternate, out);
        }
        Expression::LogicalExpression(logical) => {
            write_root_names(&logical.left, out);
            write_root_names(&logical.right, out);
        }
        // A plain assignment evaluates to its right side, so a write through
        // its result targets what the right side holds.
        Expression::AssignmentExpression(assign)
            if assign.operator == oxc_ast::ast::AssignmentOperator::Assign =>
        {
            write_root_names(&assign.right, out);
        }
        _ => {}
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
impl Assigned {
    /// A name of the scope itself is not captured, so it is not kept.
    pub(super) fn read(&mut self, name: &str) {
        let scope = &mut self.scopes[self.current];
        if scope.deferred && !scope.names.contains(name) && !scope.reads.contains(name) {
            scope.reads.insert(name.to_owned());
        }
    }

    pub(super) fn visit_class_field(
        &mut self,
        decorators: &oxc_allocator::Vec<'_, oxc_ast::ast::Decorator<'_>>,
        key: &oxc_ast::ast::PropertyKey<'_>,
        annotation: Option<&oxc_ast::ast::TSTypeAnnotation<'_>>,
        is_static: bool,
        value: Option<&Expression<'_>>,
    ) {
        self.visit_decorators(decorators);
        self.visit_property_key(key);
        if let Some(annotation) = annotation {
            self.visit_ts_type_annotation(annotation);
        }
        self.visit_field_init(is_static, value);
    }

    fn visit_field_init(&mut self, is_static: bool, value: Option<&Expression<'_>>) {
        if let Some(value) = value {
            self.deferred_inits += usize::from(!is_static);
            self.visit_expression(value);
            self.deferred_inits -= usize::from(!is_static);
        }
    }
}
