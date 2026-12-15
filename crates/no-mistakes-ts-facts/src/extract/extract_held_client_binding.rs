use super::extract_held_client_branch::{clear_name, invalidate_key};
use super::extract_held_client_destructure::ProjectedBinding;
use super::extract_held_client_destructure_writes::written_identifiers;
use super::extract_held_client_flow::Flow;
use super::extract_held_client_helpers::awaited_connect_span;
use super::extract_held_client_hold::{flush, Hold};
use oxc_ast::ast::Expression;

impl Flow<'_> {
    pub(super) fn bind_projections(
        &mut self,
        active: &mut Vec<Hold>,
        projections: Vec<ProjectedBinding<'_>>,
        start: u32,
    ) {
        let prior = (projections.len() > 1).then(|| active.clone());
        for projection in projections {
            self.bind_inner(
                active,
                &projection.name,
                projection.init,
                start,
                prior.as_deref(),
            );
        }
    }

    pub(super) fn bind(
        &mut self,
        active: &mut Vec<Hold>,
        name: &str,
        init: Option<&Expression<'_>>,
        start: u32,
    ) {
        self.bind_inner(active, name, init, start, None);
    }

    fn bind_inner(
        &mut self,
        active: &mut Vec<Hold>,
        name: &str,
        init: Option<&Expression<'_>>,
        start: u32,
        prior: Option<&[Hold]>,
    ) {
        // Rebinding changes which names can release a checkout, never its lifetime.
        let source = init.map(crate::syntax_helpers::unwrap_ts_wrappers);
        let source_name = match source {
            Some(Expression::Identifier(id)) => Some(id.name.as_str()),
            _ => None,
        };
        for (index, hold) in active.iter_mut().enumerate() {
            let alias = source_name.is_some_and(|source| {
                let names = match prior {
                    Some(holds) => holds
                        .get(index)
                        .map_or(&[][..], |prior| prior.names.as_slice()),
                    None => hold.names.as_slice(),
                };
                names.iter().any(|n| n == source)
            });
            if alias == hold.names.iter().any(|n| n == name) {
                continue;
            }
            flush(std::slice::from_mut(hold), self.owner, self.out);
            hold.names.retain(|n| n != name);
            if alias {
                hold.names.push(name.to_owned());
            }
        }
        clear_name(active, name);
        invalidate_key(active, name);
        *self.write_counts.entry(name.to_owned()).or_insert(0) += 1;
        let Some(init) = init else { return };
        if let Some((connect_call_start, connect_call_end)) = awaited_connect_span(init) {
            active.push(Hold {
                names: vec![name.to_owned()],
                hidden: Vec::new(),
                conditional: Vec::new(),
                connect_call_start,
                connect_call_end,
                start: connect_call_end,
                end: start,
            });
        }
    }
}

#[cfg(test)]
#[path = "extract_held_client_binding_tests.rs"]
mod binding_tests;

// Writes hide inside evaluated expressions beyond direct bindings: update
// expressions, nested assignments, initializer subexpressions. Invalidate
// every one so a stale predicate can never credit the wrong alias.
pub(super) fn invalidate_expression_writes(
    write_counts: &mut crate::fx::FxHashMap<String, u32>,
    active: &mut [Hold],
    expression: &Expression<'_>,
) {
    for name in written_identifiers(expression) {
        clear_name(active, &name);
        invalidate_key(active, &name);
        *write_counts.entry(name).or_insert(0) += 1;
    }
}
