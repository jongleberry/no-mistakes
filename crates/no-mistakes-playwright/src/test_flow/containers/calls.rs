use super::{CallExpression, Expression, References, SymbolId, LOCATORS};

const CALLBACK_COLLECTION_METHODS: &[&str] = &[
    "map",
    "flatMap",
    "forEach",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "some",
    "every",
    "reduce",
    "reduceRight",
    "sort",
    "toSorted",
];

pub(in crate::test_flow) fn is_collection_method(name: &str) -> bool {
    CALLBACK_COLLECTION_METHODS.contains(&name)
}

impl<'ast> References<'_, '_, 'ast> {
    pub(super) fn record_invocations(&mut self, call: &CallExpression<'ast>) {
        self.record_target(&call.callee);
        if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() {
            if is_collection_method(member.property.name.as_str()) {
                if let Some(callback) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                    self.record_target(callback);
                }
            }
        }
    }

    // Keep a mere value reference (e.g. Boolean(act)) distinct from a call.
    fn record_target(&mut self, target: &Expression<'ast>) {
        let mut expr = target.get_inner_expression();
        loop {
            expr = match expr {
                Expression::StaticMemberExpression(member) => member.object.get_inner_expression(),
                Expression::ComputedMemberExpression(member) => {
                    member.object.get_inner_expression()
                }
                Expression::ConditionalExpression(choice) => {
                    self.record_target(&choice.consequent);
                    choice.alternate.get_inner_expression()
                }
                Expression::LogicalExpression(choice) => {
                    self.record_target(&choice.left);
                    choice.right.get_inner_expression()
                }
                Expression::Identifier(id) => {
                    if let Some(symbol) = self
                        .syntax
                        .symbol(id)
                        .or_else(|| self.syntax.loop_head_symbol(id))
                    {
                        self.facts.references.invoked_bindings.push(symbol);
                    }
                    return;
                }
                _ => return,
            };
        }
    }

    pub(super) fn direct_locator_receiver(&self, call: &CallExpression<'ast>) -> Option<SymbolId> {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        if call.optional || member.optional || !LOCATORS.contains(&member.property.name.as_str()) {
            return None;
        }
        let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
            return None;
        };
        self.syntax.symbol(receiver)
    }
}
