//! A table that a function receives. Only the calls that pass it can say what it
//! holds, so the rule judges those, as it does for a callback parameter.
use super::bound::{declared_value, same_members};
use super::judge::Origin;
use super::member::MemberMode;
use super::passed_inline;
use super::{Choices, TableScope};
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, ValueExpression, ValueProjection,
};
use std::path::PathBuf;
use std::sync::Arc;

/// A recursive helper can add a step per call.
const MAX_STEPS: usize = 8;

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(in super::super::super) enum Step {
    Key(String),
    Any,
}

/// What a call picks from one parameter: `options.tasks[index]` is the key
/// `tasks` and then any member.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(in super::super::super) struct Passed {
    pub(super) file: PathBuf,
    pub(super) owner: CallableId,
    pub(super) index: usize,
    /// `...tasks`: the table is every argument from `index` on.
    pub(super) rest: bool,
    pub(super) steps: Vec<Step>,
}

impl Passed {
    pub(super) fn of(&self, argument: &ValueExpression) -> ValueExpression {
        pick(argument, &self.steps)
    }
}

pub(super) fn pick(table: &ValueExpression, steps: &[Step]) -> ValueExpression {
    steps.iter().fold(table.clone(), |value, step| match step {
        Step::Key(key) => ValueExpression::Member(Arc::new(value), key.clone()),
        Step::Any => ValueExpression::OpaqueMember(Arc::new(value)),
    })
}

/// Note what `value` picks from a parameter. False when it is not from one or
/// cannot be followed to any caller.
pub(super) fn record(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    value: &ValueExpression,
    mode: MemberMode,
    out: &mut Choices,
) -> bool {
    // Outermost step first, so the first one to run is the last.
    let mut steps = Vec::new();
    let Some((origin, name, binding)) = root(scope, origin, value, &mut steps, mode, out) else {
        return false;
    };
    steps.reverse();
    let file_index = scope.file_index(origin);
    let place = match file_index.parameter(origin.ts, binding, &name) {
        Some(param) => {
            passed_inline::judge_defaults(scope, origin, &param.projection, &steps, mode, out);
            steps.splice(0..0, param.projection.iter().filter_map(key_of));
            Some((param.owner, param.index, false))
        }
        None => origin
            .ts
            .table_calls
            .other_parameters
            .get(&binding)
            .and_then(|map| map.get(&name))
            .copied()
            .flatten()
            .map(|(owner, index)| (owner, index, true)),
    };
    let Some((owner, index, rest)) = place.filter(|_| steps.len() <= MAX_STEPS) else {
        return false;
    };
    out.passed.push(Passed {
        file: origin.file.to_path_buf(),
        owner,
        index,
        rest,
        steps,
    });
    true
}

fn key_of(projection: &ValueProjection) -> Option<Step> {
    match projection {
        ValueProjection::Member(key) | ValueProjection::Element(key) => {
            Some(Step::Key(key.clone()))
        }
        ValueProjection::Default(..) => None,
    }
}

/// The parameter that `value` starts from, through `const` names, copies,
/// inline array iterators, and `for..of` of the same function.
fn root<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    value: &ValueExpression,
    steps: &mut Vec<Step>,
    mode: MemberMode,
    out: &mut Choices,
) -> Option<(Origin<'a>, String, usize)> {
    let origin = origin.deeper()?;
    match value {
        ValueExpression::Member(base, key) => {
            steps.push(Step::Key(key.clone()));
            root(scope, origin, base, steps, mode, out)
        }
        ValueExpression::OpaqueMember(base) => {
            steps.push(Step::Any);
            root(scope, origin, base, steps, mode, out)
        }
        ValueExpression::Awaited(inner) => root(scope, origin, inner, steps, mode, out),
        ValueExpression::Call(start, end) => root(
            scope,
            origin,
            same_members(scope, origin, *start, *end)?,
            steps,
            mode,
            out,
        ),
        ValueExpression::Named {
            name,
            scope: Some(binding),
            ..
        } => {
            let steps_len = steps.len();
            let found = root_named(scope, origin, name, *binding, steps, mode, out)?;
            // Only record writes once this binding is proven to trace back to a parameter.
            passed_inline::note_local_writes(
                scope,
                origin,
                name,
                *binding,
                &steps[..steps_len],
                mode,
                out,
            );
            Some(found)
        }
        _ => None,
    }
}

fn root_named<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
    steps: &mut Vec<Step>,
    mode: MemberMode,
    out: &mut Choices,
) -> Option<(Origin<'a>, String, usize)> {
    let file_index = scope.file_index(origin);
    if let Some(param) = file_index.parameter(origin.ts, binding, name) {
        if passed_inline::is_anonymous_callable(origin.ts, param.owner) {
            let receiver =
                passed_inline::inline_iterator_source(scope, origin, param.owner, param.index)?;
            let ordered: Vec<_> = steps.iter().rev().cloned().collect();
            passed_inline::judge_defaults(scope, origin, &param.projection, &ordered, mode, out);
            steps.extend(param.projection.iter().rev().filter_map(key_of));
            steps.push(Step::Any);
            return root(scope, origin, receiver, steps, mode, out);
        }
        return Some((origin, name.to_string(), binding));
    }
    let table_calls = &origin.ts.table_calls;
    if table_calls
        .other_parameters
        .get(&binding)
        .is_some_and(|map| map.contains_key(name))
    {
        return Some((origin, name.to_string(), binding));
    }
    if let Some(value) = declared_value(scope, origin, name, binding) {
        return root(scope, origin, value, steps, mode, out);
    }
    let list = file_index.iteration(origin.ts, binding, name)?;
    match table_calls
        .loop_paths
        .get(&binding)
        .and_then(|m| m.get(name))
    {
        Some(None) => return None,
        Some(Some(keys)) => steps.extend(keys.iter().rev().map(|k| Step::Key(k.clone()))),
        None => {}
    }
    steps.push(Step::Any);
    let entries = passed_inline::entries_of(scope, origin, &list.value);
    root(scope, origin, entries, steps, mode, out)
}
