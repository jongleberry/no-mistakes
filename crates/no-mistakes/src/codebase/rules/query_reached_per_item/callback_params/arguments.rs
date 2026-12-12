use super::{resolve, usable_ts, CallbackArgCandidate, EffectParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
pub(in super::super) struct ArgOutcome {
    pub arg_nodes: Vec<NodeId>,
    pub direct_sink: Option<(String, bool)>,
    pub unresolved: bool,
}

impl ArgOutcome {
    pub(super) fn has_targets(&self) -> bool {
        self.direct_sink.is_some() || !self.arg_nodes.is_empty()
    }

    pub(super) fn push_node(&mut self, excluded: &[NodeId], node: NodeId) {
        if excluded.binary_search(&node).is_err() {
            self.arg_nodes.push(node);
        }
    }

    pub(super) fn merge_direct(&mut self, name: &str, transaction: bool) {
        match &self.direct_sink {
            Some((_, existing_tx)) if !*existing_tx => {}
            _ => self.direct_sink = Some((name.to_string(), transaction)),
        }
    }

    pub(super) fn merge(&mut self, other: Self) {
        if let Some((name, transaction)) = other.direct_sink {
            self.merge_direct(&name, transaction);
        }
        self.arg_nodes.extend(other.arg_nodes);
        self.unresolved |= other.unresolved;
    }
}

impl<'a> CallbackArgCandidate<'a> {
    pub(in super::super) fn effect_roots(&self) -> impl Iterator<Item = &NodeId> {
        self.known
            .arg_nodes
            .iter()
            .chain(&self.incomplete.arg_nodes)
    }

    pub(in super::super) fn prerequisite_inputs(
        &self,
    ) -> impl Iterator<Item = (&'a ResolvedCallSite, Option<&[NodeId]>)> {
        self.known
            .has_targets()
            .then_some((self.site, Some(self.known.arg_nodes.as_slice())))
            .into_iter()
            .chain(
                self.incomplete
                    .has_targets()
                    .then_some((self.site, Some(self.incomplete.arg_nodes.as_slice()))),
            )
    }
}

impl EffectParamIndex<'_> {
    pub(super) fn resolve_args(
        &self,
        ctx: &resolve::ResolveContext<'_>,
        call: &ValueCall,
        target_params: BTreeMap<usize, Vec<(PathBuf, CallableId)>>,
    ) -> ArgOutcome {
        let mut out = ArgOutcome::default();
        for (idx, owners) in target_params {
            if call.spread_at.is_some_and(|spread| idx >= spread) {
                continue;
            }
            let callbacks = &ctx.ts.value_flow.callbacks;
            let key = (call.offset, call.end, idx);
            let arg = callbacks
                .invocation_arguments
                .get(&key)
                .or_else(|| callbacks.arguments.get(&key))
                .or_else(|| call.arguments.get(idx));
            match arg {
                Some(arg) if !matches!(arg, ValueExpression::Undefined) => {
                    resolve::resolve_arg(ctx, arg, &mut out);
                }
                _ => {
                    for (target_file, owner) in owners {
                        let Some(default_expr) =
                            self.shared
                                .param_defaults
                                .get(&(target_file.clone(), owner, idx))
                        else {
                            continue;
                        };
                        let Some(ts) = usable_ts(ctx.facts, &target_file) else {
                            continue;
                        };
                        let target = resolve::ResolveContext {
                            ts,
                            file: &target_file,
                            ..*ctx
                        };
                        resolve::resolve_arg(&target, default_expr, &mut out);
                    }
                }
            }
        }
        out
    }
}
