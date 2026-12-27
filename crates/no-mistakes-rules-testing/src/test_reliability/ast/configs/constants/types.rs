use super::super::choices::Choice;
use oxc_semantic::NodeId;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy)]
pub(in super::super) struct ObjectExprSafety {
    pub(in super::super) safe_wrapper: bool,
    pub(in super::super) plain_literal: bool,
}

#[derive(Clone, Copy)]
pub(in super::super) enum NamedFnBoundary {
    SingleCall(NodeId),
    Stop,
    Uncertain,
}

#[derive(Default)]
pub(in super::super) struct SymbolWrites<'ast> {
    pub(in super::super) any_write: bool,
    pub(in super::super) non_spread_write: bool,
    pub(in super::super) alias_mutated: bool,
    pub(in super::super) opaque_before: Option<u32>,
    pub(in super::super) earliest_write: Option<u32>,
    pub(in super::super) direct_writes: Vec<(u32, &'ast str)>,
    pub(in super::super) guarded_writes: Vec<(u32, &'ast str, Choice<'ast>)>,
}

pub(in super::super) enum PrimitiveMembers {
    None,
    ArrayLength,
    Object {
        props: FxHashMap<String, bool>,
        plain_primitive: bool,
    },
}

pub(in super::super) enum NestedArrays {
    None,
    RootArray,
    Object(FxHashSet<String>),
}

pub(in super::super) enum ConstWrites<'ast> {
    None,
    Direct {
        invalidated: Vec<&'ast str>,
        guarded: Vec<(&'ast str, Choice<'ast>)>,
    },
    OpaqueMutation,
}
