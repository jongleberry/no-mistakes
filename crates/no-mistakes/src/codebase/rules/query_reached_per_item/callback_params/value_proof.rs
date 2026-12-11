use super::resolve::ResolveContext;
use super::resolve_import::find_import_binding;
use super::resolve_member::has_receiver_mutation;
use super::{exact_local_callable, is_reassigned_local};
use crate::codebase::dependencies::extract::ValueExpression;
use crate::codebase::dependencies::graph::EdgeKind;
use crate::codebase::ts_source::facts::TsFileFacts;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn promise_override_importers(graph: &DepGraph, writers: Vec<NodeId>) -> BTreeSet<PathBuf> {
    if writers.is_empty() {
        return BTreeSet::new();
    }
    let runtime = HashSet::from([EdgeKind::Import, EdgeKind::Require, EdgeKind::WorkspaceImport]);
    let importers = graph.dependents_of(&writers, None, Some(&runtime));
    writers
        .iter()
        .chain(importers.iter().map(|entry| &entry.node))
        .filter_map(NodeId::as_file)
        .map(Path::to_path_buf)
        .collect()
}

pub(super) fn is_native_promise_resolve(ctx: &ResolveContext<'_>, start: u32, end: u32) -> bool {
    let Some(call) = ctx.calls.call_at(ctx.file, ctx.ts, start, "Promise.resolve") else {
        return false;
    };
    !ctx.calls.promise_override_importers.contains(ctx.entry)
        && !ctx.calls.promise_override_importers.contains(ctx.file)
        && call.end == end
        && matches!(&call.callee, ValueExpression::Member(base, method)
            if method == "resolve" && matches!(base.as_ref(),
                ValueExpression::Named { name, scope: None, .. } if name == "Promise"))
        && find_import_binding(ctx.ts, "Promise").is_none()
        && !has_receiver_mutation(ctx.ts, "Promise", None)
}

pub(super) fn is_plain_awaited_binding(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    exact_local_callable(ts, name, scope).is_some()
        && !is_reassigned_local(ts, name, scope)
        && !has_callable_mutation(ts, name, scope)
        && ts
            .value_flow
            .bindings
            .iter()
            .find(|binding| binding.scope == scope && binding.name == name)
            .is_none_or(|binding| matches!(binding.value, ValueExpression::Callable(_)))
}

fn has_callable_mutation(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    has_receiver_mutation(ts, name, Some(scope))
        || ts.value_flow.calls.iter().any(|call| {
            let ValueExpression::Member(base, method) = &call.callee else {
                return false;
            };
            method == "assign"
                && matches!(base.as_ref(), ValueExpression::Named { name, scope: None, .. } if name == "Object")
                && matches!(
                    call.arguments.first(),
                    Some(ValueExpression::Named { name: target, scope: Some(target_scope), .. })
                        if target == name && *target_scope == scope
                )
        })
}

#[derive(Clone, Copy)]
pub(super) struct CallbackValue {
    pub(super) nullish: bool,
    pub(super) falsy_non_nullish: bool,
    pub(super) truthy: bool,
    pub(super) thenable: bool,
    pub(super) preserved_callable: bool,
}

impl CallbackValue {
    pub(super) const NULLISH: Self = Self {
        nullish: true,
        falsy_non_nullish: false,
        truthy: false,
        thenable: false,
        preserved_callable: false,
    };
    pub(super) const FRESH_FUNCTION: Self = Self {
        nullish: false,
        falsy_non_nullish: false,
        truthy: true,
        thenable: false,
        preserved_callable: true,
    };
    pub(super) const OBJECT: Self = Self {
        thenable: true,
        preserved_callable: false,
        ..Self::FRESH_FUNCTION
    };
    pub(super) const UNKNOWN: Self = Self {
        nullish: true,
        falsy_non_nullish: true,
        truthy: true,
        thenable: true,
        preserved_callable: false,
    };

    pub(super) fn from_known_callable(known: bool) -> Self {
        if known {
            Self::OBJECT
        } else {
            Self::UNKNOWN
        }
    }

    pub(super) fn scalar(truthy: bool) -> Self {
        Self {
            truthy,
            falsy_non_nullish: !truthy,
            preserved_callable: false,
            ..Self::FRESH_FUNCTION
        }
    }

    pub(super) fn union(self, other: Self) -> Self {
        Self {
            nullish: self.nullish || other.nullish,
            falsy_non_nullish: self.falsy_non_nullish || other.falsy_non_nullish,
            truthy: self.truthy || other.truthy,
            thenable: self.thenable || other.thenable,
            preserved_callable: self.preserved_callable || other.preserved_callable,
        }
    }

    pub(super) fn non_nullish(self) -> Self {
        Self {
            nullish: false,
            ..self
        }
    }

    pub(super) fn only_truthy(self) -> Self {
        Self {
            nullish: false,
            falsy_non_nullish: false,
            ..self
        }
    }

    pub(super) fn only_falsy(self) -> Self {
        Self {
            truthy: false,
            thenable: false,
            preserved_callable: false,
            ..self
        }
    }

    pub(super) fn awaited(self) -> Self {
        if self.thenable {
            Self {
                preserved_callable: self.preserved_callable,
                ..Self::UNKNOWN
            }
        } else {
            self
        }
    }
}
use super::super::{DepGraph, NodeId};
