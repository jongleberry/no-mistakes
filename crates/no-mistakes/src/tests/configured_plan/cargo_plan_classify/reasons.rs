use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::{
    RustTestFacts, RustUncertainty, RustUncertaintyKind,
};
use std::path::Path;

pub(super) fn uncertainty(facts: &RustTestFacts, path: &Path) -> Option<RustUncertainty> {
    facts
        .uncertainties
        .get(path)
        .or_else(|| facts.shared_uncertainties.get(path))
        .and_then(|items| items.iter().copied().min())
}

pub(super) fn reason(root: &Path, path: &Path, item: RustUncertainty) -> String {
    let rel = relative_path(root, path);
    let line = item
        .line
        .map(|line| format!(" at line {line}"))
        .unwrap_or_default();
    match item.kind {
        RustUncertaintyKind::MacroDefinition => {
            format!("`{rel}` defines a macro{line}")
        }
        RustUncertaintyKind::UnresolvedFixtureRead => {
            format!("`{rel}` has an unresolved fixture read{line}")
        }
        RustUncertaintyKind::UnjudgeableInclude => {
            format!("`{rel}` has an include Cargo cannot resolve{line}")
        }
        RustUncertaintyKind::UnjudgeableTestMacro => {
            format!("`{rel}` contains a macro invocation Cargo cannot judge statically{line}")
        }
        RustUncertaintyKind::ParseFailure => {
            format!("`{rel}` could not be parsed statically{line}")
        }
        RustUncertaintyKind::FileAccess => {
            format!("`{rel}` may read a file Cargo cannot resolve{line}")
        }
    }
}

pub(super) fn unknown_scope_reason(reason: String) -> String {
    format!(
        "{reason}; no configured Cargo package owns it, so the configured Cargo suite is selected"
    )
}
