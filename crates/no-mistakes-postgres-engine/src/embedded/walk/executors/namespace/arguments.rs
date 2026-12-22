use super::{super::ScopeVisitor, EscapeKind};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression};

const MEMBER_MUTATORS: &[(&str, &str)] = &[
    ("Object", "assign"),
    ("Object", "defineProperty"),
    ("Object", "defineProperties"),
    ("Object", "setPrototypeOf"),
    ("Reflect", "set"),
    ("Reflect", "defineProperty"),
    ("Reflect", "deleteProperty"),
    ("Reflect", "setPrototypeOf"),
];

impl ScopeVisitor<'_> {
    fn namespace_argument_escape(&self, callee: &Expression<'_>, index: usize) -> EscapeKind {
        if known_member_mutator(callee) {
            return if index == 0 {
                EscapeKind::MemberWrite
            } else {
                EscapeKind::Passed
            };
        }
        // `new Proxy(target, handler)` replaces the target even when `Proxy`
        // is an import. Other arguments keep the ordinary callee rule.
        match callee_name(callee) {
            Some("Proxy") if index == 0 => EscapeKind::MemberWrite,
            Some(name) if self.functions.declared_elsewhere(name) => EscapeKind::Passed,
            _ => EscapeKind::Exposed,
        }
    }

    pub(in crate::embedded::walk) fn revoke_namespace_arguments(
        &mut self,
        callee: &Expression<'_>,
        arguments: &[Argument<'_>],
        deferred_transactions: &[usize],
    ) {
        // An exact Function.bind receiver is copied, not handed to an opaque helper.
        if self.valid_query_bind(callee, arguments) {
            return;
        }
        for (index, argument) in arguments.iter().enumerate() {
            let expression = match argument {
                Argument::SpreadElement(spread) => Some(&spread.argument),
                _ => argument.as_expression(),
            };
            if let Some(expression) = expression {
                self.revoke_namespace_expression(
                    callee,
                    index,
                    expression,
                    deferred_transactions.contains(&index),
                );
            }
        }
    }

    pub(in crate::embedded::walk) fn revoke_namespace_expression(
        &mut self,
        callee: &Expression<'_>,
        index: usize,
        expression: &Expression<'_>,
        defer_transaction: bool,
    ) {
        if self.executor_options.track_transaction_helpers
            && !self.executor_options.inventory_executor_helpers
            && !defer_transaction
        {
            self.mutate_transaction_receiver(expression);
        }
        self.revoke_receiver(expression, self.namespace_argument_escape(callee, index));
    }
}

fn callee_name<'a>(callee: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(name) => Some(name.name.as_str()),
        _ => None,
    }
}

fn known_member_mutator(callee: &Expression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    let Expression::Identifier(object) = unwrap_ts_wrappers(&member.object) else {
        return false;
    };
    MEMBER_MUTATORS.iter().any(|(owner, property)| {
        object.name.as_str() == *owner && member.property.name.as_str() == *property
    })
}
