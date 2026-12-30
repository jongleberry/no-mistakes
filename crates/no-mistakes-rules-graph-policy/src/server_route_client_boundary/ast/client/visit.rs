use super::{binding_names, is_client_http_module, ClientHttpVisitor};
use oxc_ast::ast::{
    AssignmentExpression, CallExpression, Class, ClassType, ExportDefaultDeclaration,
    ForInStatement, ForOfStatement, ForStatement, FunctionType, ImportOrExportKind, Program,
    SwitchStatement, TSImportEqualsDeclaration, TSModuleReference, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

impl<'a> Visit<'a> for ClientHttpVisitor<'a> {
    fn visit_program(&mut self, program: &Program<'a>) {
        self.mark_lexical_declarations_shadowed(&program.body);
        walk::walk_program(self, program);
    }

    fn visit_import_declaration(&mut self, import: &oxc_ast::ast::ImportDeclaration<'a>) {
        let source = no_mistakes_core::ast::js_literal(&import.source);
        if is_client_http_module(&source) {
            if let Some(specifiers) = &import.specifiers {
                for specifier in specifiers {
                    self.add_client_import_specifier(&source, specifier);
                }
            }
        }
        walk::walk_import_declaration(self, import);
    }

    fn visit_ts_import_equals_declaration(&mut self, import: &TSImportEqualsDeclaration<'a>) {
        if import.import_kind == ImportOrExportKind::Value
            && matches!(
                &import.module_reference,
                TSModuleReference::ExternalModuleReference(reference)
                    if is_client_http_module(no_mistakes_core::ast::js_literal(&reference.expression).as_ref())
            )
            && !self.is_shadowed_name(import.id.name.as_str())
        {
            self.add_client_name(import.id.name.to_string());
        }
        walk::walk_ts_import_equals_declaration(self, import);
    }

    fn visit_variable_declaration(&mut self, declaration: &oxc_ast::ast::VariableDeclaration<'a>) {
        let previous_in_var_declaration = self.in_var_declaration;
        self.in_var_declaration = declaration.kind == VariableDeclarationKind::Var;
        self.requires.register(declaration);
        walk::walk_variable_declaration(self, declaration);
        self.in_var_declaration = previous_in_var_declaration;
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        self.note_reassignment(&assignment.left);
        if !assignment.operator.is_assign() {
            walk::walk_assignment_expression(self, assignment);
            return;
        }
        self.visit_assignment_target_reference_exprs(&assignment.left);
        self.visit_expression(&assignment.right);
        self.visit_assignment_target(&assignment.left);
        self.update_client_assignment(assignment);
    }

    fn visit_variable_declarator(&mut self, decl: &oxc_ast::ast::VariableDeclarator<'a>) {
        self.register_export_initializer(decl);
        walk::walk_variable_declarator(self, decl);
        if let Some(init) = decl.init.as_ref() {
            self.record_binding(decl, init);
            if self.client_factory_method_expr(init) {
                for name in binding_names(&decl.id) {
                    self.add_client_factory_callee_name(name);
                }
            } else if self.client_object_method_expr(init) {
                for name in binding_names(&decl.id) {
                    self.add_client_callee_name(name);
                }
            } else if self.client_expr(init) {
                self.add_client_bindings_from_pattern(&decl.id);
            } else {
                self.mark_binding_pattern_shadowed(&decl.id);
            }
        } else {
            self.mark_binding_pattern_shadowed(&decl.id);
        }
    }

    fn visit_function(&mut self, function: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        let declares_function_binding = matches!(
            function.r#type,
            FunctionType::FunctionDeclaration | FunctionType::TSDeclareFunction
        );
        if declares_function_binding {
            if let Some(id) = function.id.as_ref() {
                self.record_function(id.name.as_str(), function);
                self.shadow_name(id.name.to_string());
            }
        }
        self.enter_scope(true);
        if !declares_function_binding {
            if let Some(id) = function.id.as_ref() {
                self.shadow_name(id.name.to_string());
            }
        }
        self.mark_parameters_shadowed(&function.params);
        if let Some(body) = &function.body {
            self.mark_var_declarations_shadowed(&body.statements);
            self.mark_lexical_declarations_shadowed(&body.statements);
        }
        walk::walk_function(self, function, flags);
        self.leave_scope();
    }

    fn visit_arrow_function_expression(
        &mut self,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>,
    ) {
        self.enter_scope(true);
        self.mark_parameters_shadowed(&arrow.params);
        if let Some(statements) = no_mistakes_core::ast::arrow_function_body_statements(&arrow.body)
        {
            self.mark_var_declarations_shadowed(statements);
            self.mark_lexical_declarations_shadowed(statements);
        }
        self.walk_arrow(arrow);
        self.leave_scope();
    }

    fn visit_catch_clause(&mut self, catch_clause: &oxc_ast::ast::CatchClause<'a>) {
        self.enter_scope(false);
        if let Some(param) = &catch_clause.param {
            self.mark_binding_pattern_shadowed(&param.pattern);
        }
        walk::walk_catch_clause(self, catch_clause);
        self.leave_scope();
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if class.r#type == ClassType::ClassDeclaration {
            if let Some(id) = class.id.as_ref() {
                self.shadow_name(id.name.to_string());
            }
            walk::walk_class(self, class);
            return;
        }
        self.enter_scope(false);
        if let Some(id) = class.id.as_ref() {
            self.shadow_name(id.name.to_string());
        }
        walk::walk_class(self, class);
        self.leave_scope();
    }

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        self.enter_scope(false);
        self.mark_lexical_declarations_shadowed(&block.body);
        walk::walk_block_statement(self, block);
        self.leave_scope();
    }

    fn visit_switch_statement(&mut self, switch: &SwitchStatement<'a>) {
        self.visit_expression(&switch.discriminant);
        self.enter_scope(false);
        self.mark_switch_lexical_declarations_shadowed(&switch.cases);
        self.visit_switch_cases(&switch.cases);
        self.leave_scope();
    }

    fn visit_if_statement(&mut self, stmt: &oxc_ast::ast::IfStatement<'a>) {
        self.visit_branches(stmt);
    }

    fn visit_for_statement(&mut self, for_statement: &ForStatement<'a>) {
        self.visit_counted_loop(for_statement);
    }

    fn visit_while_statement(&mut self, stmt: &oxc_ast::ast::WhileStatement<'a>) {
        self.visit_expression(&stmt.test);
        self.visit_optional_body(&stmt.body, None);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.visit_iteration(&stmt.left, &stmt.right, &stmt.body);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.visit_iteration(&stmt.left, &stmt.right, &stmt.body);
    }

    fn visit_export_default_declaration(&mut self, decl: &ExportDefaultDeclaration<'a>) {
        self.record_default(decl);
        walk::walk_export_default_declaration(self, decl);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        self.walk_factory_body(body);
    }
}
