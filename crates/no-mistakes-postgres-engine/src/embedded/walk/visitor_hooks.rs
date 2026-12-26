use super::{imported, resolve, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;
use oxc_ast_visit::walk;

impl<'a> ScopeVisitor<'a> {
    pub(super) fn walk_variable_declaration_bindings(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclaration<'a>,
    ) {
        let previous = self.declaring_const;
        let previous_plain = self.declaring_plain_const;
        let previous_var = self.declaring_var;
        self.declaring_var = declaration.kind == ast::VariableDeclarationKind::Var;
        self.declaring_plain_const = declaration.kind == ast::VariableDeclarationKind::Const;
        self.declaring_const = declaration.kind == ast::VariableDeclarationKind::Const
            || (self.executor_options.track_transaction_helpers
                && matches!(
                    declaration.kind,
                    ast::VariableDeclarationKind::Using | ast::VariableDeclarationKind::AwaitUsing
                ));
        for declarator in &declaration.declarations {
            if let Some(init) = &declarator.init {
                // A mutable alias or mixed const result can expose `.query`.
                let tracked_alias =
                    matches!(declarator.id, ast::BindingPattern::BindingIdentifier(_))
                        && matches!(unwrap_ts_wrappers(init), ast::Expression::Identifier(_))
                        && !self.receiver_origins(init).is_empty()
                        && self.aggregate_all_origins(init).is_empty();
                let copied_query = !crate::executor_detachment::executor_bindings(
                    &declarator.id,
                    &self.executor_options.executor_names,
                )
                .is_empty()
                    && self.detached_query_receiver(init);
                if !copied_query
                    && ((!tracked_alias && !self.declaring_const)
                        || (self.stable_executor_category(init).is_none()
                            && self.relative_executor_proof(init).is_none()
                            && !tracked_alias))
                {
                    self.revoke_query_receiver(init);
                }
            }
        }
        resolve::initialize_vars(declaration, self);
        let previous_choice = self.member_query_proof.immutable_choice;
        self.member_query_proof.immutable_choice = matches!(
            declaration.kind,
            ast::VariableDeclarationKind::Const
                | ast::VariableDeclarationKind::Using
                | ast::VariableDeclarationKind::AwaitUsing
        );
        walk::walk_variable_declaration(self, declaration);
        self.member_query_proof.immutable_choice = previous_choice;
        self.declaring_const = previous;
        self.declaring_var = previous_var;
        self.declaring_plain_const = previous_plain;
    }

    pub(super) fn walk_closed_call(&mut self, call: &ast::CallExpression<'a>) {
        for argument in &call.arguments {
            if let Some(ast::Expression::Identifier(id)) =
                argument.as_expression().map(unwrap_ts_wrappers)
            {
                self.invalidate_record_object(id.name.as_str());
            }
        }
        let reads = self.literal_objects.read_spans.len();
        self.exempt_closed_assertion(call);
        self.immediate_callee(call);
        self.visit_finite_call(call);
        self.literal_objects.read_spans.truncate(reads);
    }

    pub(super) fn walk_classic_for_scope(&mut self, statement: &ast::ForStatement<'a>) {
        resolve::enter_classic_for(statement, self);
        if let Some(init) = &statement.init {
            self.member_query_proof
                .loop_inputs
                .insert(statement.span.start, oxc_span::GetSpan::span(init));
        }
        self.with_append_loop(statement.span.start, |visitor| {
            walk::walk_for_statement(visitor, statement);
        });
        resolve::leave_classic_for(statement, self);
    }
    pub(super) fn walk_closed_await(&mut self, awaited: &ast::AwaitExpression<'a>) {
        if self.executor_options.track_transaction_helpers
            || self.executor_options.track_lookup_key_bindings
        {
            if let ast::Expression::CallExpression(call) = unwrap_ts_wrappers(&awaited.argument) {
                self.awaited_lock_helper_calls.insert(call.span.start);
            }
        }
        walk::walk_await_expression(self, awaited);
    }
    pub(super) fn walk_closed_new(&mut self, expression: &ast::NewExpression<'a>) {
        let thrown = std::mem::replace(&mut self.member_query_proof.in_thrown_new, false);
        let reads = self.literal_objects.read_spans.len();
        let members = self.literal_objects.member_uses.len();
        self.exempt_closed_set_input(expression);
        walk::walk_new_expression(self, expression);
        self.literal_objects.read_spans.truncate(reads);
        self.literal_objects.member_uses.truncate(members);
        if !thrown {
            self.revoke_namespace_arguments(&expression.callee, &expression.arguments, &[]);
        }
    }
    pub(super) fn walk_runtime_export(&mut self, declaration: &ast::ExportNamedDeclaration<'a>) {
        super::closed_values::imported_record::walk_runtime_export(self, declaration);
    }
    pub(super) fn walk_executor_identifier(&mut self, id: &ast::IdentifierReference<'a>) {
        self.note_forwarded_function_reference(id);
        self.note_preproof_reference(id);
        self.note_executor_identifier(id);
        self.poison_literal_reference(id);
        if self.executor_options.track_transaction_helpers {
            self.poison_transaction_options(id);
            self.note_caller_transaction_escape(id);
        }
        self.escape_builder_reference(id);
    }
    pub(super) fn walk_executor_expression(&mut self, expression: &ast::Expression<'a>) {
        self.note_executor_member(expression);
        self.revoke_aggregate_values(expression);
        walk::walk_expression(self, expression);
    }
    pub(super) fn walk_computed_member(&mut self, member: &ast::ComputedMemberExpression<'a>) {
        let members = self.literal_objects.member_uses.len();
        self.use_closed_computed_member(member);
        let reads = self.literal_objects.read_spans.len();
        self.exempt_literal_read(&member.object);
        let key = matches!(unwrap_ts_wrappers(&member.expression), ast::Expression::StringLiteral(name) if matches!(name.value.as_str(), Some("text" | "sql" | "values")));
        self.with_builder_receiver(&member.object, key, |v| {
            walk::walk_computed_member_expression(v, member);
        });
        self.literal_objects.read_spans.truncate(reads);
        self.literal_objects.member_uses.truncate(members);
    }

    pub(super) fn walk_program_scope(&mut self, program: &ast::Program<'a>) {
        self.push_scope();
        self.note_closed_imports(program);
        self.collect_domains(program);
        resolve::hoist_vars(&program.body, self);
        resolve::record_statements(&program.body, self);
        walk::walk_program(self, program);
        if !self.head_calls_only {
            imported::constants::snapshot_exports(self, program);
        }
        self.pop_scope();
    }
    pub(super) fn walk_literal_member(&mut self, member: &ast::StaticMemberExpression<'a>) {
        let members = self.literal_objects.member_uses.len();
        self.use_closed_static_member(member);
        let reads = self.literal_objects.read_spans.len();
        self.exempt_literal_read(&member.object);
        let key = matches!(member.property.name.as_str(), "text" | "sql" | "values");
        self.with_builder_receiver(&member.object, key, |v| {
            walk::walk_static_member_expression(v, member);
        });
        self.literal_objects.read_spans.truncate(reads);
        self.literal_objects.member_uses.truncate(members);
    }
    pub(super) fn walk_update_binding(&mut self, expression: &oxc_ast::ast::UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) =
            &expression.argument
        {
            self.mark_dynamic(id.name.as_str());
        }
        walk::walk_update_expression(self, expression);
    }
    pub(super) fn walk_for_of_scope(&mut self, statement: &oxc_ast::ast::ForOfStatement<'a>) {
        let right = unwrap_ts_wrappers(&statement.right);
        let runtime_length = self.executor_options.track_runtime_loop_appends
            && matches!(right, ast::Expression::Identifier(identifier)
            if self.lookup(identifier.name.as_str()).is_some_and(|binding| !binding.initialized));
        self.push_scope();
        if runtime_length {
            self.call_fragment_state
                .runtime_for_of_scopes
                .push((self.scopes.len() - 1, self.loop_depth));
        }
        resolve::bind_for_statement_left(&statement.left, self);
        self.bind_domain_loop(statement);
        self.member_query_proof.loop_inputs.insert(
            statement.span.start,
            oxc_span::GetSpan::span(&statement.right),
        );
        self.with_append_loop(statement.span.start, |visitor| {
            walk::walk_for_of_statement(visitor, statement);
        });
        if runtime_length {
            self.call_fragment_state.runtime_for_of_scopes.pop();
        }
        self.pop_scope();
    }
}
