//! Suppresses standalone module parse failures for statically proven
//! expression-position `include!` fragments containing only literal data.
use super::manifests::workspace_deps::WorkspaceDepGraph;
use super::manifests::Package;
use super::modules::{Modules, ParsedFile};
use super::{syntax, Edge, EdgeKind, NodeId, PathInterner, RustTestFacts};
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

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
    let mut proven = Vec::new();
    for (file, owner, entry) in parsed {
        if entry.is_some() {
            continue;
        }
        if plan_mode
            && !is_manifest_entry_or_build_script(file.as_path(), workspace_deps)
            && file
                .ancestors()
                .find(|dir| packages.contains_key(*dir))
                .is_none_or(|dir| dir == *owner)
            && modules.only_expr_included_by(file.as_path(), owner)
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

pub(super) fn finish(
    proven: &[(PathBuf, Vec<String>)],
    facts: &mut RustTestFacts,
    (root, all_files, edges, interner): (&Path, &[PathBuf], &mut Vec<Edge>, &PathInterner),
) {
    if proven.is_empty() {
        return;
    }
    let has_refs = proven.iter().any(|(_, refs)| !refs.is_empty());
    let relative: Vec<_> = if has_refs {
        all_files
            .iter()
            .filter_map(|path| {
                let rel = path.strip_prefix(root).ok()?;
                let slash = no_mistakes_invocation::RepoPath::slash_portable_display(rel);
                Some((path.as_path(), slash))
            })
            .collect()
    } else {
        Vec::new()
    };
    for (file, refs) in proven {
        if !facts.compiled.product.contains(file) {
            facts.test_only_files.insert(file.clone());
        }
        for spec in refs {
            let Some(trimmed) = spec.strip_prefix("repo:").map(|r| r.trim_end_matches('/')) else {
                continue;
            };
            let needle = format!("/{trimmed}");
            let from = NodeId::file_in(interner, file);
            for (target, slash) in &relative {
                if matches_repo_ref(slash, trimmed, &needle) {
                    edges.push((
                        from.clone(),
                        NodeId::file_in(interner, target),
                        EdgeKind::Resource,
                    ));
                }
            }
        }
    }
}

fn is_manifest_entry_or_build_script(file: &Path, workspace_deps: &WorkspaceDepGraph) -> bool {
    file.file_name().is_some_and(|name| name == "build.rs")
        || workspace_deps.packages.values().any(|meta| {
            meta.build_script.as_deref() == Some(file)
                || meta
                    .targets
                    .iter()
                    .any(|target| target.entry.as_path() == file)
        })
}

fn matches_repo_ref(slash: &str, trimmed: &str, needle: &str) -> bool {
    slash == trimmed
        || slash.starts_with(trimmed) && slash.as_bytes().get(trimmed.len()) == Some(&b'/')
        || slash.match_indices(needle).any(|(pos, matched)| {
            let end = pos + matched.len();
            end == slash.len() || slash.as_bytes().get(end) == Some(&b'/')
        })
}
