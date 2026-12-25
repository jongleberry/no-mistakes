use super::scope_decls::{
    collect_block_lexicals, collect_hoisted_vars, register_lexical_var_decl,
    register_pattern_opaque, Scope,
};
use super::scope_walk::ScopeWalker;
use oxc_ast::ast::{
    ArrowFunctionExpression, BlockStatement, CallExpression, CatchClause, Class, ClassType,
    ForInStatement, ForOfStatement, ForStatement, ForStatementInit, Function, FunctionType,
    IdentifierReference, NewExpression, ObjectExpression, StaticBlock, SwitchStatement,
    VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

impl<'a> Visit<'a> for ScopeWalker<'a> {
    fn visit_identifier_reference(&mut self, ident: &IdentifierReference<'a>) {
        self.record_ident_ref(ident);
    }

    fn visit_object_expression(&mut self, obj: &ObjectExpression<'a>) {
        self.record_object(obj);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call(call);
    }

    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        self.record_new(new_expr);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let mut scope = Scope::new();
        collect_block_lexicals(&block.body, &mut scope, &mut self.const_decls);
        self.scopes.push(scope);
        for stmt in &block.body {
            self.visit_statement(stmt);
        }
        self.scopes.pop();
    }

    fn visit_function(&mut self, func: &Function<'a>, _flags: ScopeFlags) {
        let mut param_scope = Scope::new();
        if func.r#type == FunctionType::FunctionExpression {
            if let Some(id) = &func.id {
                param_scope.insert_opaque(id.name.as_str());
            }
        }
        param_scope.insert_opaque("arguments");
        self.scopes.push(param_scope);
        self.register_params(&func.params);
        self.visit_formal_parameters(&func.params);
        if let Some(body) = &func.body {
            self.walk_function_body(body);
        }
        self.scopes.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.scopes.push(Scope::new());
        self.register_params(&arrow.params);
        self.visit_formal_parameters(&arrow.params);
        if let Some(expr) = arrow.body.as_expression() {
            self.visit_expression(expr);
        } else if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &arrow.body {
            self.walk_function_body(body);
        }
        self.scopes.pop();
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        let mut scope = Scope::new();
        if let Some(ForStatementInit::VariableDeclaration(v)) = &stmt.init {
            if v.kind != VariableDeclarationKind::Var {
                register_lexical_var_decl(v, false, &mut scope, &mut self.const_decls);
            }
        }
        self.scopes.push(scope);
        walk::walk_for_statement(self, stmt);
        self.scopes.pop();
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.walk_for_left_loop(&stmt.left, |w| walk::walk_for_in_statement(w, stmt));
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.walk_for_left_loop(&stmt.left, |w| walk::walk_for_of_statement(w, stmt));
    }

    fn visit_catch_clause(&mut self, catch: &CatchClause<'a>) {
        let mut scope = Scope::new();
        if let Some(param) = &catch.param {
            register_pattern_opaque(&param.pattern, &mut scope);
        }
        self.scopes.push(scope);
        if let Some(param) = &catch.param {
            self.visit_catch_parameter(param);
        }
        self.visit_block_statement(&catch.body);
        self.scopes.pop();
    }

    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        self.visit_expression(&stmt.discriminant);
        let mut scope = Scope::new();
        for case in &stmt.cases {
            collect_block_lexicals(&case.consequent, &mut scope, &mut self.const_decls);
        }
        self.scopes.push(scope);
        for case in &stmt.cases {
            self.visit_switch_case(case);
        }
        self.scopes.pop();
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        for decorator in &class.decorators {
            self.visit_decorator(decorator);
        }
        if let Some(super_class) = class.heritage_expression() {
            self.visit_expression(super_class);
        }
        let pushed = (class.r#type == ClassType::ClassExpression)
            .then_some(class.id.as_ref())
            .flatten()
            .map(|id| {
                let mut s = Scope::new();
                s.insert_opaque(id.name.as_str());
                self.scopes.push(s);
            });
        self.visit_class_body(&class.body);
        if pushed.is_some() {
            self.scopes.pop();
        }
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        let mut scope = Scope::new();
        collect_hoisted_vars(&block.body, &mut scope);
        collect_block_lexicals(&block.body, &mut scope, &mut self.const_decls);
        self.scopes.push(scope);
        for stmt in &block.body {
            self.visit_statement(stmt);
        }
        self.scopes.pop();
    }
}
