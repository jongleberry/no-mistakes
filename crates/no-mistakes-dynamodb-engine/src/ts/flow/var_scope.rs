mod captures;

use self::captures::VarDeclarations;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{FormalParameters, FunctionBody, Program, VariableDeclaration};
use oxc_ast_visit::{walk, Visit};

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
