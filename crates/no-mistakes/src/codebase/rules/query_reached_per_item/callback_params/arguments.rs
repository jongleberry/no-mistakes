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
            let ordinary = call.arguments.get(idx);
            let projected = ctx
                .ts
                .value_flow
                .callbacks
                .arguments
                .get(&(call.offset, call.end, idx));
            // Callback projections can replace a computed member read with its
            // receiver. Use the runtime expression to reason about nullishness.
            let arg = if matches!(ordinary, Some(ValueExpression::Nullish(..))) {
                ordinary
            } else {
                projected.or(ordinary)
            };
            match arg {
                Some(arg) if !matches!(arg, ValueExpression::Undefined) => {
                    let arg_ctx = resolve::ResolveContext {
                        runtime_value: ordinary == Some(arg),
                        ..*ctx
                    };
                    resolve::resolve_arg(&arg_ctx, arg, &mut out);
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
