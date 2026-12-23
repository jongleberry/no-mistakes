mod context;
pub(crate) use context::ScanContext;

use super::syntax::Parsed;
use super::RustTestFacts;
use proc_macro2::LineColumn;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RustUncertaintyKind {
    MacroDefinition,
    UnresolvedFixtureRead,
    UnjudgeableInclude,
    UnjudgeableTestMacro,
    ParseFailure,
    /// A call or path that could read a file, beyond the reads listed above.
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

// The listed constructs plus the first other place that could read a file.
// Positions inside a resolved static read are explained by it.
fn items(
    parsed: &Parsed,
    nested: bool,
    covered: impl Fn(LineColumn) -> bool,
) -> Vec<RustUncertainty> {
    let mut items: Vec<_> = parsed
        .uncertainties
        .iter()
        .map(|&(kind, at)| {
            let mut item = at_line(kind, Some(at.line));
            if covered(at) {
                item.reach = RustUncertaintyReach::StaticRead;
            }
            item
        })
        .collect();
    // Below a package that holds others, any path may name one of them.
    let path = parsed.names_path.filter(|_| nested);
    let access = parsed.may_read.iter().copied().chain(path);
    if let Some(at) = access.filter(|&at| !covered(at)).min() {
        items.push(at_line(RustUncertaintyKind::FileAccess, Some(at.line)));
    }
    items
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
    let nested = context.nested.contains(owner);
    let reads: Vec<_> = parsed
        .static_reads
        .iter()
        .filter_map(|read| Some((context.target(owner, &read.relative)?, read)))
        .collect();
    let covered = |at| reads.iter().any(|(_, read)| read.covers(at));
    let mut items = items(parsed, nested, covered);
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
    if parsed.reading_macro || (nested && parsed.has_macro_def && parsed.names_path.is_some()) {
        facts.reading_macro_files.insert(file.to_path_buf());
    }
    let unresolved = parsed.unjudgeable_include || unresolved_include.is_some();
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
    file: &Path,
    parsed: Option<&Parsed>,
    error_line: Option<usize>,
) {
    let items = match parsed {
        Some(parsed) => {
            if parsed.reading_macro {
                facts.reading_macro_files.insert(file.to_path_buf());
            }
            if !is_reader(parsed, false) {
                return;
            }
            sorted(items(parsed, false, |_| false))
        }
        None => {
            facts.reading_macro_files.insert(file.to_path_buf());
            vec![parse_failure(error_line)]
        }
    };
    facts.shared_uncertainties.insert(file.to_path_buf(), items);
}
