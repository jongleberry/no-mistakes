use super::super::{assignments, resolve, ScopeVisitor};
use oxc_ast::ast::{self, AssignmentTarget};
use oxc_ast_visit::{walk, Visit};

impl<'a> ScopeVisitor<'a> {
    pub(in crate::embedded::walk) fn walk_assignment_expression_bindings(
        &mut self,
        assign: &oxc_ast::ast::AssignmentExpression<'a>,
    ) {
        if let AssignmentTarget::AssignmentTargetIdentifier(left) = &assign.left {
            if let ast::Expression::Identifier(right) =
                no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&assign.right)
            {
                if assign.operator == ast::AssignmentOperator::Assign && left.name == right.name {
                    walk::walk_assignment_expression(self, assign);
                    return;
                }
            }
        }
        // Any assigned executor value may be rebound through its new owner.
        let tracked_alias = matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
            && assign.operator == ast::AssignmentOperator::Assign
            && matches!(
                no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&assign.right),
                ast::Expression::Identifier(_)
            )
            && !self.receiver_origins(&assign.right).is_empty()
            && self.aggregate_all_origins(&assign.right).is_empty();
        let (alias_origins, opaque_reassignment) = self.collect_assignment_alias_origins(assign);
        if !tracked_alias {
            self.revoke_query_receiver(&assign.right);
        }
        let identity = self.assignment_builder_identity(assign);
        let (variants, variants_limit) =
            crate::embedded::forms_limit::capture(|| self.assigned_variants(assign));
        // Copying is a read, not a mutation: the right side of `options =
        // source` must not poison what the source holds, exactly as a
        // declaration copy is exempt.
        if matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
            && assign.operator == ast::AssignmentOperator::Assign
        {
            self.exempt_literal_read(&assign.right);
        }
        if matches!(
            assign.left,
            AssignmentTarget::ArrayAssignmentTarget(_)
                | AssignmentTarget::ObjectAssignmentTarget(_)
        ) {
            self.visit_expression(&assign.right);
            assignments::visit_target(self, &assign.left);
            self.note_assignment_domain_taint(assign);
            return;
        }
        let exemptions = self.builder_reference_exemptions.len();
        if matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
            && assign.operator == ast::AssignmentOperator::Assign
        {
            self.allow_builder_value(&assign.right);
        }
        if let Some(member) = assign
            .left
            .as_simple_assignment_target()
            .and_then(Self::write_member)
        {
            // Evaluate the reference once. The old value is still visible to
            // calls in the RHS until the assignment actually stores its result.
            let path = self.walk_write_reference(member);
            self.visit_expression(&assign.right);
            self.apply_member_write(member, path);
        } else {
            walk::walk_assignment_expression(self, assign);
        }
        self.builder_reference_exemptions.truncate(exemptions);
        self.note_assignment_fragment(assign);
        self.note_assignment_domain_taint(assign);
        if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assign.left {
            // The right side has run by here, so the store it computes is the
            // one the holder record publishes; publishing earlier would hand
            // the new classification to queries inside the right side itself.
            crate::embedded::walk::imported::args::holders::merge_assigned(
                self,
                ident.name.as_str(),
                &assign.right,
                assign.operator == ast::AssignmentOperator::Assign,
            );
            self.mark_dynamic(ident.name.as_str());
            self.set_variants(ident.name.as_str(), variants, variants_limit);
            self.set_builder_identity(ident.name.as_str(), identity);
            if let Some((scope_id, name)) = opaque_reassignment {
                self.mark_transaction_candidate(&name);
                self.revoke_binding_origin(scope_id, name);
            }
            // Keep all may-alias origins: a branch or later callback may
            // observe any prior assignment, including an opaque replacement.
            self.set_receiver_alias_origins(ident.name.as_str(), alias_origins);
            if assign.operator == ast::AssignmentOperator::Assign {
                self.initialize_detached_value(ident.name.as_str(), &assign.right, false);
                self.note_transaction_candidate(ident.name.as_str(), &assign.right);
            }
        } else if let Some(name) = self.assigned_name(&assign.left) {
            self.mark_dynamic(&name);
            self.set_variants(&name, variants, variants_limit);
        } else {
            resolve::functions::reassigned::for_each_assigned_name(&assign.left, &mut |name| {
                self.mark_dynamic(name);
            });
        }
    }

    fn collect_assignment_alias_origins(
        &self,
        assign: &ast::AssignmentExpression<'_>,
    ) -> (
        Vec<crate::embedded::walk::executors::Origin>,
        Option<(u32, String)>,
    ) {
        let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assign.left else {
            return (Vec::new(), None);
        };
        let mut opaque_reassignment = None;
        let mut origins = self.receiver_alias_origins(ident.name.as_str());
        let right_origins = self.receiver_origins(&assign.right);
        if self.executor_options.preserve_sql_receiver_identity
            && right_origins.is_empty()
            && !self.is_benign_receiver_reassignment(&assign.right)
        {
            let was_tracked = !origins.is_empty()
                || self
                    .binding(ident.name.as_str())
                    .is_some_and(|b| b.executor_alias == Some(true))
                || super::super::transaction_flow::scoped_transaction(
                    self,
                    ident.name.as_str(),
                    ident.span.start,
                )
                .is_some()
                || self.is_transaction_candidate_name(ident.name.as_str());
            if was_tracked {
                if let Some(scope_id) = self.capture_scope(ident.name.as_str()) {
                    let self_origin = crate::embedded::walk::executors::Origin::Binding(
                        scope_id,
                        ident.name.to_string(),
                    );
                    if !origins.contains(&self_origin) {
                        origins.push(self_origin);
                    }
                    opaque_reassignment = Some((scope_id, ident.name.to_string()));
                }
            }
        }
        for origin in right_origins {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
        (origins, opaque_reassignment)
    }

    fn is_benign_receiver_reassignment(&self, expr: &ast::Expression<'_>) -> bool {
        let unwrapped = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
        match unwrapped {
            ast::Expression::NullLiteral(_) => true,
            ast::Expression::Identifier(id) => {
                id.name == "undefined" && self.lookup("undefined").is_none()
            }
            ast::Expression::UnaryExpression(u) => u.operator == ast::UnaryOperator::Void,
            _ => {
                let inner = match unwrapped {
                    ast::Expression::AwaitExpression(a) => {
                        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&a.argument)
                    }
                    other => other,
                };
                let callee = match inner {
                    ast::Expression::CallExpression(c) => Some(&c.callee),
                    ast::Expression::NewExpression(n) => Some(&n.callee),
                    _ => None,
                };
                callee.is_some_and(|callee| {
                    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(callee) {
                        ast::Expression::Identifier(id) => {
                            self.scoped.factories.contains(id.name.as_str())
                                && self.binding(id.name.as_str()).is_none()
                        }
                        ast::Expression::StaticMemberExpression(member) => {
                            self.namespace_expression(&member.object)
                                && self
                                    .executor_options
                                    .executor_factory_names
                                    .iter()
                                    .any(|f| f == member.property.name.as_str())
                        }
                        _ => false,
                    }
                })
            }
        }
    }
}
