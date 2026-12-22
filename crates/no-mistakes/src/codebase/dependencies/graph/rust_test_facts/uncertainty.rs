use super::syntax::Parsed;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RustUncertaintyKind {
    MacroDefinition,
    UnresolvedFixtureRead,
    UnjudgeableInclude,
    UnjudgeableTestMacro,
    ParseFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RustUncertainty {
    pub kind: RustUncertaintyKind,
    pub line: Option<usize>,
}

impl RustUncertainty {
    pub(crate) fn at(kind: RustUncertaintyKind, line: usize) -> Self {
        Self {
            kind,
            line: Some(line),
        }
    }

    pub(crate) fn parse_failure(line: Option<usize>) -> Self {
        Self {
            kind: RustUncertaintyKind::ParseFailure,
            line,
        }
    }
}

pub(crate) fn record(uncertainties: &mut Vec<RustUncertainty>, uncertainty: RustUncertainty) {
    if !uncertainties.contains(&uncertainty) {
        uncertainties.push(uncertainty);
    }
}

pub(crate) fn record_parse_failure(
    facts: &mut super::RustTestFacts,
    file: &Path,
    line: Option<usize>,
) {
    record(
        facts.uncertainties.entry(file.to_path_buf()).or_default(),
        RustUncertainty::parse_failure(line),
    );
}

pub(crate) fn record_uncertain_scan(
    facts: &mut super::RustTestFacts,
    file: &Path,
    parsed: &Parsed,
    unresolved_include: Option<usize>,
) {
    if parsed.has_macro_def {
        facts.macro_def_files.insert(file.to_path_buf());
    }
    if parsed.has_macro_export {
        facts.macro_export_files.insert(file.to_path_buf());
    }
    if !parsed.uncertainties.is_empty() {
        let entries = facts.uncertainties.entry(file.to_path_buf()).or_default();
        for item in &parsed.uncertainties {
            record(entries, *item);
        }
    }
    if !parsed.unjudgeable_include {
        if let Some(line) = unresolved_include {
            let entries = facts.uncertainties.entry(file.to_path_buf()).or_default();
            record(
                entries,
                RustUncertainty::at(RustUncertaintyKind::UnjudgeableInclude, line),
            );
        }
    }
    let unresolved = parsed.unjudgeable_include || unresolved_include.is_some();
    if unresolved {
        facts.unjudgeable_include_files.insert(file.to_path_buf());
    }
    // A test can consume opaque inputs through ordinary library code.
    if parsed.unresolved_fixture_read || parsed.unjudgeable_test_macro || unresolved {
        facts.unresolved_fixture_readers.insert(file.to_path_buf());
    }
    if parsed.unjudgeable_test_macro {
        facts
            .unjudgeable_test_macro_files
            .insert(file.to_path_buf());
    }
}
