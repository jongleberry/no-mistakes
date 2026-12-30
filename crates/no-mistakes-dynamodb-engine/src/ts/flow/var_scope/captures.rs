use super::is_fresh_object_init;
use crate::flow_index::FlowIndex;
use oxc_ast::{
    ast::{
        ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BindingIdentifier,
        BindingPattern, Expression, ForInStatement, ForOfStatement, Function, IdentifierReference,
        PropertyDefinition, StaticBlock, StaticMemberExpression, UnaryExpression, UpdateExpression,
        VariableDeclaration, VariableDeclarator,
    },
    AstKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::FxHashSet;

pub(super) struct VarDeclarations<'a> {
    pub(super) flow: &'a mut FlowIndex,
    pub(super) names: Vec<String>,
    pub(super) may_capture: bool,
    pub(super) nested_depth: usize,
    pub(super) record_vars: bool,
    pub(super) safe_obj_reads: FxHashSet<u32>,
}

impl<'a> Visit<'a> for VarDeclarations<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        if matches!(kind, AstKind::IdentifierReference(id) if id.name == "eval") {
            self.flow.cursor_flow.has_eval = true;
            if self.nested_depth == 0 {
                self.may_capture = true;
            }
        }
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if self.nested_depth == 0 {
            let binding = self.flow.timers.binding_id(id.span.start);
            self.flow.cursor_flow.local_decls.insert(binding);
            if self.record_vars {
                self.flow.cursor_flow.prop_locals.insert(binding);
            }
        }
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if !self.safe_obj_reads.contains(&id.span.start) {
            if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                self.flow.cursor_flow.escaped_objects.insert(binding);
            }
        }
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(id) =
            super::super::super::literals::unwrap_ast(&member.object)
        {
            self.safe_obj_reads.insert(id.span.start);
        }
        walk::walk_static_member_expression(self, member);
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        match &decl.id {
            BindingPattern::ObjectPattern(_) => {
                if let Some(Expression::Identifier(id)) = decl
                    .init
                    .as_ref()
                    .map(super::super::super::literals::unwrap_ast)
                {
                    self.safe_obj_reads.insert(id.span.start);
                }
            }
            BindingPattern::BindingIdentifier(id) if self.nested_depth == 0 => {
                if let Some(init) = &decl.init {
                    if !is_fresh_object_init(self.flow, init) {
                        let binding = self.flow.timers.binding_id(id.span.start);
                        self.flow.cursor_flow.escaped_objects.insert(binding);
                    }
                }
            }
            _ => {}
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if self.record_vars && self.nested_depth == 0 && decl.kind.is_var() {
            for id in decl
                .declarations
                .iter()
                .flat_map(|var| var.id.get_binding_identifiers())
            {
                self.flow
                    .declare_function_var(id.name.as_str(), id.span.start as usize);
                self.names.push(id.name.to_string());
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.capture_target(&expr.left);
        if let Some(member) = expr.left.as_member_expression() {
            self.capture_member(member.object());
        } else if let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left {
            self.safe_obj_reads.insert(id.span.start);
            if !expr.operator.is_assign() || !is_fresh_object_init(self.flow, &expr.right) {
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.flow.cursor_flow.escaped_objects.insert(binding);
                }
            }
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if self.nested_depth > 0 {
            if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) =
                &expr.argument
            {
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.flow.cursor_flow.captured_writes.insert(binding);
                }
            } else if let Some(member) = expr.argument.as_member_expression() {
                self.capture_member(member.object());
            }
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator.is_delete() {
            if let Some(member) =
                super::super::super::literals::unwrap_ast(&expr.argument).as_member_expression()
            {
                self.capture_member(member.object());
            }
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.capture_for_left(&stmt.left);
        walk::walk_for_in_statement(self, stmt);
    }
    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.capture_for_left(&stmt.left);
        walk::walk_for_of_statement(self, stmt);
    }
    fn visit_property_definition(&mut self, prop: &PropertyDefinition<'a>) {
        self.visit_property_key(&prop.key);
        if let Some(value) = &prop.value {
            self.may_capture = true;
            self.nested_depth += 1;
            self.visit_expression(value);
            self.nested_depth -= 1;
        }
    }
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.may_capture = true;
        self.nested_depth += 1;
        walk::walk_function(self, function, flags);
        self.nested_depth -= 1;
    }
    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.may_capture = true;
        self.nested_depth += 1;
        walk::walk_arrow_function_expression(self, arrow);
        self.nested_depth -= 1;
    }
    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.may_capture = true;
        self.nested_depth += 1;
        walk::walk_static_block(self, block);
        self.nested_depth -= 1;
    }
}
