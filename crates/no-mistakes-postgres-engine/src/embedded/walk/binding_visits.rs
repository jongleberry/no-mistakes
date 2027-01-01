use super::{resolve, ScopeVisitor};
use oxc_ast::ast;
use oxc_ast_visit::walk;

impl<'a> ScopeVisitor<'a> {
    pub(super) fn walk_assignment_target_reference(
        &mut self,
        target: &ast::SimpleAssignmentTarget<'a>,
    ) {
        if let Some(member) = Self::write_member(target) {
            self.walk_builder_write_member(member);
        }
    }

    pub(super) fn write_member<'b>(
        target: &'b ast::SimpleAssignmentTarget<'a>,
    ) -> Option<&'b ast::MemberExpression<'a>> {
        let wrapped = match target {
            ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(_) => return None,
            ast::SimpleAssignmentTarget::TSAsExpression(value) => Some(&value.expression),
            ast::SimpleAssignmentTarget::TSSatisfiesExpression(value) => Some(&value.expression),
            ast::SimpleAssignmentTarget::TSNonNullExpression(value) => Some(&value.expression),
            ast::SimpleAssignmentTarget::TSTypeAssertion(value) => Some(&value.expression),
            _ => None,
        };
        match wrapped {
            Some(expression) => expression.get_inner_expression().as_member_expression(),
            None => target.as_member_expression(),
        }
    }

    pub(super) fn walk_unary_write_expression(&mut self, unary: &ast::UnaryExpression<'a>) {
        if unary.operator.is_delete() {
            if let Some(member) = unary.argument.get_inner_expression().as_member_expression() {
                self.walk_builder_write_member(member);
                return;
            }
        }
        walk::walk_unary_expression(self, unary);
    }

    fn walk_builder_write_member(&mut self, member: &ast::MemberExpression<'a>) {
        let path = self.walk_write_reference(member);
        self.apply_member_write(member, path, None);
    }

    pub(super) fn walk_write_reference(
        &mut self,
        member: &ast::MemberExpression<'a>,
    ) -> Option<(u32, Vec<String>)> {
        // A computed key or RHS can rebind the variable before the store.
        let path = (!self.executor_options.executor_type_names.is_empty())
            .then(|| self.parameter_path(member.object()))
            .flatten();
        match member {
            ast::MemberExpression::StaticMemberExpression(member) => {
                walk::walk_static_member_expression(self, member);
            }
            ast::MemberExpression::ComputedMemberExpression(member) => {
                walk::walk_computed_member_expression(self, member);
            }
            ast::MemberExpression::PrivateFieldExpression(member) => {
                walk::walk_private_field_expression(self, member);
            }
        }
        path
    }

    pub(super) fn walk_variable_declarator_bindings(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclarator<'a>,
    ) {
        // The exemption checkpoint belongs before every hook that may
        // register one: the spans are consumed by the initializer's own
        // walk inside this declarator, so nothing a hook records here may
        // outlive it — what survives scans every later reference forever.
        let literal_reads = self.literal_objects.read_spans.len();
        let member_reads = self.literal_objects.member_uses.len();
        super::imported::args::holders::note_visited_holder(self, declaration);
        super::stable_binds::remember_const(self, declaration);
        let tracked_closed = matches!(&declaration.id,ast::BindingPattern::BindingIdentifier(name) if self.literal_objects.closed.has(&self.scopes,name.name.as_str()));
        let init = declaration.init.as_ref();
        let forwarded = init
            .filter(|_| {
                self.declaring_plain_const
                    && matches!(declaration.id, ast::BindingPattern::BindingIdentifier(_))
            })
            .and_then(|init| self.forwarded_executor_wrapper(init));
        // Earlier declarators in this same statement are now initialized.
        self.remember_executor_choice(declaration);
        let executor = forwarded.is_some() || init.is_some_and(|init| self.proven_executor(init));
        let namespace = init.is_some_and(|init| self.namespace_expression(init));
        self.refresh_query_statement(declaration);
        self.refresh_builder_identity(declaration);
        let (variants, variants_limit) = crate::embedded::forms_limit::capture(|| {
            init.and_then(|init| self.recover_variants(init))
        });
        let exemptions = self.builder_reference_exemptions.len();
        if matches!(declaration.id, ast::BindingPattern::BindingIdentifier(_)) {
            if let Some(init) = &declaration.init {
                self.allow_builder_value(init);
            }
        }
        if self.declaring_const && tracked_closed {
            if let Some(init) = &declaration.init {
                self.exempt_closed_const_alias(init);
            }
        }
        let outer = self.enter_iife(declaration);
        let saved_plain = self.arm_plain_binding(declaration);
        self.record_forwarded_body(declaration, forwarded);
        let obj_guard = self.begin_const_object_exemption(declaration);
        let copied = self.walk_copied_options(declaration);
        super::imported::args::holders::finish_var_holder(self, declaration);
        self.end_const_object_exemption(obj_guard);
        self.restore_plain_binding(saved_plain);
        self.literal_objects.read_spans.truncate(literal_reads);
        self.literal_objects.member_uses.truncate(member_reads);
        self.builder_reference_exemptions.truncate(exemptions);
        self.initialize_variants(declaration, variants, variants_limit);
        self.initialize_executor_alias(declaration, executor, namespace);
        resolve::bind_query_property(declaration, self.declaring_const, self);
        self.initialize_detached_query(declaration, self.declaring_const);
        if self.executor_options.track_transaction_helpers {
            self.note_transaction_options(declaration, copied);
            self.note_transaction_candidates(declaration);
        }
        if let ast::BindingPattern::BindingIdentifier(name) = &declaration.id {
            let start = oxc_span::GetSpan::span(&declaration.id).start;
            self.bind_undeclared_declaration(name.name.as_str(), start);
            if let Some(init) = &declaration.init {
                self.refresh_builder_alias(name.name.as_str(), init);
                if declaration.type_annotation.is_none() {
                    self.bind_undeclared_alias(name.name.as_str(), init);
                }
                self.bind_receiver_alias(name.name.as_str(), init);
                if self.declaring_plain_const {
                    self.bind_aggregate_receivers(name.name.as_str(), start, init);
                }
            }
        }
        self.leave_iife(&declaration.id, outer);
    }
    pub(super) fn walk_update_binding(&mut self, expression: &oxc_ast::ast::UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) =
            &expression.argument
        {
            self.mark_dynamic(id.name.as_str());
            // ++/-- replaces what the binding held with a number, so the
            // value any holder recorded is unproven after it.
            self.literal_objects
                .invalidate_holder(&self.scopes, id.name.as_str());
        }
        walk::walk_update_expression(self, expression);
    }
}

mod assignment_walk;
mod benign_reassignment;
mod member_write;
mod query_key;

mod query_statement;
