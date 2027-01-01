//! Worklist loader for a single tsconfig's ambient module scope.
use super::refs::{
    collect_type_package_entries, resolve_reference_path, resolve_reference_types, TripleSlashRef,
};
use super::{make_warning, push_walk_warning, AmbientScope, AmbientWarning, SolutionRef};
use crate::codebase::ts_resolver::{
    is_declaration_path, load_tsconfig_declaration_scope, normalize_path, TsConfigDeclarationScope,
};
use crate::codebase::ts_source::SourceAccess;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::fx::FxHashSet;
use ignore::WalkBuilder;
use std::collections::{BTreeSet, VecDeque};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "ambient_ast.rs"]
mod ast;
pub(super) use ast::AmbientFileCache;

pub(super) fn load_ambient_scope(
    root: &Path,
    tsconfig_path: &Path,
    sources: &dyn SourceAccess,
    workspace: &IndexedWorkspaceMap,
    file_cache: &AmbientFileCache,
) -> AmbientScope {
    let mut warnings = Vec::new();
    let scope = match load_tsconfig_declaration_scope(root, tsconfig_path, sources, workspace) {
        Ok(scope) => scope,
        Err(error) => {
            warnings.push(make_warning(root, &error.file, &error.message));
            return empty_scope(warnings, Vec::new());
        }
    };
    if !scope.solution_references().is_empty() {
        let mut solution_refs = Vec::new();
        for ref_path in scope.solution_references() {
            match load_tsconfig_declaration_scope(root, ref_path, sources, workspace) {
                Ok(ref_scope) => solution_refs.push(SolutionRef {
                    path: ref_path.clone(),
                    scope: Some(ref_scope),
                }),
                Err(error) => {
                    warnings.push(make_warning(root, &error.file, &error.message));
                    solution_refs.push(SolutionRef {
                        path: ref_path.clone(),
                        scope: None,
                    });
                }
            }
        }
        return empty_scope(warnings, solution_refs);
    }
    let scope = Arc::new(scope);
    let mut queue = VecDeque::new();
    let mut visited = FxHashSet::default();
    let initial = collect_initial_files(root, &scope, &mut warnings);
    let type_entries = collect_type_package_entries(root, &scope, sources, &mut warnings);
    for path in initial.into_iter().chain(type_entries) {
        enqueue(&mut queue, &mut visited, path);
    }
    let mut exact = FxHashSet::default();
    let mut patterns = Vec::new();
    while let Some(path) = queue.pop_front() {
        let source = match sources.read_source_path(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                warnings.push(make_warning(root, &path, &format!("cannot read ({error})")));
                continue;
            }
        };
        if !is_declaration_path(&path)
            && !source.contains("declare")
            && !source.contains("<reference")
        {
            continue;
        }
        let Some(info) = file_cache.parse_once(&path, &source) else {
            warnings.push(make_warning(
                root,
                &path,
                "could not parse ambient declaration file",
            ));
            continue;
        };
        record_names(
            info.ambient_names(&path, scope.module_detection_force()),
            &mut exact,
            &mut patterns,
        );
        for triple_ref in info.triple_refs {
            match triple_ref {
                TripleSlashRef::Path(raw) => {
                    if let Some(target) = resolve_reference_path(&path, &raw) {
                        enqueue(&mut queue, &mut visited, target);
                    }
                }
                TripleSlashRef::Types(raw) => {
                    for target in
                        resolve_reference_types(root, &path, &scope, &raw, sources, &mut warnings)
                    {
                        enqueue(&mut queue, &mut visited, target);
                    }
                }
            }
        }
    }
    AmbientScope {
        exact,
        patterns,
        warnings,
        solution_refs: Vec::new(),
    }
}

fn empty_scope(warnings: Vec<AmbientWarning>, solution_refs: Vec<SolutionRef>) -> AmbientScope {
    AmbientScope {
        exact: FxHashSet::default(),
        patterns: Vec::new(),
        warnings,
        solution_refs,
    }
}

fn enqueue(queue: &mut VecDeque<PathBuf>, visited: &mut FxHashSet<PathBuf>, path: PathBuf) {
    if visited.insert(path.clone()) {
        queue.push_back(path);
    }
}

fn record_names(
    names: &[String],
    exact: &mut FxHashSet<String>,
    patterns: &mut Vec<(String, String)>,
) {
    for name in names {
        match name.split_once('*') {
            None => {
                exact.insert(name.clone());
            }
            Some((prefix, suffix)) if !suffix.contains('*') => {
                patterns.push((prefix.to_owned(), suffix.to_owned()));
            }
            Some(_) => {}
        }
    }
}

fn collect_initial_files(
    root: &Path,
    scope: &Arc<TsConfigDeclarationScope>,
    warnings: &mut Vec<AmbientWarning>,
) -> BTreeSet<PathBuf> {
    let mut candidates: BTreeSet<PathBuf> = scope.explicit_files().iter().cloned().collect();
    for walk_root in scope.walk_roots() {
        match std::fs::metadata(walk_root) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                warnings.push(make_warning(
                    root,
                    walk_root,
                    &format!("cannot read {error}"),
                ));
                continue;
            }
            Ok(_) => {}
        }
        let filter_scope = Arc::clone(scope);
        let walker = WalkBuilder::new(walk_root)
            .standard_filters(false)
            .follow_links(true)
            .filter_entry(move |entry| {
                !entry.file_type().is_some_and(|ft| ft.is_dir())
                    || !filter_scope.skips_dir(entry.path(), entry.depth() == 0)
            })
            .build();
        for entry in walker {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    push_walk_warning(warnings, root, walk_root, error);
                    continue;
                }
            };
            if entry.file_type().is_some_and(|ft| ft.is_file())
                && scope.owns_ts_source(entry.path())
            {
                candidates.insert(normalize_path(entry.path()));
            }
        }
    }
    candidates
}
