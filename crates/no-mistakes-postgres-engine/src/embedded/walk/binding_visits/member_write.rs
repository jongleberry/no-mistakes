use super::super::{closed_values, ScopeVisitor};
use super::query_key;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;

impl<'a> ScopeVisitor<'a> {
    pub(in crate::embedded::walk) fn apply_member_write(
        &mut self,
        member: &ast::MemberExpression<'a>,
        path: Option<(u32, Vec<String>)>,
        value: Option<&ast::Expression<'a>>,
    ) {
        self.poison_stable_member_write(member);
        closed_values::imported_record::poison_member_write(self, member);
        let object = match member {
            ast::MemberExpression::StaticMemberExpression(value) => Some(&value.object),
            ast::MemberExpression::ComputedMemberExpression(value) => Some(&value.object),
            ast::MemberExpression::PrivateFieldExpression(_) => None,
        };
        if let Some(ast::Expression::Identifier(id)) = object.map(unwrap_ts_wrappers) {
            self.invalidate_record_object(id.name.as_str());
            self.invalidate_inventory_object(id.name.as_str());
            // A member write replaces part of the object, so what a holder
            // recorded for it no longer describes the value at any use.
            self.literal_objects
                .poison_holder(&self.scopes, id.name.as_str());
        } else if let Some(root) = object.and_then(root_identifier) {
            // A write through a nested member reaches the object the root
            // holder recorded, so what it holds is unproven after it.
            self.literal_objects.poison_holder(&self.scopes, root);
        }
        if let Some(path) = path {
            self.revoke_parameter_property(path, member, value);
        }
        match member {
            ast::MemberExpression::StaticMemberExpression(value)
                if value.property.name == "query" =>
            {
                self.revoke_mutated_query_member(&value.object);
            }
            ast::MemberExpression::ComputedMemberExpression(value)
                if query_key::may_write_query(
                    &value.expression,
                    &self.executor_options.executor_names,
                ) =>
            {
                self.revoke_mutated_query_member(&value.object);
            }
            ast::MemberExpression::StaticMemberExpression(value)
                if self.executor_options.track_transaction_helpers
                    && matches!(value.property.name.as_str(), "commit" | "rollback") =>
            {
                self.mutate_transaction_receiver(&value.object);
            }
            ast::MemberExpression::ComputedMemberExpression(value)
                if self.executor_options.track_transaction_helpers
                    && query_key::may_write_boundary(&value.expression) =>
            {
                self.mutate_transaction_receiver(&value.object);
            }
            _ => {}
        }
    }
}

/// The identifier a chain of member reads starts from, if it starts from one.
fn root_identifier<'e>(mut expression: &'e ast::Expression<'e>) -> Option<&'e str> {
    loop {
        match unwrap_ts_wrappers(expression) {
            ast::Expression::Identifier(id) => return Some(id.name.as_str()),
            ast::Expression::StaticMemberExpression(member) => expression = &member.object,
            ast::Expression::ComputedMemberExpression(member) => expression = &member.object,
            _ => return None,
        }
    }
}
