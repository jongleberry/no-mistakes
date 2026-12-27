//! `import()`, `require()` and `import.meta.glob` loads that cannot be read,
//! which may load the queried file without giving it an edge.

use super::{QueryDiagnostics, QueryIncompleteFile, Reason};
use crate::codebase::dependencies::extract::{ComputedGlob, ImportKind};
use crate::codebase::dependencies::graph::GlobMatchInputs;
use crate::codebase::queries::shared::rel_str;
use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
use std::path::Path;

mod glob;
pub(crate) use glob::may_load;
pub(crate) use glob::may_load_glob as glob_may_load;

const CALL_MESSAGE: &str = "An import() or require() builds its path at run time; reverse results \
                            may omit its target";
const GLOB_MESSAGE: &str = "An import.meta.glob() call cannot be read; reverse results may omit \
                            its target";
const UNRESOLVED_MESSAGE: &str = "An import.meta.glob() pattern, exclusion or base cannot be \
                                  resolved, such as an alias that no tsconfig paths entry names; \
                                  reverse results may omit its target";

impl QueryDiagnostics {
    /// Marks missing build-output readers and computed loads that may name `target`.
    pub(crate) fn record_computed_loads(
        &mut self,
        inputs: &GlobMatchInputs<'_>,
        facts: &TsFactMap,
        target: &Path,
    ) {
        if crate::codebase::ts_source::build_output_source(inputs.root, target)
            && inputs.graph_files.unscanned_build_output()
        {
            self.record_gap(
                target,
                inputs.root,
                Reason::BuildOutputImportsSkipped,
                crate::codebase::ts_source::UNSCANNED_BUILD_READERS.into(),
            );
        }
        let files = inputs.graph_files.indexable().iter();
        for file in files.filter(|file| file.as_path() != target) {
            let gap = facts.get(file).and_then(|facts| {
                let computed = computed_load(file, facts, target);
                let computed = computed.map(|message| (Reason::ComputedImport, message));
                computed.or_else(|| {
                    may_match_unresolved(inputs, file, facts, target)
                        .then_some((Reason::UnresolvedGlob, UNRESOLVED_MESSAGE))
                })
            });
            let rel = rel_str(file, inputs.root);
            let listed = self.incomplete_files.iter().any(|entry| entry.file == rel);
            let Some((reason, message)) = gap.filter(|_| !listed) else {
                continue;
            };
            self.incomplete_files.push(QueryIncompleteFile {
                file: rel,
                reason,
                message: message.into(),
            });
        }
        self.incomplete_files.sort_by(|a, b| a.file.cmp(&b.file));
        self.partial = !self.incomplete_files.is_empty();
    }
}

/// Whether a glob in `file` with an unknown alias may match `target`.
fn may_match_unresolved(
    inputs: &GlobMatchInputs<'_>,
    file: &Path,
    facts: &TsFileFacts,
    target: &Path,
) -> bool {
    facts.namespaces.import_meta_globs.iter().any(|glob| {
        let unresolved = ComputedGlob {
            line: glob.line,
            specifier: String::new(),
            patterns: inputs.unresolved_patterns(file, glob),
            rooted: false,
            import_name: None,
            asset_query: false,
        };
        !unresolved.patterns.is_empty() && glob_may_load(file, &unresolved, target)
    })
}

/// What to say about the loads in `file` that may name `target`, if any may.
fn computed_load(file: &Path, facts: &TsFileFacts, target: &Path) -> Option<&'static str> {
    let mut found = None;
    for import in &facts.imports {
        if !import.computed || !matches!(import.kind, ImportKind::Dynamic | ImportKind::Require) {
            continue;
        }
        let glob = facts
            .namespaces
            .computed_globs
            .iter()
            .find(|glob| glob.line == import.line && glob.specifier == import.specifier);
        match glob {
            None if may_load(file, &import.specifier, target) => return Some(CALL_MESSAGE),
            Some(glob) if glob_may_load(file, glob, target) => found = Some(GLOB_MESSAGE),
            _ => {}
        }
    }
    found
}
