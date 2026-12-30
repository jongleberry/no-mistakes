use super::super::super::literals::unwrap_ast;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{AssignmentTarget, Expression, ForStatementLeft, IdentifierReference};
use oxc_syntax::operator::LogicalOperator;

pub(super) fn unwrap_items_fallback<'s, 'a>(mut expr: &'s Expression<'a>) -> &'s Expression<'a> {
    while let Expression::LogicalExpression(logical) = unwrap_ast(expr) {
        let is_fallback = matches!(
            logical.operator,
            LogicalOperator::Coalesce | LogicalOperator::Or
        ) && matches!(
            unwrap_ast(&logical.right),
            Expression::ArrayExpression(arr) if arr.elements.is_empty()
        );
        if !is_fallback {
            break;
        }
        expr = &logical.left;
    }
    expr
}

pub(super) fn items_member_ident<'s, 'a>(
    expr: &'s Expression<'a>,
) -> Option<&'s IdentifierReference<'a>> {
    let unwrapped = unwrap_ast(unwrap_items_fallback(expr));
    let member = match unwrapped {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        other => other.as_member_expression(),
    }?;
    if member.static_property_name().and_then(|s| s.as_str()) != Some("Items") {
        return None;
    }
    match unwrap_ast(member.object()) {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}

pub(super) fn find_receiver<'s, 'a>(expr: &'s Expression<'a>) -> Option<&'s Expression<'a>> {
    let call = match unwrap_ast(expr) {
        Expression::CallExpression(call) => call,
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::CallExpression(call) => call,
            _ => return None,
        },
        _ => return None,
    };
    let member = unwrap_ast(&call.callee).as_member_expression()?;
    matches!(
        member.static_property_name().and_then(|s| s.as_str()),
        Some("find" | "findLast")
    )
    .then(|| member.object())
}

pub(super) fn for_of_target_bindings(flow: &FlowIndex, left: &ForStatementLeft<'_>) -> Vec<u32> {
    let mut out = Vec::new();
    match left {
        ForStatementLeft::VariableDeclaration(decl) => {
            for id in decl
                .declarations
                .iter()
                .flat_map(|d| d.id.get_binding_identifiers())
            {
                let b = flow.timers.binding_id(id.span.start);
                if flow.cursor_flow.can_track(b) {
                    out.push(b);
                }
            }
        }
        other => {
            if let Some(AssignmentTarget::AssignmentTargetIdentifier(id)) =
                other.as_assignment_target()
            {
                if let Some(b) = flow.timers.binding_at(id.span.start) {
                    if flow.cursor_flow.can_track(b) {
                        out.push(b);
                    }
                }
            }
        }
    }
    out
}

impl FlowIndex {
    pub(super) fn items_source_calls(&self, expr: &Expression<'_>) -> Vec<usize> {
        if let Some(id) = items_member_ident(expr) {
            if let Some(binding) = self.timers.declaration(id) {
                if let Some(calls) = self
                    .cursor_flow
                    .keys
                    .get(&KeySlot::Prop(binding, "LastEvaluatedKey".to_owned()))
                {
                    if !calls.is_empty() {
                        return calls.clone();
                    }
                }
            }
            return match self.binding(id.name.as_str()) {
                Some(Binding::Call(call)) => vec![call],
                _ => Vec::new(),
            };
        }
        let Expression::Identifier(id) = unwrap_ast(unwrap_items_fallback(expr)) else {
            return Vec::new();
        };
        match self.binding(id.name.as_str()) {
            Some(Binding::SavedItems(call)) => vec![call],
            _ => Vec::new(),
        }
    }

    pub(super) fn find_item_calls(&self, expr: &Expression<'_>) -> Vec<usize> {
        find_receiver(expr).map_or_else(Vec::new, |obj| self.items_source_calls(obj))
    }

    pub(super) fn item_slot_calls(&self, expr: &Expression<'_>, pending: bool) -> Vec<usize> {
        let Expression::Identifier(id) = unwrap_ast(expr) else {
            return Vec::new();
        };
        let Some(binding) = self.timers.declaration(id) else {
            return Vec::new();
        };
        let slot = if pending {
            KeySlot::PendingItem(binding)
        } else {
            KeySlot::MatchedItem(binding)
        };
        self.cursor_flow
            .keys
            .get(&slot)
            .cloned()
            .unwrap_or_default()
    }

    pub(in crate::ts) fn record_for_of_items(
        &mut self,
        left: &ForStatementLeft<'_>,
        right: &Expression<'_>,
    ) {
        if !self.cursor_flow.live {
            return;
        }
        let calls = self.items_source_calls(right);
        if calls.is_empty() {
            return;
        }
        for binding in for_of_target_bindings(self, left) {
            self.cursor_flow
                .keys
                .insert(KeySlot::MatchedItem(binding), calls.clone());
        }
    }
}
