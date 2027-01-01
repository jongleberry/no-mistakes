use super::assignment_targets::assignment_target_names;
use super::ResourceVisitor;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BlockStatement, CatchClause, Class,
    ExportDefaultDeclaration, ForInStatement, ForOfStatement, ForStatement, ForStatementInit,
    ForStatementLeft, Function, ImportDeclaration, MethodDefinition, ObjectMethodProperty,
    ObjectProperty, PropertyDefinition, SwitchStatement, TSModuleBlock, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for ResourceVisitor<'a> {
    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        self.register_import(import);
        walk::walk_import_declaration(self, import);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        for declarator in &declaration.declarations {
            self.visit_variable_declarator(declarator);
            self.bind_protobuf_root(declarator);
            if declaration.kind == VariableDeclarationKind::Const {
                self.bind_module_directory(declarator);
                self.bind_script_path(declarator);
                self.bind_file_base(declarator);
                if !self.file_bases.is_empty() {
                    self.bind_file_helper(declarator);
                }
            }
        }
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        self.visit_variable_declarator_impl(declarator);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.visit_scoped_function(
            function.id.as_ref().map(|id| id.name.to_string()),
            function,
            flags,
        );
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.visit_scoped_arrow(None, arrow);
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        self.visit_method_definition_impl(method);
    }

    fn visit_object_expression(&mut self, object: &oxc_ast::ast::ObjectExpression<'a>) {
        self.visit_object_expression_impl(object);
    }
    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        self.visit_object_property_impl(property);
    }
    fn visit_object_method_property(&mut self, property: &ObjectMethodProperty<'a>) {
        self.visit_object_method_property_impl(property);
    }

    fn visit_property_definition(&mut self, property: &PropertyDefinition<'a>) {
        self.visit_property_definition_impl(property);
    }

    fn visit_accessor_property(&mut self, property: &oxc_ast::ast::AccessorProperty<'a>) {
        // Decorators and computed keys execute at class definition, even
        // when no instance is constructed.
        walk::walk_decorators(self, &property.decorators);
        self.visit_property_key(&property.key);
        if let Some(annotation) = &property.type_annotation {
            self.visit_ts_type_annotation(annotation);
        }
        if let Some(value) = &property.value {
            self.visit_field_value(property.r#static, value);
        }
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if let Some(id) = class
            .id
            .as_ref()
            .filter(|_| self.function_stack.is_empty() && self.aggregate_stack.is_empty())
        {
            self.visit_default_class(id.name.to_string(), class);
        } else {
            walk::walk_class(self, class);
        }
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        self.visit_export_default_declaration_impl(export);
    }

    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        self.predeclare_statement_bindings(&body.statements);
        walk::walk_function_body(self, body);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.push_lexical_scope();
        self.predeclare_statement_bindings(&block.body);
        walk::walk_block_statement(self, block);
        self.pop_lexical_scope();
    }

    fn visit_ts_module_block(&mut self, block: &TSModuleBlock<'a>) {
        self.push_lexical_scope();
        self.function_binding_scopes.push(self.bindings.len() - 1);
        self.predeclare_statement_bindings(&block.body);
        self.predeclare_var_bindings_in_statements(&block.body);
        walk::walk_ts_module_block(self, block);
        self.function_binding_scopes.pop();
        self.pop_lexical_scope();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.push_lexical_scope();
        if let Some(parameter) = &clause.param {
            self.shadow_pattern(&parameter.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.pop_lexical_scope();
    }

    fn visit_switch_statement(&mut self, switch: &SwitchStatement<'a>) {
        self.push_lexical_scope();
        for case in &switch.cases {
            self.predeclare_statement_bindings(&case.consequent);
        }
        walk::walk_switch_statement(self, switch);
        self.pop_lexical_scope();
    }

    fn visit_for_statement(&mut self, statement: &ForStatement<'a>) {
        let declaration = match &statement.init {
            Some(ForStatementInit::VariableDeclaration(declaration)) => Some(declaration.as_ref()),
            _ => None,
        };
        self.push_loop_lexical_scope(declaration);
        walk::walk_for_statement(self, statement);
        self.pop_lexical_scope();
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        let declaration = match &statement.left {
            ForStatementLeft::VariableDeclaration(declaration) => Some(declaration.as_ref()),
            _ => None,
        };
        self.push_loop_lexical_scope(declaration);
        walk::walk_for_in_statement(self, statement);
        self.pop_lexical_scope();
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        let declaration = match &statement.left {
            ForStatementLeft::VariableDeclaration(declaration) => Some(declaration.as_ref()),
            _ => None,
        };
        self.push_loop_lexical_scope(declaration);
        walk::walk_for_of_statement(self, statement);
        self.pop_lexical_scope();
    }

    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.record_reader_reference(id.name.as_str(), id.span.start);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if !self.mock_candidate && call.arguments.len() == 1 {
            let method = call
                .callee
                .get_inner_expression()
                .as_member_expression()
                .and_then(|member| member.static_property_name())
                .and_then(|method| method.as_str());
            self.mock_candidate = matches!(method, Some("mock" | "doMock"));
        }
        self.record_import_meta_resolve(call);
        self.record_node_script(call);
        let start = self.read_arguments.len();
        self.record_call(call);
        walk::walk_call_expression(self, call);
        self.read_arguments.truncate(start);
    }

    fn visit_new_expression(&mut self, new: &oxc_ast::ast::NewExpression<'a>) {
        self.record_module_url(new);
        walk::walk_new_expression(self, new);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        for name in assignment_target_names(&assignment.left) {
            self.record_reader_reference(&name, assignment.span.start);
            self.invalidate_binding(&name);
        }
        walk::walk_assignment_expression(self, assignment);
    }
}
