mod captures;
mod safe_reads;

use self::captures::VarDeclarations;
use super::super::{const_scope::unwrap_call_start, literals::unwrap_ast};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    AssignmentTarget, Expression, ForStatementLeft, FormalParameters, FunctionBody,
    IdentifierReference, MemberExpression, Program, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use rustc_hash::FxHashSet;

pub(super) struct WriteTargets<'a> {
    pub(super) timers: &'a crate::ts::delay::Timers,
    pub(super) out: &'a mut FxHashSet<u32>,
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

pub(super) fn is_fresh_object_init(flow: &FlowIndex, expr: &Expression<'_>) -> bool {
    let val = unwrap_ast(expr);
    matches!(
        val,
        Expression::ObjectExpression(_) | Expression::NullLiteral(_)
    ) || unwrap_call_start(val).is_some()
        || matches!(val, Expression::Identifier(id) if flow.timers.global_undefined(id))
}

impl VarDeclarations<'_> {
    pub(super) fn capture_target(&mut self, target: &AssignmentTarget<'_>) {
        if self.nested_depth > 0 {
            let mut writer = WriteTargets {
                timers: &self.flow.timers,
                out: &mut self.flow.cursor_flow.captured_writes,
            };
            writer.visit_assignment_target(target);
        }
    }

    pub(super) fn capture_member(&mut self, object: &Expression<'_>) {
        if self.nested_depth > 0 {
            let mut cur = unwrap_ast(object);
            while let Some(member) = cur.as_member_expression() {
                cur = unwrap_ast(member.object());
            }
            if let Expression::Identifier(id) = cur {
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.flow.cursor_flow.captured_writes.insert(binding);
                }
            }
        }
    }

    pub(super) fn capture_for_left(&mut self, left: &ForStatementLeft<'_>) {
        if let Some(target) = left.as_assignment_target() {
            self.capture_target(target);
        }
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

    pub(in crate::ts::flow) fn declare_param_captures(&mut self, params: &FormalParameters<'_>) {
        let mut vars = VarDeclarations {
            flow: self,
            names: Vec::new(),
            may_capture: false,
            nested_depth: 0,
            record_vars: false,
            safe_obj_reads: FxHashSet::default(),
        };
        walk::walk_formal_parameters(&mut vars, params);
    }

    pub(in crate::ts) fn declare_program_vars(&mut self, program: &Program<'_>) {
        let mut vars = VarDeclarations {
            flow: self,
            names: Vec::new(),
            may_capture: false,
            nested_depth: 0,
            record_vars: false,
            safe_obj_reads: FxHashSet::default(),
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
            safe_obj_reads: FxHashSet::default(),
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
