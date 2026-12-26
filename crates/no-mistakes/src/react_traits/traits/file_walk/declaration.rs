use crate::react_traits::analyze::components::ComponentDef;
use crate::react_traits::traits::{memo, props, suspense};
use oxc_ast::ast::Program;

use super::FileTraitHits;

pub(super) fn fill_declaration_traits(
    program: &Program<'_>,
    defs: &[ComponentDef],
    hits: &mut FileTraitHits,
) {
    for (index, def) in defs.iter().enumerate() {
        hits.has_props[index] = props::has_function_params(program, def.span);
        hits.uses_memo[index] |= memo::is_wrapped_in_memo(program, def);
        hits.uses_suspense_jsx[index] |= suspense::is_component_direct_lazy(program, def.span);
    }
}

pub(super) fn is_null(expr: &oxc_ast::ast::Expression<'_>) -> bool {
    matches!(
        expr.get_inner_expression(),
        oxc_ast::ast::Expression::NullLiteral(_)
    )
}

impl super::FileTraitVisitor<'_> {
    // ComponentDef uses the binding span for arrows and function expressions.
    pub(super) fn record_binding(
        &mut self,
        span: oxc_span::Span,
        init: Option<&oxc_ast::ast::Expression<'_>>,
    ) {
        if init
            .and_then(|expr| self.wrappers.render_span(expr))
            .is_some_and(|render| self.hits.null_only.contains(&render))
        {
            self.hits.null_only.insert(span);
        }
    }

    pub(super) fn containing_indices(&self, node: oxc_span::Span) -> Vec<usize> {
        self.spans
            .iter()
            .enumerate()
            .filter_map(|(i, span)| span.contains_inclusive(node).then_some(i))
            .collect()
    }
}
