use super::ImportCollector;
use crate::fx::FxHashMap;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};

/// Opt-in facts collected for cross-module PostgreSQL held-client analysis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldClientFacts {
    pub enabled: bool,
    /// Links `(scope, binding_name)` of an immutable binding initialized directly
    /// by `new ...(...)` to `(new_expr.span.start, new_expr.span.end)`.
    pub binding_constructs: FxHashMap<(usize, String), (u32, u32)>,
}

impl ImportCollector {
    pub(super) fn note_held_client_binding(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let BindingPattern::BindingIdentifier(ident) = pattern else {
            return;
        };
        let Expression::NewExpression(new_expr) = unwrap_ts_wrappers(init) else {
            return;
        };
        let scope = self.current_lexical_scope_id();
        self.value_flow.held_client.binding_constructs.insert(
            (scope, ident.name.to_string()),
            (new_expr.span.start, new_expr.span.end),
        );
    }
}
