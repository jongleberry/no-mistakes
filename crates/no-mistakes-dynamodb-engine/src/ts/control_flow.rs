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
use super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, ObjectPropertyKind,
    VariableDeclarator,
};

impl FlowIndex {
    fn binding_source(&mut self, expr: &Expression<'_>) -> Option<usize> {
        let Expression::NewExpression(command) = unwrap_ast(expr) else {
            return unwrap_call_start(expr).map(|start| start as usize);
        };
        let Expression::ObjectExpression(input) = command.arguments.first()?.as_expression()?
        else {
            return None;
        };
        for entry in &input.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                continue;
            };
            if prop_key_name(&prop.key).as_deref() == Some("ExclusiveStartKey") {
                if let Expression::Identifier(id) = unwrap_ast(&prop.value) {
                    let key = command.span.start as usize;
                    self.calls.entry(key).or_default().cursor = Some(id.name.to_string());
                    return Some(key);
                }
            }
        }
        None
    }

    pub(super) fn declare_response(&mut self, decl: &VariableDeclarator<'_>) {
        let call = decl
            .init
            .as_ref()
            .and_then(|expr| self.binding_source(expr));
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
            if let Expression::Identifier(id) = unwrap_ast(&member.object) {
                if let Some(response) = self.response(id.name.as_str()) {
                    match member.property.name.as_str() {
                        "UnprocessedItems" | "UnprocessedKeys" => {
                            response.subset = Some(target.name.to_string())
                        }
                        "LastEvaluatedKey" => response.next = Some(target.name.to_string()),
                        _ => {}
                    }
                }
            }
        }
        // Overlay writes in conditional scopes so they cannot replace the binding on other paths.
        let binding = self.binding_source(value);
        self.bind(target.name.to_string(), binding);
    }
}
