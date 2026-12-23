mod context;
pub(crate) use context::{nested_packages, ScanContext};

use super::syntax::Parsed;
use super::RustTestFacts;
use crate::fx::PathSet;
use proc_macro2::LineColumn;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RustUncertaintyKind {
    MacroDefinition,
    UnresolvedFixtureRead,
    UnjudgeableInclude,
    UnjudgeableTestMacro,
    ParseFailure,
    /// A name or path that could read a file, beyond the reads listed above.
    FileAccess,
}

/// Which changes an uncertain construct can observe. The order is the order in
/// which a reason is chosen for a file with several constructs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RustUncertaintyReach {
    /// It may read any file, so Cargo dependencies do not bound it.
    AnyFile,
    /// It is part of a read whose path is written statically.
    StaticRead,
    /// A macro that cannot read a file, so only related packages matter.
    RelatedPackages,
}

impl RustUncertaintyKind {
    fn reach(self) -> RustUncertaintyReach {
        match self {
            Self::MacroDefinition | Self::UnjudgeableTestMacro => {
                RustUncertaintyReach::RelatedPackages
            }
            _ => RustUncertaintyReach::AnyFile,
        }
    }
}

/// Ordered so that the first item of a file is the one to report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RustUncertainty {
    pub reach: RustUncertaintyReach,
    pub kind: RustUncertaintyKind,
    pub line: Option<usize>,
}

fn is_reader(parsed: &Parsed, unresolved_include: bool) -> bool {
    parsed.unresolved_fixture_read
        || parsed.unjudgeable_test_macro
        || parsed.unjudgeable_include
        || unresolved_include
}

fn sorted(mut items: Vec<RustUncertainty>) -> Vec<RustUncertainty> {
    items.sort_unstable();
    items.dedup();
    items
}

pub(crate) fn parse_failure(line: Option<usize>) -> RustUncertainty {
    at_line(RustUncertaintyKind::ParseFailure, line)
}

fn at_line(kind: RustUncertaintyKind, line: Option<usize>) -> RustUncertainty {
    RustUncertainty {
        reach: kind.reach(),
        kind,
        line,
    }
}

// The first place that could read a file which no resolved static read explains.
fn access(
    parsed: &Parsed,
    nested: bool,
    covered: &dyn Fn(LineColumn) -> bool,
) -> Option<RustUncertainty> {
    // Below a package that holds others, any path may name one of them.
    let paths = nested.then_some(parsed.names_path.as_slice());
    let places = parsed.may_read.iter().chain(paths.into_iter().flatten());
    let at = places.copied().filter(|&at| !covered(at)).min()?;
    Some(at_line(RustUncertaintyKind::FileAccess, Some(at.line)))
}

// The listed constructs, then the first other place that could read a file.
// Positions inside a resolved static read are explained by it.
fn items(parsed: &Parsed, covered: &dyn Fn(LineColumn) -> bool) -> Vec<RustUncertainty> {
    parsed
        .uncertainties
        .iter()
        .map(|&(kind, at)| {
            let mut item = at_line(kind, Some(at.line));
            if covered(at) {
                item.reach = RustUncertaintyReach::StaticRead;
            }
            item
        })
        .collect()
}

/// Facts for a file that one package owns.
pub(crate) fn record_owned_scan(
    facts: &mut RustTestFacts,
    context: &ScanContext<'_>,
    (file, owner): (&Path, &Path),
    parsed: &Parsed,
    unresolved_include: Option<usize>,
) {
    if parsed.has_macro_def {
        facts.macro_def_files.insert(file.to_path_buf());
    }
    if parsed.has_macro_export {
        facts.macro_export_files.insert(file.to_path_buf());
    }
    let unresolved = parsed.unjudgeable_include || unresolved_include.is_some();
    // A static read counts only where the planner also follows it to its file.
    let reads: Vec<_> = parsed
        .static_reads
        .iter()
        .filter(|_| is_reader(parsed, unresolved))
        .filter_map(|read| Some((context.target(owner, &read.relative)?, read)))
        .collect();
    let covered = |at| reads.iter().any(|(_, read)| read.covers(at));
    let access = access(parsed, context.nested.contains(owner), &covered);
    let mut items = items(parsed, &covered);
    if let Some(item) = access {
        items.push(item);
        facts.reading_files.insert(file.to_path_buf(), item);
    }
    if let Some(line) = unresolved_include.filter(|_| !parsed.unjudgeable_include) {
        let kind = RustUncertaintyKind::UnjudgeableInclude;
        items.push(at_line(kind, Some(line)));
    }
    if !items.is_empty() {
        facts
            .uncertainties
            .insert(file.to_path_buf(), sorted(items));
    }
    if !reads.is_empty() {
        let targets = reads
            .into_iter()
            .map(|(target, read)| (target, read.line()));
        facts
            .static_reads
            .insert(file.to_path_buf(), targets.collect());
    }
    if unresolved {
        facts.unjudgeable_include_files.insert(file.to_path_buf());
    }
    // A test can consume opaque inputs through ordinary library code.
    if is_reader(parsed, unresolved) {
        facts.unresolved_fixture_readers.insert(file.to_path_buf());
    }
    if parsed.unjudgeable_test_macro {
        facts
            .unjudgeable_test_macro_files
            .insert(file.to_path_buf());
    }
}

/// A file that several packages compile. It has no manifest directory to
/// resolve a path from, and no single package that bounds it.
pub(crate) fn record_shared_scan(
    facts: &mut RustTestFacts,
    nested: &PathSet,
    file: &Path,
    parsed: Option<&Parsed>,
    error_line: Option<usize>,
) {
    let Some(parsed) = parsed else {
        let failure = parse_failure(error_line);
        facts.reading_files.insert(file.to_path_buf(), failure);
        facts
            .shared_uncertainties
            .insert(file.to_path_buf(), vec![failure]);
        return;
    };
    let owners = facts.shared_owners(file);
    let nested = owners.iter().any(|owner| nested.contains(owner));
    let access = access(parsed, nested, &|_| false);
    if let Some(item) = access {
        facts.reading_files.insert(file.to_path_buf(), item);
    }
    if is_reader(parsed, false) {
        let mut items = items(parsed, &|_| false);
        items.extend(access);
        facts
            .shared_uncertainties
            .insert(file.to_path_buf(), sorted(items));
    }
}
