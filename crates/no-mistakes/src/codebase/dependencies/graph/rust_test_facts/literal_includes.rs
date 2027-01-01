//! Suppresses standalone module parse failures for statically proven
//! expression-position `include!` fragments containing only literal data.
use super::manifests::workspace_deps::WorkspaceDepGraph;
use super::manifests::Package;
use super::modules::{Modules, ParsedFile};
use super::{syntax, RustTestFacts};
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) struct FixtureInventory<'a> {
    pub(super) links: Option<&'a std::sync::Arc<super::super::LinkedInputs>>,
    pub(super) root: &'a Path,
    pub(super) files: &'a std::sync::Arc<Vec<PathBuf>>,
    pub(super) fragments: &'a [(PathBuf, Vec<String>)],
}

pub(super) struct ClassifyInputs<'a> {
    pub(super) parsed: &'a [ParsedFile<'a>],
    pub(super) modules: &'a Modules<'a>,
    pub(super) packages: &'a FxHashMap<PathBuf, Package>,
    pub(super) workspace_deps: &'a WorkspaceDepGraph,
    pub(super) sources: &'a SourceStore,
    pub(super) plan_mode: bool,
}

pub(super) fn classify_failed(
    inputs: ClassifyInputs<'_>,
    facts: &mut RustTestFacts,
) -> Vec<(PathBuf, Vec<String>)> {
    let ClassifyInputs {
        parsed,
        modules,
        packages,
        workspace_deps,
        sources,
        plan_mode,
    } = inputs;
    let mut entries: FxHashSet<&Path> = FxHashSet::default();
    if plan_mode {
        for meta in workspace_deps.packages.values() {
            entries.extend(meta.build_script.as_deref());
            entries.extend(meta.targets.iter().map(|target| target.entry.as_path()));
        }
    }
    let mut proven = Vec::new();
    for (file, owner, entry) in parsed {
        if entry.is_some() {
            continue;
        }
        if plan_mode
            && !entries.contains(file.as_path())
            && file
                .ancestors()
                .find(|dir| packages.contains_key(*dir))
                .is_none_or(|dir| dir == *owner)
            && (modules.only_expr_included_by(file.as_path(), owner)
                || (!modules.has_parents(file.as_path())
                    && facts.target_owners.is_build_fragment(file.as_path(), owner)))
        {
            if let Some(source) = read_or_record(file.as_path(), SourceLanguage::Rust, sources) {
                if let Some(refs) = syntax::literal_fragment::collect_literal_fragment_refs(&source)
                {
                    facts.target_owners.clear_why(file.as_path());
                    proven.push(((*file).clone(), refs));
                    continue;
                }
            }
        }
        facts.failed.insert((*file).clone());
    }
    proven
}
