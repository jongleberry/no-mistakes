//! Why a parameter root stayed unproven. Acceptance stays in the walk.
use no_mistakes_core::codebase::dependencies::graph::{NodeId, TsFactLookup};
pub(in super::super) use no_mistakes_rules_testing::test_no_live_repository_scan::cause::{
    kind_of, Cause, CauseKind,
};
use std::path::{Path, PathBuf};

pub(in super::super) enum Ownership {
    Yes,
    No,
    Parameter(Cause),
    Environment(super::env_cause::EnvCause),
}

pub(super) fn line_at(facts: &dyn TsFactLookup, file: &Path, offset: u32) -> u32 {
    facts
        .get_ts_facts(file)
        .and_then(|facts| facts.source.as_deref())
        .map(|source| {
            no_mistakes_core::codebase::ts_source::byte_offset_to_line(source, offset as usize)
        })
        .unwrap_or(1)
}

pub(super) fn function_site(facts: &dyn TsFactLookup, source: &NodeId) -> (PathBuf, u32) {
    let NodeId::Symbol {
        file, callable_id, ..
    } = source
    else {
        return (PathBuf::new(), 1);
    };
    let path = file.to_path_buf();
    let line = line_at(facts, &path, callable_id.map(|id| id.0).unwrap_or(0));
    (path, line)
}

/// No direct caller. An anonymous or unnamed default export is not a named function.
pub(super) fn missing_caller(facts: &dyn TsFactLookup, source: &NodeId, line: u32) -> Cause {
    let (file, _) = function_site(facts, source);
    let kind = if unnamed(source) {
        CauseKind::NotNamedFunction
    } else {
        CauseKind::NoCaller
    };
    Cause::new(kind, file, line, "")
}

fn unnamed(source: &NodeId) -> bool {
    let NodeId::Symbol { symbol, .. } = source else {
        return true;
    };
    let name = symbol.rsplit(['/', '.']).next().unwrap_or(symbol);
    name.starts_with("<anonymous") || name == "default"
}
