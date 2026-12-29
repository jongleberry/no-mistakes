//! A validator may return its argument. Only link a result that a member
//! write actually targets, so ordinary reads cannot join independent holders.
use super::{unwrap_ts_wrappers, Assigned};
use oxc_ast::ast::Expression;

pub(super) struct ResultBinding {
    scope: usize,
    local: String,
    callee: String,
    argument: String,
}

impl Assigned {
    pub(super) fn note_call_result(&mut self, local: &str, init: &Expression<'_>) {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(init) else {
            return;
        };
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        for arg in &call.arguments {
            if let Some(Expression::Identifier(id)) = arg.as_expression().map(unwrap_ts_wrappers) {
                self.call_results.push(ResultBinding {
                    scope: self.current,
                    local: local.to_owned(),
                    callee: callee.name.to_string(),
                    argument: id.name.to_string(),
                });
            }
        }
    }

    pub(super) fn link_written_results(&mut self) {
        for result in std::mem::take(&mut self.call_results) {
            let ResultBinding {
                scope,
                local,
                callee,
                argument,
            } = result;
            // Locally declared functions already participate in escape analysis.
            if self.scopes[self.owner(scope, &local)]
                .mutated
                .contains(&local)
                && !self.scopes[self.owner(scope, &callee)]
                    .names
                    .contains(&callee)
            {
                self.pending_shares.push((scope, local, argument));
            }
        }
    }
}
