use crate::flow_index::FlowIndex;
use oxc_ast::{
    ast::{ArrowFunctionExpression, Function, FunctionBody, StaticBlock, VariableDeclaration},
    AstKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

struct VarDeclarations<'a> {
    flow: &'a mut FlowIndex,
    names: Vec<String>,
    may_capture: bool,
}

impl<'a> Visit<'a> for VarDeclarations<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.may_capture |= matches!(kind, AstKind::IdentifierReference(id) if id.name == "eval");
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind.is_var() {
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

    fn visit_function(&mut self, _function: &Function<'a>, _flags: ScopeFlags) {
        self.may_capture = true;
    }

    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {
        self.may_capture = true;
    }

    fn visit_static_block(&mut self, _block: &StaticBlock<'a>) {
        self.may_capture = true;
    }
}

impl FlowIndex {
    pub(super) fn visit_response_declarations<'a>(&mut self, decl: &VariableDeclaration<'a>) {
        for item in &decl.declarations {
            self.visit_variable_declarator(item);
            self.declare_response(item, decl.kind.is_var());
        }
        self.remember_constants(decl);
    }

    pub(super) fn declare_body_vars(&mut self, body: &FunctionBody<'_>) {
        let mut vars = VarDeclarations {
            flow: self,
            names: Vec::new(),
            may_capture: false,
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
