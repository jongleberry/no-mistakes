use super::super::super::DepGraph;
use super::super::index::{FileEagerParents, FileParamTargets};
use super::super::{CallersByTarget, CheckFactMap, NodeId};
use no_mistakes_core::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(in super::super) struct PropagateCtx<'a> {
    pub repetition: &'a super::super::repetition::Repetition<'a>,
    pub graph: &'a DepGraph,
    pub callers_by_target: &'a CallersByTarget,
    pub facts: &'a CheckFactMap,
    pub file_params: &'a FileParamTargets,
    pub file_calls: &'a BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    pub file_eager: &'a FileEagerParents,
    pub excluded_sites: &'a BTreeSet<(PathBuf, u32, String)>,
    pub excluded: &'a [NodeId],
}
