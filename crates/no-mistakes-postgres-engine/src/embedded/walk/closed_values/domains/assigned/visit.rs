use super::{unwrap_ts_wrappers, Assigned, Scope};
use crate::embedded::walk::resolve::functions::reassigned::for_each_assigned_name;
use oxc_ast::ast::{
    AccessorProperty, AssignmentExpression, Expression, ForInStatement, ForOfStatement,
    PropertyDefinition, SimpleAssignmentTarget, UpdateExpression, VariableDeclaration,
    VariableDeclarationKind,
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
        // The first scope entered after a named expression's visit is its own.
        if let Some(name) = self.pending_self_name.take() {
            self.scopes[index].names.insert(name);
        }
        self.current = index;
    }

    fn leave_scope(&mut self) {
        self.current = self.scopes[self.current].parent;
    }

    fn enter_node(&mut self, kind: AstKind<'a>) {
        if kind.is_iteration_statement() {
            self.loops.enter(kind, self.scopes.len());
        }
        self.note_effect(kind);
        let position = match kind {
            AstKind::CallExpression(call) => call.span.start,
            AstKind::NewExpression(expression) => expression.span.start,
            AstKind::IfStatement(branch) => branch.span.start,
            AstKind::SwitchStatement(switch) => switch.span.start,
            AstKind::FormalParameter(param) => return self.note_formal_parameter(param),
            AstKind::FormalParameterRest(param) => return self.note_rest_parameter(param),
            AstKind::IdentifierReference(ident) => {
                self.record_identifier(ident.span.start);
                return self.read(ident.name.as_str());
            }
            AstKind::CatchParameter(param) => return self.note_catch_parameter(param),
            _ => return,
        };
        self.sites.insert(position, self.current);
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        if kind.is_iteration_statement() {
            self.loops.leave();
        }
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        for_each_assigned_name(&assign.left, &mut |name| {
            self.write(name);
            self.note_capture_mutation_name(name);
        });
        self.note_assignment_share(assign);
        if let Some(member) = assign
            .left
            .as_simple_assignment_target()
            .and_then(super::targets::target_member)
        {
            if self.loops.current.is_none() {
                self.fragments
                    .straight_line
                    .insert(assign.span.start, self.current);
            }
            self.note_member_write_root(member.object());
        }
        self.note_target_roots(&assign.left);
        walk::walk_assignment_expression(self, assign);
    }

    // Repeated var declarations can write the same binding.
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let var = declaration.kind == VariableDeclarationKind::Var;
        let owner = if var {
            self.scopes[self.current].var
        } else {
            self.current
        };
        for declarator in &declaration.declarations {
            self.bind(owner, &declarator.id);
            self.fragments.declaration(owner, declarator);
            self.note_iterable_declaration(declarator);
            if var && declarator.init.is_some() {
                self.write_pattern(&declarator.id);
            }
            self.note_declaration_shares(declarator);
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
        if let Some(member) = super::targets::target_member(&update.argument) {
            self.note_member_write_root(member.object());
        }
        walk::walk_update_expression(self, update);
    }

    fn visit_unary_expression(&mut self, unary: &oxc_ast::ast::UnaryExpression<'a>) {
        // Deleting a property mutates its receiver too.
        if unary.operator.is_delete() {
            self.note_member_write_root(&unary.argument);
        }
        walk::walk_unary_expression(self, unary);
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.note_loop_target(&statement.left);
        self.note_iterable_shares(&statement.left, &statement.right);
        walk::walk_for_of_statement(self, statement);
    }

    fn visit_property_definition(&mut self, prop: &PropertyDefinition<'a>) {
        self.visit_class_field(
            &prop.decorators,
            &prop.key,
            prop.type_annotation.as_deref(),
            prop.r#static,
            prop.value.as_ref(),
        );
    }

    fn visit_accessor_property(&mut self, prop: &AccessorProperty<'a>) {
        self.visit_class_field(
            &prop.decorators,
            &prop.key,
            prop.type_annotation.as_deref(),
            prop.r#static,
            prop.value.as_ref(),
        );
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.note_loop_target(&statement.left);
        walk::walk_for_in_statement(self, statement);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        self.note_call_escapes(&call.callee, &call.arguments, call.span.end);
        if let oxc_ast::ast::Expression::StaticMemberExpression(member) =
            unwrap_ts_wrappers(&call.callee)
        {
            if member.property.name.as_str() == "append" {
                self.note_capture_mutation_root(&member.object);
            }
        }
        for argument in &call.arguments {
            if let Some(expression) = argument.as_expression() {
                self.note_capture_mutation_root(expression);
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, expression: &oxc_ast::ast::NewExpression<'a>) {
        self.note_call_escapes(
            &expression.callee,
            &expression.arguments,
            expression.span.end,
        );
        walk::walk_new_expression(self, expression);
    }

    fn visit_tagged_template_expression(
        &mut self,
        template: &oxc_ast::ast::TaggedTemplateExpression<'a>,
    ) {
        let expressions: Vec<&Expression<'_>> = template.quasi.expressions.iter().collect();
        self.note_tag_escapes(&template.tag, &expressions, template.span.end);
        walk::walk_tagged_template_expression(self, template);
    }

    fn visit_function(&mut self, function: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        self.bind_function_name(function);
        walk::walk_function(self, function, flags);
        // Discard a pending name if the walk entered no scope.
        self.pending_self_name = None;
    }

    fn visit_class(&mut self, class: &oxc_ast::ast::Class<'a>) {
        self.bind_class_name(class);
        walk::walk_class(self, class);
        self.pending_self_name = None;
    }
}
