use crate::control_flow_shared::has_any;

pub(super) fn post_filter(text: &str) -> bool {
    has_any(
        text,
        &[
            ".Items?.filter(",
            ".Items.filter(",
            "items.filter(",
            "rows.filter(",
        ],
    )
}

use super::const_scope::unwrap_call_start;
use super::literals::{prop_key_name, unwrap_ast, ObjectEntry, StaticExpr};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, VariableDeclarator,
};

impl FlowIndex {
    pub(super) fn saved_input(&mut self, start: u32, expr: &StaticExpr) {
        if let StaticExpr::Object { entries, .. } = expr {
            if entries.iter().any(
                |entry| matches!(entry, ObjectEntry::Prop(key, _) if key == "ExclusiveStartKey"),
            ) {
                self.calls.entry(start as usize).or_default().cursor = true;
            }
        }
    }

    pub(super) fn declare_response(&mut self, decl: &VariableDeclarator<'_>) {
        let call = decl
            .init
            .as_ref()
            .and_then(unwrap_call_start)
            .map(|s| s as usize);
        if let (BindingPattern::ObjectPattern(pattern), Some(key)) = (&decl.id, call) {
            for property in &pattern.properties {
                if let Some(field) = prop_key_name(&property.key) {
                    self.calls.entry(key).or_default().observe(&field);
                }
            }
        }
        let binding = if matches!(decl.id, BindingPattern::BindingIdentifier(_)) {
            call
        } else {
            None
        };
        for id in decl.id.get_binding_identifiers() {
            self.write(id.name.as_str());
            self.bind(id.name.to_string(), binding);
        }
    }

    pub(super) fn assign_response(&mut self, expr: &AssignmentExpression<'_>) {
        let AssignmentTarget::AssignmentTargetIdentifier(target) = &expr.left else {
            if let AssignmentTarget::StaticMemberExpression(member) = &expr.left {
                if let Expression::Identifier(id) = &member.object {
                    self.write(id.name.as_str());
                }
            }
            return;
        };
        self.write(target.name.as_str());
        let value = unwrap_ast(&expr.right);
        if let Expression::StaticMemberExpression(member) = value {
            if matches!(
                member.property.name.as_str(),
                "UnprocessedItems" | "UnprocessedKeys"
            ) {
                if let Expression::Identifier(id) = &member.object {
                    if let Some(response) = self.response(id.name.as_str()) {
                        response.subset = Some(target.name.to_string());
                    }
                }
            }
        }
        // Overlay writes in conditional scopes so they cannot replace the binding on other paths.
        self.bind(
            target.name.to_string(),
            unwrap_call_start(value).map(|s| s as usize),
        );
    }
}
