use super::super::traversal::DeclarationTraversal;
use super::super::walk::{read_member_with, read_object};
use crate::extract_model::JobOptionEvidence;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Projection {
    DefaultMember,
    OptionKeys,
}

pub(crate) fn queue_defaults_with_flag(
    expr: &Expression<'_>,
    bindings: &ObjectBindings<'_>,
) -> (bool, JobOptionEvidence) {
    let mut reader = OptionsReader {
        bindings,
        memo: FxHashMap::default(),
        traversal: DeclarationTraversal::default(),
    };
    match reader.project(expr, expr.span().start, Projection::DefaultMember) {
        Some(evidence) => (true, evidence),
        None => (false, JobOptionEvidence::default()),
    }
}

pub(crate) fn option_keys_evidence(
    expr: &Expression<'_>,
    bindings: &ObjectBindings<'_>,
) -> JobOptionEvidence {
    let mut reader = OptionsReader {
        bindings,
        memo: FxHashMap::default(),
        traversal: DeclarationTraversal::default(),
    };
    reader
        .project(expr, expr.span().start, Projection::OptionKeys)
        .unwrap_or_default()
}

/// The defaults that the call of a configured queue factory passes. The argument
/// at the name position is no known name here, so it can be one object that holds
/// the name and the options.
pub(super) fn factory_defaults(
    call: &CallExpression<'_>,
    name_index: usize,
    bindings: &ObjectBindings<'_>,
) -> JobOptionEvidence {
    let read = |arg: &Argument<'_>| match arg.as_expression() {
        Some(expr) if matches!(expr.get_inner_expression(), Expression::StringLiteral(_)) => None,
        Some(expr) => Some(queue_defaults_with_flag(expr, bindings).1),
        None => Some(JobOptionEvidence::open()),
    };
    let named = call.arguments.get(name_index).and_then(read);
    let others = call.arguments.iter().enumerate();
    let beside = others
        .rev()
        .filter(|(index, _)| *index != name_index)
        .find_map(|(_, arg)| read(arg));
    let mut out = named.unwrap_or_default();
    out.absorb(&beside.unwrap_or_default());
    out
}

struct OptionsReader<'a, 'b> {
    bindings: &'b ObjectBindings<'a>,
    memo: FxHashMap<(u32, Projection), Option<JobOptionEvidence>>,
    traversal: DeclarationTraversal,
}

impl OptionsReader<'_, '_> {
    fn project(
        &mut self,
        expr: &Expression<'_>,
        at: u32,
        projection: Projection,
    ) -> Option<JobOptionEvidence> {
        let mut evidence = match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(object) => match projection {
                Projection::DefaultMember => {
                    read_member_with(object, "defaultJobOptions", self.bindings, |spread| {
                        self.project(spread, at, Projection::DefaultMember)
                    })?
                }
                Projection::OptionKeys => read_object(object, self.bindings),
            },
            Expression::Identifier(id) => {
                return self.project_binding(id.name.as_str(), at, projection)
            }
            _ => return Some(JobOptionEvidence::open()),
        };
        for spread in std::mem::take(&mut evidence.spreads) {
            if let Some(spread) =
                self.project_binding(&spread.name, spread.at, Projection::OptionKeys)
            {
                evidence.keys.extend(spread.keys);
                evidence.spreads.extend(spread.spreads);
                evidence.open |= spread.open;
            }
        }
        Some(evidence)
    }

    fn project_binding(
        &mut self,
        name: &str,
        at: u32,
        projection: Projection,
    ) -> Option<JobOptionEvidence> {
        let Some(binding) = self.bindings.stable_binding(name, at) else {
            return Some(JobOptionEvidence::open());
        };
        let Some(value) = binding.value() else {
            return Some(JobOptionEvidence::open());
        };
        let at = binding.resolve_at;
        let key = (at, projection);
        if let Some(found) = self.memo.get(&key) {
            return found.clone();
        }
        let Some(cycle_count) = self.traversal.enter(at) else {
            return Some(JobOptionEvidence::open());
        };
        let found = self.project(value, at, projection);
        if self.traversal.complete(at, cycle_count) {
            self.memo.insert(key, found.clone());
        }
        found
    }
}
