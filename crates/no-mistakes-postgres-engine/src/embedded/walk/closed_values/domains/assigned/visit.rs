use super::{unwrap_ts_wrappers, Assigned, Scope};
use crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name;
use oxc_ast::ast::{
    AccessorProperty, AssignmentExpression, Expression, ForInStatement, ForOfStatement,
    ForStatementLeft, PropertyDefinition, SimpleAssignmentTarget, UpdateExpression,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;

impl<'a> Visit<'a> for Assigned {
    fn enter_scope(&mut self, flags: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        let index = self.scopes.len();
        let (var, deferred) = if index == 0 {
            (0, false)
        } else {
            let parent = &self.scopes[self.current];
            (
                if flags.is_var() { index } else { parent.var },
                parent.deferred || flags.is_function(),
            )
        };
        self.scopes.push(Scope {
            parent: self.current,
            var,
            deferred,
            ..Scope::default()
        });
        self.current = index;
    }

    fn leave_scope(&mut self) {
        self.current = self.scopes[self.current].parent;
    }

    fn enter_node(&mut self, kind: AstKind<'a>) {
        // Record completion, so a projection's own map call cannot invalidate
        // its receiver. Static blocks and namespaces run at module evaluation;
        // function bodies and instance field initializers are deferred.
        if matches!(
            kind,
            AstKind::CallExpression(_)
                | AstKind::AwaitExpression(_)
                | AstKind::NewExpression(_)
                | AstKind::TaggedTemplateExpression(_)
        ) && !self.scopes[self.current].deferred
            && self.deferred_inits == 0
        {
            use oxc_span::GetSpan;
            self.effects.insert(kind.span().end);
        }
        let position = match kind {
            AstKind::CallExpression(call) => call.span.start,
            AstKind::IfStatement(branch) => branch.span.start,
            AstKind::SwitchStatement(switch) => switch.span.start,
            AstKind::FormalParameter(param) => return self.bind(self.current, &param.pattern),
            AstKind::FormalParameterRest(param) => {
                return self.bind(self.current, &param.rest.argument)
            }
            AstKind::IdentifierReference(ident) => {
                self.sites.insert(ident.span.start, self.current);
                return self.read(ident.name.as_str());
            }
            AstKind::CatchParameter(param) => return self.bind(self.current, &param.pattern),
            _ => return,
        };
        self.sites.insert(position, self.current);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        for_each_assigned_name(&assign.left, &mut |name| self.write(name));
        if let Some(member) = assign
            .left
            .as_simple_assignment_target()
            .and_then(target_member)
        {
            self.note_member_write_root(member.object());
        }
        walk::walk_assignment_expression(self, assign);
    }

    // `var` may be declared twice in one function, so an initializer writes the
    // same binding. `let` and `const` cannot repeat, so they only shadow.
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let var = declaration.kind == VariableDeclarationKind::Var;
        let owner = if var {
            self.scopes[self.current].var
        } else {
            self.current
        };
        for declarator in &declaration.declarations {
            self.bind(owner, &declarator.id);
            if var && declarator.init.is_some() {
                self.write_pattern(&declarator.id);
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        match &update.argument {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => self.write(id.name.as_str()),
            target => {
                if let Some(Expression::Identifier(id)) =
                    target.get_expression().map(unwrap_ts_wrappers)
                {
                    self.write(id.name.as_str());
                }
            }
        }
        if let Some(member) = target_member(&update.argument) {
            self.note_member_write_root(member.object());
        }
        walk::walk_update_expression(self, update);
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.loop_target(&statement.left);
        walk::walk_for_of_statement(self, statement);
    }

    fn visit_property_definition(&mut self, prop: &PropertyDefinition<'a>) {
        self.visit_decorators(&prop.decorators);
        self.visit_property_key(&prop.key);
        if let Some(annotation) = &prop.type_annotation {
            self.visit_ts_type_annotation(annotation);
        }
        self.visit_field_init(prop.r#static, prop.value.as_ref());
    }

    fn visit_accessor_property(&mut self, prop: &AccessorProperty<'a>) {
        self.visit_decorators(&prop.decorators);
        self.visit_property_key(&prop.key);
        if let Some(annotation) = &prop.type_annotation {
            self.visit_ts_type_annotation(annotation);
        }
        self.visit_field_init(prop.r#static, prop.value.as_ref());
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.loop_target(&statement.left);
        walk::walk_for_in_statement(self, statement);
    }
}

impl Assigned {
    /// A name of the scope itself is not captured, so it is not kept.
    fn read(&mut self, name: &str) {
        let scope = &mut self.scopes[self.current];
        if scope.deferred && !scope.names.contains(name) && !scope.reads.contains(name) {
            scope.reads.insert(name.to_owned());
        }
    }

    fn visit_field_init(&mut self, is_static: bool, value: Option<&Expression<'_>>) {
        if let Some(value) = value {
            self.deferred_inits += usize::from(!is_static);
            self.visit_expression(value);
            self.deferred_inits -= usize::from(!is_static);
        }
    }

    fn loop_target(&mut self, left: &ForStatementLeft<'_>) {
        if let ForStatementLeft::VariableDeclaration(declaration) = left {
            if declaration.kind == VariableDeclarationKind::Var {
                for declarator in &declaration.declarations {
                    self.write_pattern(&declarator.id);
                }
            }
        }
        if let Some(target) = left.as_assignment_target() {
            for_each_assigned_name(target, &mut |name| self.write(name));
        }
    }
}

/// The member expression a simple assignment target writes through, behind
/// any TS wrapping.
fn target_member<'b, 'a>(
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
