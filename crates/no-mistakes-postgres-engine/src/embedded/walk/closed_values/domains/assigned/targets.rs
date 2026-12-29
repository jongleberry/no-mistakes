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

use oxc_ast::ast::Expression;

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
            // A loop target is the assignment it is: its defaulted positions
            // supply their own object exactly as the assignment form's do.
            super::target_defaults::note_target_defaulted_shares(self, target);
        }
    }
}

impl Assigned {
    /// A parameter binds its pattern's names, and its defaulted positions
    /// share what their defaults supply exactly as a destructuring's do.
    pub(super) fn note_formal_parameter(&mut self, param: &oxc_ast::ast::FormalParameter<'_>) {
        self.bind(self.current, &param.pattern);
        super::defaulted::note_parameter_shares(self, param);
    }

    /// A rest parameter destructures the arguments array exactly as a
    /// catch binding destructures the thrown value: a defaulted position
    /// evaluates when the arguments run out, sharing its default's sources.
    pub(super) fn note_rest_parameter(&mut self, param: &oxc_ast::ast::FormalParameterRest<'_>) {
        self.bind(self.current, &param.rest.argument);
        super::defaulted::note_defaulted_shares(self, &param.rest.argument);
    }

    /// A catch binding is a destructuring exactly as a parameter is: its
    /// defaulted positions evaluate when the thrown value lacks them, so
    /// they share their defaults' sources the same way.
    pub(super) fn note_catch_parameter(&mut self, param: &oxc_ast::ast::CatchParameter<'_>) {
        self.bind(self.current, &param.pattern);
        super::defaulted::note_defaulted_shares(self, &param.pattern);
    }

    /// A declaration's name binds in the enclosing scope, so the escape scan
    /// can tell a declared — unproven — bare callee from an imported one.
    /// The binding runs before the walk enters the declaration's own scope,
    /// so the enclosing scope is the current one. An expression's name is
    /// visible only inside its own body, and binding it here would leak it
    /// to the siblings around it exactly as a declaration leaked outward.
    pub(super) fn bind_function_name(&mut self, function: &oxc_ast::ast::Function<'_>) {
        let Some(id) = &function.id else { return };
        // An expression's name is visible only inside its own body, so it
        // waits for the scope the walk is about to enter — the next one —
        // rather than leaking to the siblings around it.
        if function.r#type == oxc_ast::ast::FunctionType::FunctionExpression {
            self.pending_self_name = Some(id.name.to_string());
            return;
        }
        self.record_function(id.name.as_str(), function);
    }

    /// A class name binds exactly as a function declaration's does.
    pub(super) fn bind_class_name(&mut self, class: &oxc_ast::ast::Class<'_>) {
        let Some(id) = &class.id else { return };
        if class.r#type == oxc_ast::ast::ClassType::ClassExpression {
            self.pending_self_name = Some(id.name.to_string());
            return;
        }
        self.scopes[self.current].names.insert(id.name.to_string());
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
            let outer = self.deferred_inits;
            if !is_static {
                self.deferred_inits = self.scopes.len();
            }
            self.visit_expression(value);
            self.deferred_inits = outer;
        }
    }
}
