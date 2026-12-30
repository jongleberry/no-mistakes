//! What one call passes for a table, read at the place of the call.
use super::super::resolve::{resolve_arg, ResolveContext};
use super::super::spreads::{expanded_argument_at, ordinary_argument_at, ExpandedArg};
use super::super::{usable_ts, ArgOutcome};
use super::callers::Receivers;
use super::judge::{judge_value, Origin};
use super::member::MemberMode;
use super::passed::{Passed, Step};
use super::read::{members, ANY_KEY};
use super::Choices;
use no_mistakes_core::codebase::dependencies::extract::{ValueCall, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use no_mistakes_core::fx::FxHashMap;

impl<'a> Receivers<'_, 'a> {
    /// What the call passes, and whether a call made a part that is not known.
    pub(super) fn judge_site(
        &self,
        site: &'a ResolvedCallSite,
        passed: &Passed,
    ) -> Option<(Choices, bool)> {
        let ts = usable_ts(self.scope.facts, &site.file)?;
        let shared = self.params.shared;
        let call = shared.call_at(&site.file, ts, site.offset, &site.source_callee)?;
        let file = site.file.as_path();
        let mut origin = Origin { file, ts, depth: 0 };
        let mut out = Choices::default();
        let argument = if passed.rest {
            if call.spread_at.is_some_and(|spread| spread < passed.index) {
                return Some((out, true));
            }
            rest_of(origin, call, passed.index)
        } else {
            match expanded_argument_at(ts, call, passed.index) {
                ExpandedArg::Exact(ValueExpression::Undefined) | ExpandedArg::Omitted => {
                    let file = site.target_nodes().find_map(|node| match node {
                        NodeId::Symbol { file, .. } if **file == *passed.file => Some(&**file),
                        _ => None,
                    })?;
                    let ts = usable_ts(self.scope.facts, file)?;
                    origin = Origin { file, ts, depth: 0 };
                    let mut parameters = ts.value_flow.parameters.iter();
                    let default = parameters.find(|param| {
                        param.owner == passed.owner
                            && param.index == passed.index
                            && param.has_default
                    })?;
                    default.default.clone()
                }
                ExpandedArg::Exact(value) | ExpandedArg::Element(value) => value.clone(),
                ExpandedArg::UnknownSpread => return Some((out, true)),
            }
        };
        judge_value(
            self.scope,
            origin,
            &passed.of(&argument),
            MemberMode::PickedObject,
            &mut out,
        );
        out.nodes.sort();
        out.nodes.dedup();
        let unread = out.unread && self.unresolved(origin, &argument, &passed.steps);
        Some((out, unread))
    }

    /// The same answer as for a callback: a call made it, or its import is gone.
    fn unresolved(&self, origin: Origin<'a>, value: &ValueExpression, steps: &[Step]) -> bool {
        let mut outcome = ArgOutcome::default();
        resolve_arg(&self.context(origin), value, &mut outcome);
        if outcome.unresolved {
            return true;
        }
        let Some((step, rest)) = steps.split_first() else {
            return false;
        };
        let Some(origin) = origin.deeper() else {
            return false;
        };
        let matches = |key: &str| match step {
            Step::Any => true,
            Step::Key(want) => key == want || key == ANY_KEY,
        };
        if let Some(all) = members(self.scope, origin, value) {
            return all
                .into_iter()
                .filter(|member| matches(&member.key))
                .any(|member| self.unresolved(member.origin, &member.value, rest));
        }
        if let ValueExpression::OpenObject(fields, spreads, computed) = value {
            return fields
                .iter()
                .filter(|(key, _)| matches(key))
                .any(|(_, field)| self.unresolved(origin, field, rest))
                || computed
                    .iter()
                    .any(|item| self.unresolved(origin, item, rest))
                || spreads
                    .iter()
                    .any(|spread| self.unresolved(origin, spread, steps));
        }
        false
    }

    fn context<'c>(&'c self, origin: Origin<'c>) -> ResolveContext<'c> {
        ResolveContext {
            graph: self.scope.graph,
            facts: self.scope.facts,
            calls: self.params.shared,
            entry: origin.file,
            ts: origin.ts,
            file: origin.file,
            sinks: self.sinks,
            effect: self.scope.effect,
            excluded: self.scope.excluded,
            mutated_exported_objects: &self.params.shared.mutated_exports.changed,
            depth: 0,
            await_result: false,
        }
    }
}

/// The arguments from `index` on. A spread one can stand for its members.
fn rest_of(origin: Origin<'_>, call: &ValueCall, index: usize) -> ValueExpression {
    let mut fields: FxHashMap<String, ValueExpression> = FxHashMap::default();
    for at in index..call.arguments.len() {
        let value = ordinary_argument_at(origin.ts, call, at).cloned();
        let value = value.unwrap_or(ValueExpression::Unknown);
        if call.spread_at.is_none_or(|spread| at < spread) {
            fields.insert((at - index).to_string(), value);
            continue;
        }
        let value = match fields.remove(ANY_KEY) {
            Some(other) => ValueExpression::Either(other.into(), value.into()),
            None => value,
        };
        fields.insert(ANY_KEY.to_string(), value);
    }
    ValueExpression::Array(fields.into())
}
