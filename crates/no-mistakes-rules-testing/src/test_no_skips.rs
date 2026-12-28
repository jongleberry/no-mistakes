use crate::xctest::{judge_files, Parsed};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::FxHashMap;
use std::path::{Path, PathBuf};

mod csharp;
mod csharp_attrs;
mod go;
mod rust;
mod swift;

pub use no_mistakes_testing_engine::ids::TEST_NO_SKIPS as RULE_ID;
pub use no_mistakes_testing_engine::test_no_skips::{
    parse_rust_file_facts, AllowKind, Options, RustFileFacts, RustModuleFactsLoader,
    RustModuleLoadError, RustModuleLoadOutcome, RustModuleRootKind,
};
pub use rust::RustModuleContexts;
pub use swift::{parse as parse_swift, JudgedSkips, SwiftSkips};

pub(crate) fn guarded_skip(call: tree_sitter::Node<'_>) -> AllowKind {
    let guarded = std::iter::successors(call.parent(), |n| n.parent())
        .take_while(|n| !matches!(n.kind(), "method_declaration" | "function_declaration"))
        .any(|n| matches!(n.kind(), "if_statement" | "switch_statement"));
    if guarded {
        AllowKind::Conditional
    } else {
        AllowKind::Skip
    }
}

pub fn is_native_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "cs" | "swift" | "go" | "py" | "php" | "rb" | "java" | "kt" | "kts")
    )
}

/// Scans one file. Swift files need each other, so they go through
/// [`parse_swift`] and [`judge_swift`].
pub fn scan_source(
    display: &str,
    path: &Path,
    source: &str,
    options: &Options,
) -> Result<Vec<RuleFinding>, String> {
    let raw = match path.extension().and_then(|ext| ext.to_str()) {
        Some("rs") => rust::scan(display, path, source)?,
        Some("cs") => csharp::scan(display, source)?,
        Some("go") => go::scan(display, source)?,
        _ => Vec::new(),
    };
    Ok(filter_findings(raw, options))
}

pub fn judge_swift(
    parsed: Vec<(PathBuf, Parsed<SwiftSkips>)>,
) -> FxHashMap<PathBuf, Result<JudgedSkips, String>> {
    judge_files(parsed, swift::judge)
}

pub fn scan_rust_facts(
    display: &str,
    path: &Path,
    facts: &RustFileFacts,
    options: &Options,
    root_kind: RustModuleRootKind,
    load_facts: RustModuleFactsLoader<'_>,
) -> Result<Vec<RuleFinding>, String> {
    let mut gap = None;
    let findings = scan_rust_facts_partial(
        display, path, facts, options, root_kind, load_facts, &mut gap,
    );
    gap.map_or(Ok(findings), Err)
}

pub fn scan_rust_facts_partial(
    display: &str,
    path: &Path,
    facts: &RustFileFacts,
    options: &Options,
    root_kind: RustModuleRootKind,
    load_facts: RustModuleFactsLoader<'_>,
    gap: &mut Option<String>,
) -> Vec<RuleFinding> {
    let raw = rust::scan_facts(display, path, facts, root_kind, load_facts, gap);
    filter_findings(raw, options)
}

fn filter_findings(raw: Vec<(AllowKind, RuleFinding)>, options: &Options) -> Vec<RuleFinding> {
    raw.into_iter()
        .filter(|(kind, _)| !options.allow.contains(kind))
        .map(|(_, finding)| finding)
        .collect()
}

#[cfg(test)]
mod tests;

pub fn make_finding(
    display: &str,
    line: usize,
    kind: AllowKind,
    detail: impl Into<String>,
) -> (AllowKind, RuleFinding) {
    (
        kind,
        RuleFinding {
            rule: RULE_ID.to_string(),
            file: display.to_string(),
            line: line.max(1),
            message: detail.into(),
            import: None,
            target: Some(kind.target().to_string()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        },
    )
}
