//! A table that a function receives. Only the calls that pass it can say what it
//! holds, so the rule judges those, as it does for a callback parameter.
use super::bound::{call_at, declared_value, same_members};
use super::judge::{judge_value, Origin};
use super::member::MemberMode;
use super::{Choices, TableScope};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression, ValueProjection};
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

fn pick(table: &ValueExpression, steps: &[Step]) -> ValueExpression {
    steps.iter().fold(table.clone(), |value, step| match step {
        Step::Key(key) => ValueExpression::Member(Arc::new(value), key.clone()),
        Step::Any => ValueExpression::OpaqueMember(Arc::new(value)),
    })
}

/// Note what `value` picks from a parameter. False when it is not from one.
pub(super) fn record(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    value: &ValueExpression,
    mode: MemberMode,
    out: &mut Choices,
) -> bool {
    // Outermost step first, so the first one to run is the last.
    let mut steps = Vec::new();
    let Some((origin, name, binding)) = root(origin, value, &mut steps) else {
        return false;
    };
    steps.reverse();
    let flow = &origin.ts.value_flow;
    let mut parameters = flow.parameters.iter();
    let place = match parameters.find(|param| param.scope == binding && param.name == name) {
        Some(param) => {
            let own: Vec<_> = param.projection.iter().map(key_of).collect();
            for (at, projection) in param.projection.iter().enumerate() {
                let ValueProjection::Default(default, _) = projection else {
                    continue;
                };
                // `{ tasks = own }` is known here. It cannot be read less than
                // the argument that replaces it, so it is never unread.
                let later = own[at..].iter().flatten().chain(&steps);
                let default = pick(default, &later.cloned().collect::<Vec<_>>());
                let unread = out.unread;
                judge_value(scope, origin, &default, mode, out);
                out.unread = unread;
            }
            steps.splice(0..0, own.into_iter().flatten());
            Some((param.owner, param.index, false))
        }
        None => {
            let others = &origin.ts.table_calls.other_parameters;
            let place = others.get(&(binding, name)).copied().flatten();
            place.map(|(owner, index)| (owner, index, true))
        }
    };
    if let Some((owner, index, rest)) = place.filter(|_| steps.len() <= MAX_STEPS) {
        out.passed.push(Passed {
            file: origin.file.to_path_buf(),
            owner,
            index,
            rest,
            steps,
        });
    }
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

/// The parameter that `value` starts from, through `const` names, copies and
/// `for..of` of the same function.
fn root<'a>(
    origin: Origin<'a>,
    value: &ValueExpression,
    steps: &mut Vec<Step>,
) -> Option<(Origin<'a>, String, usize)> {
    let origin = origin.deeper()?;
    match value {
        ValueExpression::Member(base, key) => {
            steps.push(Step::Key(key.clone()));
            root(origin, base, steps)
        }
        ValueExpression::OpaqueMember(base) => {
            steps.push(Step::Any);
            root(origin, base, steps)
        }
        ValueExpression::Awaited(inner) => root(origin, inner, steps),
        ValueExpression::Call(start, end) => root(origin, same_members(origin, *start, *end)?, steps),
        ValueExpression::Named {
            name,
            scope: Some(binding),
            ..
        } => {
            let flow = &origin.ts.value_flow;
            let known = (*binding, name.clone());
            if origin.ts.table_calls.other_parameters.contains_key(&known)
                || flow
                    .parameters
                    .iter()
                    .any(|param| param.scope == *binding && param.name == *name)
            {
                return Some((origin, name.clone(), *binding));
            }
            if let Some(value) = declared_value(origin, name, *binding) {
                return root(origin, value, steps);
            }
            let mut loops = flow.iteration_bindings.iter();
            let list = loops.find(|bound| bound.scope == *binding && bound.name == *name)?;
            steps.push(Step::Any);
            root(origin, entries_of(origin, &list.value), steps)
        }
        _ => None,
    }
}

/// The table behind `Object.entries(table)` and `table.entries()`.
fn entries_of<'v>(origin: Origin<'v>, list: &'v ValueExpression) -> &'v ValueExpression {
    let ValueExpression::Call(start, end) = list else {
        return list;
    };
    let Some(call) = call_at(origin, *start, *end) else {
        return list;
    };
    match (&call.callee, call.arguments.first()) {
        (ValueExpression::Member(_, method), Some(table)) if method == "entries" => table,
        (ValueExpression::Member(table, method), None) if method == "entries" => table,
        _ => list,
    }
}
