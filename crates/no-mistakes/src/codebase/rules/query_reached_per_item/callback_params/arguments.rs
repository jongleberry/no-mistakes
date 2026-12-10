use super::{resolve, usable_ts, ArgOutcome, CallbackArgCandidate, EffectParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use std::collections::BTreeMap;
use std::path::PathBuf;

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
            let arg = ctx
                .ts
                .value_flow
                .callbacks
                .arguments
                .get(&(call.offset, call.end, idx))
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
