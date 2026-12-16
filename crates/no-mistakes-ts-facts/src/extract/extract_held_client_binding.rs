use super::extract_held_client_branch::{clear_name, invalidate_key};
use super::extract_held_client_destructure::{binding_projections, ProjectedBinding};
use super::extract_held_client_destructure_writes::written_identifiers;
use super::extract_held_client_flow::Flow;
use super::extract_held_client_flow_exits::Exits;
use super::extract_held_client_helpers::awaited_connect_span;
use super::extract_held_client_hold::{extend, flush, Hold};
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression};
use oxc_syntax::operator::AssignmentOperator;

fn assigned_name<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    let Expression::AssignmentExpression(assign) = expr else {
        return None;
    };
    match &assign.left {
        AssignmentTarget::AssignmentTargetIdentifier(id)
            if assign.operator == AssignmentOperator::Assign =>
        {
            Some(id.name.as_str())
        }
        _ => None,
    }
}

impl Flow<'_> {
    pub(super) fn bind_declaration<'a>(
        &mut self,
        pattern: &'a BindingPattern<'a>,
        init: &'a Expression<'a>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        end: u32,
    ) {
        let value = if matches!(
            crate::syntax_helpers::unwrap_ts_wrappers(init),
            Expression::SequenceExpression(_)
        ) {
            let value = self.ordered_expression(init, active, exits);
            extend(active, end);
            // A simple assignment returns the value just bound to its target.
            // Reuse that identity instead of creating a second checkout.
            if let (BindingPattern::BindingIdentifier(id), Some(target)) =
                (pattern, assigned_name(value))
            {
                self.rebind_name(active, id.name.as_str(), Some(target), None);
                return;
            }
            value
        } else {
            extend(active, end);
            invalidate_expression_writes(&mut self.write_counts, active, init);
            init
        };
        self.bind_projections(active, binding_projections(pattern, value), end);
    }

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
        self.rebind_name(active, name, source_name, prior);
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
    fn rebind_name(
        &mut self,
        active: &mut [Hold],
        name: &str,
        source_name: Option<&str>,
        prior: Option<&[Hold]>,
    ) {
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
    }

    // The outer assignment is projected separately. A nested write can
    // invalidate a definite alias before the next comma operand runs.
    pub(super) fn forget_operand_writes(&mut self, active: &mut [Hold], expr: &Expression<'_>) {
        let nested = match expr {
            Expression::SequenceExpression(_) => return,
            Expression::AssignmentExpression(assign) => &assign.right,
            other => other,
        };
        for name in written_identifiers(nested) {
            for hold in active.iter_mut() {
                hold.names.retain(|alias| alias != &name);
            }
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
