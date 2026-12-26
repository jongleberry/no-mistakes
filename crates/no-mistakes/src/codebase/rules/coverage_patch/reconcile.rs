use crate::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rules_quality::coverage_patch::PatchCoverage;
use no_mistakes_rules_testing::coverage_patch::{
    shards_omitting_zero_lines,
    v8_reconcile::{self, is_ts_or_js_source},
};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn reconciled_lines(
    root: &Path,
    file: &str,
    added: &BTreeSet<u32>,
    coverage: &PatchCoverage,
    sources: &SourceStore,
) -> BTreeSet<u32> {
    let candidates = shards_omitting_zero_lines(coverage, file, added);
    if candidates.is_empty() {
        return BTreeSet::new();
    }
    let path = RepoPath::resolve_os_path(root, file);
    if !is_ts_or_js_source(&path) {
        return BTreeSet::new();
    }
    // Returning an empty set excuses no lines so coverage-patch fails closed.
    // ast-grep-ignore: no-discarded-source-read
    let Ok(source) = sources.read_source_path(&path) else {
        return BTreeSet::new();
    };
    no_mistakes_ts_facts::ast::with_program_observed(
        &path,
        source,
        || {},
        |program, source| v8_reconcile::reconciled_lines(program, source, &candidates),
    )
    .unwrap_or_default()
}
