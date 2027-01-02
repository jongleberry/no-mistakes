use super::{
    exact_local_callable, is_reassigned_local, resolve, usable_ts, CallbackArgCandidate,
    EffectParamIndex,
};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
use no_mistakes_core::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_ts_facts::builtin_receivers::GLOBAL_OBJECTS;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
    pub(super) fn resolve_argument(
        &self,
        ctx: &resolve::ResolveContext<'_>,
        call: &ValueCall,
        idx: usize,
        (target_file, owner): (PathBuf, CallableId),
    ) -> ArgOutcome {
        let mut out = ArgOutcome::default();
        let proof_key = (target_file.clone(), owner, idx);
        let proven = self
            .proven_params
            .get(&proof_key)
            .map(|(name, transaction)| (name.clone(), *transaction));
        let foreign_proven = proven.is_none() && self.foreign_proven_params.contains(&proof_key);

        use super::spreads::ExpandedArg;
        let mut supplied = false;
        let mut known_non_sink = false;
        let use_default = match super::spreads::expanded_argument_at(ctx.ts, call, idx) {
            ExpandedArg::Element(arg) => {
                supplied = true;
                known_non_sink = definitely_non_sink(ctx, arg, 0);
                resolve_element(ctx, arg, &mut out)
            }
            ExpandedArg::Exact(ValueExpression::Undefined) | ExpandedArg::Omitted => true,
            ExpandedArg::Exact(arg) => {
                supplied = true;
                known_non_sink = definitely_non_sink(ctx, arg, 0);
                resolve::resolve_arg(ctx, arg, &mut out);
                false
            }
            ExpandedArg::UnknownSpread => {
                out.unresolved = true;
                false
            }
        };
        if use_default {
            if let Some(default_expr) =
                self.shared
                    .param_defaults
                    .get(&(target_file.clone(), owner, idx))
            {
                if let Some(ts) = usable_ts(ctx.facts, &target_file) {
                    let target = resolve::ResolveContext {
                        ts,
                        file: &target_file,
                        ..*ctx
                    };
                    resolve::resolve_arg(&target, default_expr, &mut out);
                }
            }
        }
        if supplied && !use_default && !out.has_targets() && !known_non_sink {
            if let Some((name, transaction)) = proven {
                out.merge_direct(&name, transaction);
                out.unresolved = false;
            } else if foreign_proven {
                out.unresolved = false;
            }
        }
        out
    }
}

// Whether this exact value cannot be a configured effect sink. Unknown values
// stay false so a proven parameter can still explain them; platform objects
// and plainly non-callable values must not inherit that proof.
fn definitely_non_sink(
    ctx: &resolve::ResolveContext<'_>,
    value: &ValueExpression,
    depth: u8,
) -> bool {
    if depth >= 4 {
        return false;
    }
    match value {
        ValueExpression::Null | ValueExpression::Undefined | ValueExpression::Scalar(_) => true,
        ValueExpression::Object(..)
        | ValueExpression::OpenObject(..)
        | ValueExpression::Array(..) => !super::value_proof::object_is_thenable(value),
        ValueExpression::Member(..) => unshadowed_builtin_member(ctx, value),
        ValueExpression::Named { name, scope, .. } => {
            let Some(scope) = scope else {
                return false;
            };
            if exact_local_callable(ctx.ts, name, *scope).is_some()
                || is_reassigned_local(ctx.ts, name, *scope)
            {
                return false;
            }
            let Some(binding) = ctx.ts.value_flow.bindings.iter().find(|binding| {
                binding.scope == *scope
                    && binding.name == *name
                    && binding.immutable
                    && binding.invalidated_at.is_none()
            }) else {
                return false;
            };
            definitely_non_sink(ctx, &binding.value, depth + 1)
        }
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            definitely_non_sink(ctx, left, depth + 1) && definitely_non_sink(ctx, right, depth + 1)
        }
        _ => false,
    }
}

fn unshadowed_builtin_member(ctx: &resolve::ResolveContext<'_>, value: &ValueExpression) -> bool {
    let mut root = value;
    while let ValueExpression::Member(base, _) = root {
        root = base;
    }
    let ValueExpression::Named {
        name, scope: None, ..
    } = root
    else {
        return false;
    };
    GLOBAL_OBJECTS.contains(&name.as_str())
        && super::resolve_import::find_import_binding(ctx.ts, name).is_none()
        && !super::resolve_member::has_receiver_mutation(ctx.ts, name, None)
}

// Resolve every supplied arm in the caller. Only explicit undefined selects
// the parameter initializer, which belongs to the callee.
fn resolve_element(
    ctx: &resolve::ResolveContext<'_>,
    value: &ValueExpression,
    out: &mut ArgOutcome,
) -> bool {
    match value {
        ValueExpression::Undefined => true,
        ValueExpression::Either(left, right) => {
            let left_missing = resolve_element(ctx, left, out);
            let right_missing = resolve_element(ctx, right, out);
            left_missing || right_missing
        }
        ValueExpression::OpaqueMember(_) => {
            out.unresolved = true;
            false
        }
        _ => {
            resolve::resolve_arg(ctx, value, out);
            false
        }
    }
}

pub(super) fn build_param_map(
    file: &Path,
    ts: &TsFileFacts,
    defaults: &mut BTreeMap<(PathBuf, CallableId, usize), ValueExpression>,
) -> FxHashMap<(usize, String), (CallableId, usize)> {
    let mut map = FxHashMap::default();
    for p in &ts.value_flow.parameters {
        if !p.projection.is_empty() || p.invalidated_at.is_some() {
            continue;
        }
        if !matches!(
            p.default,
            ValueExpression::Undefined | ValueExpression::Unknown
        ) {
            defaults.insert((file.to_path_buf(), p.owner, p.index), p.default.clone());
        }
        map.insert((p.scope, p.name.clone()), (p.owner, p.index));
    }
    map
}
