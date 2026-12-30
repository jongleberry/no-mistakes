use crate::flow_index::FlowIndex;
use oxc_ast::{
    ast::{
        ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BindingIdentifier,
        Expression, ForInStatement, ForOfStatement, ForStatementLeft, Function, FunctionBody,
        IdentifierReference, MemberExpression, Program, StaticBlock, UnaryExpression,
        UpdateExpression, VariableDeclaration,
    },
    AstKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

struct WriteTargets<'a> {
    timers: &'a crate::ts::delay::Timers,
    out: &'a mut rustc_hash::FxHashSet<u32>,
}

impl<'a> Visit<'a> for WriteTargets<'_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(binding) = self.timers.binding_at(id.span.start) {
            self.out.insert(binding);
        }
    }

    fn visit_expression(&mut self, _: &Expression<'a>) {}
    fn visit_member_expression(&mut self, _: &MemberExpression<'a>) {}
}

struct VarDeclarations<'a> {
    flow: &'a mut FlowIndex,
    names: Vec<String>,
    may_capture: bool,
    nested_depth: usize,
    record_vars: bool,
}

impl<'a> VarDeclarations<'_> {
    fn capture_target(&mut self, target: &AssignmentTarget<'_>) {
        if self.nested_depth > 0 {
            let mut writer = WriteTargets {
                timers: &self.flow.timers,
                out: &mut self.flow.cursor_flow.captured_writes,
            };
            writer.visit_assignment_target(target);
        }
    }

    fn capture_member(&mut self, object: &Expression<'_>) {
        if self.nested_depth > 0 {
            if let Expression::Identifier(id) = super::super::literals::unwrap_ast(object) {
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.flow.cursor_flow.captured_writes.insert(binding);
                }
            }
        }
    }

    fn capture_for_left(&mut self, left: &ForStatementLeft<'_>) {
        if let Some(target) = left.as_assignment_target() {
            self.capture_target(target);
        }
    }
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
        }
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
            }
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator.is_delete() {
            if let Some(member) =
                super::super::literals::unwrap_ast(&expr.argument).as_member_expression()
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

impl FlowIndex {
    pub(super) fn visit_response_declarations(&mut self, decl: &VariableDeclaration<'_>) {
        for item in &decl.declarations {
            self.visit_variable_declarator(item);
            self.declare_response(item, decl.kind.is_var());
        }
        self.remember_constants(decl);
    }

    pub(in crate::ts) fn declare_program_vars(&mut self, program: &Program<'_>) {
        let mut vars = VarDeclarations {
            flow: self,
            names: Vec::new(),
            may_capture: false,
            nested_depth: 0,
            record_vars: false,
        };
        walk::walk_program(&mut vars, program);
    }

    pub(super) fn declare_body_vars(&mut self, body: &FunctionBody<'_>) {
        let mut vars = VarDeclarations {
            flow: self,
            names: Vec::new(),
            may_capture: false,
            nested_depth: 0,
            record_vars: true,
        };
        walk::walk_function_body(&mut vars, body);
        if vars.may_capture {
            // Calls or awaits can invoke code that reassigns a captured var.
            for name in vars.names {
                if let Some(position) = self.request(&name).1 {
                    self.escaped_var_guards.insert(position);
                }
            }
        }
    }
}
